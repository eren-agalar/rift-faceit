//! Two short, on-demand WebView2 renderer snapshots. Only the WebView2
//! environment and origins Rift already knows about are used. No URL is retained.
use crate::{Msg, SendTo};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashSet},
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    sync::mpsc::{self, Sender},
    thread,
    time::{Duration, Instant},
};
use webview2_com::{
    take_pwstr, GetProcessExtendedInfosCompletedHandler, Microsoft::Web::WebView2::Win32::*,
};
use windows::core::{Interface, BOOL, PWSTR};
use windows_sys::Win32::{
    Foundation::{FILETIME, STILL_ACTIVE},
    System::{
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2},
        Threading::{
            GetActiveProcessorCount, GetExitCodeProcess, GetProcessTimes, OpenProcess,
            PROCESS_QUERY_LIMITED_INFORMATION,
        },
    },
};
use wry::{WebView, WebViewExtWindows};

const WINDOW: Duration = Duration::from_secs(3);
const TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Owner {
    Extension(String),
    Shared,
    Other,
}

// A content script in a FACEIT frame is not an extension frame. A renderer
// without frames (including some service workers) cannot be tied to an ID.
#[derive(Default)]
struct Frames {
    id: Option<String>,
    mixed: bool,
}

impl Frames {
    fn observe(&mut self, source: &str, enabled: &HashSet<String>) {
        let id = source
            .strip_prefix("chrome-extension://")
            .and_then(|rest| rest.split('/').next())
            .filter(|id| enabled.contains(*id));
        match (&self.id, id) {
            (None, Some(id)) => self.id = Some(id.to_owned()),
            (Some(prev), Some(id)) if prev == id => {}
            _ => self.mixed = true,
        }
    }
    fn owner(self) -> Owner {
        match self.id {
            None => Owner::Other,
            Some(_) if self.mixed => Owner::Shared,
            Some(id) => Owner::Extension(id),
        }
    }
}

fn classify(
    process: &ICoreWebView2ProcessExtendedInfo,
    enabled: &HashSet<String>,
) -> windows::core::Result<Owner> {
    let mut frames = Frames::default();
    unsafe {
        let it = process.AssociatedFrameInfos()?.GetIterator()?;
        let mut more = BOOL::default();
        it.HasCurrent(&mut more)?;
        while more.as_bool() {
            let mut source = PWSTR::null();
            it.GetCurrent()?.Source(&mut source)?;
            frames.observe(&take_pwstr(source), enabled);
            it.MoveNext(&mut more)?;
        }
    }
    Ok(frames.owner())
}

struct Counters {
    born: u64,
    cpu: u64,
    ram: Option<usize>,
}
fn ticks(t: FILETIME) -> u64 {
    ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64
}

fn counters(pid: u32) -> Option<Counters> {
    // Only PIDs returned as renderers of our own environment are queried.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let handle = OwnedHandle::from_raw_handle(h);
        let mut exit_code = 0;
        let [mut start, mut end, mut kernel, mut user] = [FILETIME::default(); 4];
        if GetProcessTimes(
            handle.as_raw_handle(),
            &mut start,
            &mut end,
            &mut kernel,
            &mut user,
        ) == 0
            || GetExitCodeProcess(handle.as_raw_handle(), &mut exit_code) == 0
            || exit_code != STILL_ACTIVE as u32
        {
            return None;
        }
        let mut m = PROCESS_MEMORY_COUNTERS_EX2 {
            PrivateWorkingSetSize: usize::MAX,
            ..Default::default()
        };
        let len = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        let ok = K32GetProcessMemoryInfo(
            handle.as_raw_handle(),
            std::ptr::addr_of_mut!(m).cast(),
            len,
        ) != 0;
        Some(Counters {
            born: ticks(start),
            cpu: ticks(kernel) + ticks(user),
            ram: (ok && m.cb >= len && m.PrivateWorkingSetSize <= m.WorkingSetSize)
                .then_some(m.PrivateWorkingSetSize),
        })
    }
}

type Group = BTreeMap<u32, Option<Counters>>;
struct Snapshot {
    groups: BTreeMap<Owner, Group>,
    at: Instant,
}

fn collect(
    list: &ICoreWebView2ProcessExtendedInfoCollection,
    enabled: &HashSet<String>,
) -> windows::core::Result<Snapshot> {
    let mut groups = BTreeMap::<Owner, Group>::new();
    unsafe {
        let mut count = 0;
        list.Count(&mut count)?;
        for i in 0..count {
            let process = list.GetValueAtIndex(i)?;
            let info = process.ProcessInfo()?;
            let mut kind = COREWEBVIEW2_PROCESS_KIND::default();
            info.Kind(&mut kind)?;
            if kind != COREWEBVIEW2_PROCESS_KIND_RENDERER {
                continue;
            }
            let mut pid = 0;
            info.ProcessId(&mut pid)?;
            if pid == 0 {
                continue;
            }
            let owner = classify(&process, enabled).unwrap_or(Owner::Other);
            groups
                .entry(owner)
                .or_default()
                .insert(pid as u32, counters(pid as u32));
        }
    }
    Ok(Snapshot {
        groups,
        at: Instant::now(),
    })
}

fn metrics(first: &Group, last: &Group, seconds: f64, processors: u32) -> Value {
    // A changed PID set or a reused PID invalidates this CPU delta. RAM is
    // the ending private working set, still usable when processes changed.
    let total_cpu = || -> Option<f64> {
        if last.is_empty() || first.len() != last.len() || processors == 0 || seconds <= 0. {
            return None;
        }
        let mut total = 0u64;
        for (pid, value) in last {
            let before = first.get(pid)?.as_ref()?;
            let after = value.as_ref()?;
            if before.born != after.born {
                return None;
            }
            total += after.cpu.checked_sub(before.cpu)?;
        }
        Some(100. * total as f64 / (10_000_000. * seconds * processors as f64))
    };
    let ram = if last.is_empty() {
        None
    } else {
        last.values()
            .try_fold(0usize, |sum, v| sum.checked_add(v.as_ref()?.ram?))
            .map(|n| n as f64 / 1_048_576.)
    };
    json!({"count":last.len(), "cpu":total_cpu(), "ram":ram})
}

fn report(first: Snapshot, last: Snapshot, enabled: HashSet<String>) -> Value {
    let seconds = (last.at - first.at).as_secs_f64();
    let processors = unsafe { GetActiveProcessorCount(u16::MAX) };
    let empty = Group::new();
    let for_group = |key: &Owner| {
        metrics(
            first.groups.get(key).unwrap_or(&empty),
            last.groups.get(key).unwrap_or(&empty),
            seconds,
            processors,
        )
    };
    let mut ids: Vec<_> = enabled.into_iter().collect();
    ids.sort_unstable();
    let rows: Vec<_> = ids
        .into_iter()
        .map(|id| {
            let mut row = for_group(&Owner::Extension(id.clone()));
            row["id"] = Value::String(id);
            row
        })
        .collect();
    json!({"rows":rows, "shared":for_group(&Owner::Shared), "site":for_group(&Owner::Other),
        "seconds":seconds, "error":null})
}

type Reply = Result<Snapshot, &'static str>;

#[derive(Debug)]
pub struct Sample {
    enabled: HashSet<String>,
    reply: Sender<Reply>,
}

fn request(view: &WebView, enabled: HashSet<String>, reply: Sender<Reply>) {
    let Ok(api) = view.environment().cast::<ICoreWebView2Environment13>() else {
        let _ = reply.send(Err(crate::i18n::t("noData")));
        return;
    };
    let out = reply.clone();
    let cb = GetProcessExtendedInfosCompletedHandler::create(Box::new(move |status, list| {
        let data = status
            .ok()
            .and_then(|_| list.as_ref().and_then(|l| collect(l, &enabled).ok()))
            .ok_or(crate::i18n::t("noData"));
        let _ = out.send(data);
        Ok(())
    }));
    if unsafe { api.GetProcessExtendedInfos(&cb) }.is_err() {
        let _ = reply.send(Err(crate::i18n::t("noData")));
    }
}

pub fn finish(view: &WebView, sample: Sample) {
    let Sample { enabled, reply } = sample;
    request(view, enabled, reply);
}

fn failure(message: &str) -> Value {
    json!({"error":message, "rows":[], "seconds":0, "shared":null,"site":null})
}

pub fn start(view: &WebView, enabled: &HashSet<String>, tx: SendTo) {
    let (reply, incoming) = mpsc::channel();
    let ids = enabled.clone();
    let out = tx.clone();
    let worker = thread::Builder::new()
        .name("Rift extension sample".into())
        .spawn(move || {
            let run = || -> Result<Value, &'static str> {
                let first = incoming
                    .recv_timeout(TIMEOUT)
                    .map_err(|_| crate::i18n::t("timeout"))??;
                thread::sleep(WINDOW);
                let (reply, done) = mpsc::channel();
                let continuation = Sample {
                    enabled: ids.clone(),
                    reply,
                };
                out.send_event(Msg::MeasureAgain(Box::new(continuation)))
                    .map_err(|_| crate::i18n::t("noData"))?;
                let last = done
                    .recv_timeout(TIMEOUT)
                    .map_err(|_| crate::i18n::t("timeout"))??;
                Ok(report(first, last, ids))
            };
            let result = run().unwrap_or_else(failure);
            let _ = out.send_event(Msg::Measured(result));
        });
    if worker.is_err() {
        let _ = tx.send_event(Msg::Measured(failure(crate::i18n::t("noData"))));
        return;
    }
    request(view, enabled.clone(), reply);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_dedicated_origins_receive_credit() {
        let enabled = HashSet::from(["a".to_owned(), "b".to_owned()]);
        let owner = |sources: &[&str]| {
            let mut frames = Frames::default();
            for s in sources {
                frames.observe(s, &enabled);
            }
            frames.owner()
        };
        let popup = "chrome-extension://a/popup.html";
        assert_eq!(owner(&[popup, popup]), Owner::Extension("a".into()));
        assert_eq!(owner(&[popup, "chrome-extension://b/frame"]), Owner::Shared);
        assert_eq!(owner(&["https://www.faceit.com/tr", popup]), Owner::Shared);
        assert_eq!(
            owner(&[
                "chrome-extension://a.example/",
                "https://x/?chrome-extension://a/page"
            ]),
            Owner::Other
        );
        assert_eq!(owner(&[]), Owner::Other);
    }

    #[test]
    fn cpu_uses_all_processors_and_rejects_pid_reuse() {
        let group = |born, cpu| {
            Group::from([(
                7,
                Some(Counters {
                    born,
                    cpu,
                    ram: Some(3 * 1048576),
                }),
            )])
        };
        let first = group(12, 10);
        let row = metrics(&first, &group(12, 30_000_010), 3., 4);
        assert_eq!(row["cpu"], 25.);
        assert_eq!(row["ram"], 3.);
        assert!(metrics(&first, &group(13, 30_000_010), 3., 4)["cpu"].is_null());
        assert!(metrics(&first, &Group::new(), 3., 4)["ram"].is_null());
    }
}
