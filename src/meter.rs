//! Keep only aggregate counters. No game handle, page data or per-tick history.
use std::{
    io::{self, Write},
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::Path,
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::{ERROR_NO_MORE_FILES, FILETIME, INVALID_HANDLE_VALUE, SYSTEMTIME},
    System::{
        Diagnostics::ToolHelp::*,
        ProcessStatus::*,
        SystemInformation::GetLocalTime,
        Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    },
};

pub struct Processes {
    pub games: Vec<u32>,
    webviews: Vec<(u32, u32)>,
}
pub fn snapshot() -> io::Result<Processes> {
    unsafe {
        let raw = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if raw == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let snapshot = OwnedHandle::from_raw_handle(raw);
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut list = Processes {
            games: Vec::new(),
            webviews: Vec::new(),
        };
        if Process32FirstW(snapshot.as_raw_handle(), &mut entry) == 0 {
            return Err(io::Error::last_os_error());
        }
        loop {
            if crate::game::same_name(&entry.szExeFile, b"msedgewebview2.exe") {
                list.webviews
                    .push((entry.th32ParentProcessID, entry.th32ProcessID));
            } else if crate::game::same_name(&entry.szExeFile, b"cs2.exe") {
                list.games.push(entry.th32ProcessID);
            }
            if Process32NextW(snapshot.as_raw_handle(), &mut entry) == 0 {
                let error = io::Error::last_os_error();
                if error.raw_os_error() != Some(ERROR_NO_MORE_FILES as i32) {
                    return Err(error);
                }
                return Ok(list);
            }
        }
    }
}

fn read_process(pid: u32) -> io::Result<(u64, PROCESS_MEMORY_COUNTERS_EX2)> {
    unsafe {
        let raw = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        let handle = OwnedHandle::from_raw_handle(raw);
        let [mut born, mut exit, mut kernel, mut user] = [FILETIME::default(); 4];
        if GetProcessTimes(
            handle.as_raw_handle(),
            &mut born,
            &mut exit,
            &mut kernel,
            &mut user,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let mut counters = PROCESS_MEMORY_COUNTERS_EX2 {
            PrivateWorkingSetSize: usize::MAX,
            ..Default::default()
        };
        // Older Windows builds can accept a larger buffer but only fill EX fields.
        for size in [
            size_of::<PROCESS_MEMORY_COUNTERS_EX2>(),
            size_of::<PROCESS_MEMORY_COUNTERS_EX>(),
        ] {
            let ptr = std::ptr::addr_of_mut!(counters).cast::<PROCESS_MEMORY_COUNTERS>();
            if K32GetProcessMemoryInfo(handle.as_raw_handle(), ptr, size as u32) != 0 {
                if size < size_of::<PROCESS_MEMORY_COUNTERS_EX2>()
                    || (counters.cb as usize) < size_of::<PROCESS_MEMORY_COUNTERS_EX2>()
                {
                    counters.PrivateWorkingSetSize = usize::MAX;
                }
                return Ok((
                    (born.dwHighDateTime as u64) << 32 | born.dwLowDateTime as u64,
                    counters,
                ));
            }
        }
        Err(io::Error::last_os_error())
    }
}

struct Reading {
    ram: Option<usize>,
    commit: usize,
    working: usize,
    count: usize,
}

fn measure(list: &Processes) -> io::Result<Reading> {
    let nodes = &list.webviews;
    let mut queue = vec![(std::process::id(), 0)];
    let mut out = Reading {
        ram: Some(0),
        commit: 0,
        working: 0,
        count: 0,
    };
    let mut index = 0;
    while index < queue.len() {
        let (pid, parent_time) = queue[index];
        index += 1;
        let (created, info) = read_process(pid)?;
        // Exclude unrelated WebViews whose original parent PID was later reused.
        if created < parent_time {
            continue;
        }
        out.count += 1;
        out.working += info.WorkingSetSize;
        out.commit += info.PrivateUsage;
        out.ram = out.ram.and_then(|v| {
            (info.PrivateWorkingSetSize <= info.WorkingSetSize)
                .then(|| v + info.PrivateWorkingSetSize)
        });
        for &(parent, id) in nodes {
            if parent == pid && !queue.iter().any(|&(known, _)| known == id) {
                queue.push((id, created));
            }
        }
    }
    Ok(out)
}

#[derive(Default)]
struct Stats {
    last: usize,
    peak: usize,
    sum: u128,
    n: u64,
}
impl Stats {
    fn push(&mut self, bytes: usize) {
        self.last = bytes;
        self.peak = self.peak.max(bytes);
        self.sum += bytes as u128;
        self.n += 1;
    }
    fn row(&self, label: &str) -> String {
        if self.n == 0 {
            return format!("| {label} | — | — | — | 0 |");
        }
        let mib = |n: f64| format!("{:.1}", n / 1048576.0).replace('.', ",");
        format!(
            "| {label} | {} | {} | {} | {} |",
            mib(self.last as f64),
            mib(self.sum as f64 / self.n as f64),
            mib(self.peak as f64),
            self.n
        )
    }
}

fn now() -> String {
    let mut t = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut t) };
    format!(
        "{:02}.{:02}.{} {:02}:{:02}:{:02}",
        t.wDay, t.wMonth, t.wYear, t.wHour, t.wMinute, t.wSecond
    )
}

pub struct Session {
    start: Instant,
    stamp: String,
    ram: Stats,
    after_minute: Stats,
    commit: Stats,
    working: Stats,
    count: usize,
    missed: u64,
}

impl Session {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            stamp: now(),
            ram: Stats::default(),
            after_minute: Stats::default(),
            commit: Stats::default(),
            working: Stats::default(),
            count: 0,
            missed: 0,
        }
    }
    pub fn sample(&mut self, root: &Path, simulated: bool, list: &Processes) -> io::Result<()> {
        let sample = measure(list);
        if let Ok(ref r) = sample {
            self.count = r.count;
            if let Some(n) = r.ram {
                self.ram.push(n);
                if self.start.elapsed().as_secs() >= 60 {
                    self.after_minute.push(n);
                }
            }
            self.commit.push(r.commit);
            self.working.push(r.working);
        } else {
            self.missed += 1;
        }
        self.save(root, simulated, false)?;
        sample.map(|_| ())
    }
    pub fn finish(&self, root: &Path, simulated: bool) -> io::Result<()> {
        self.save(root, simulated, true)
    }
    fn save(&self, root: &Path, simulated: bool, done: bool) -> io::Result<()> {
        let (title, name) = if simulated {
            ("CS2 simülasyonu", "Rift-CS2-Test.md")
        } else {
            ("CS2 açıkken", "Rift-CS2-RAM.md")
        };
        let status = if done {
            "Tamamlandı"
        } else {
            "Ölçüm sürüyor"
        };
        let sec = self.start.elapsed().as_secs();
        let mut temp = tempfile::NamedTempFile::new_in(root)?;
        let mut file = io::BufWriter::with_capacity(2048, temp.as_file_mut());
        writeln!(file,"# {title} Rift bellek kullanımı\n\n**{status}** · Başlangıç {} · Güncelleme {} · Süre {} dk {} sn\n",self.stamp, now(),sec/60,sec%60)?;
        writeln!(file,"Son tam ölçümde Rift ve kendi WebView2 alt süreçleri olmak üzere {} işlem ölçüldü. CS2 ve diğer uygulamalar dahil edilmedi.\n",self.count)?;
        writeln!(
            file,
            "| Ölçüt (MiB) | Son | Ortalama | En yüksek | Örnek |\n|---|---:|---:|---:|---:|"
        )?;
        writeln!(
            file,
            "{}\n{}\n{}\n",
            self.ram.row("**Özel fiziksel RAM**"),
            self.commit.row("Ayrılmış özel bellek"),
            self.working.row("Çalışma kümeleri toplamı")
        )?;
        if self.after_minute.n > 0 {
            let avg = self.after_minute.sum as f64 / (1048576.0 * self.after_minute.n as f64);
            writeln!(
                file,
                "İlk dakika hariç ortalama özel fiziksel RAM **{} MiB** ({} örnek).\n",
                format!("{avg:.1}").replace('.', ","),
                self.after_minute.n
            )?;
        }
        writeln!(file,"Özel fiziksel RAM yalnızca bu işlemlere ait yerleşik sayfaları kapsar. Ayrılmış özel belleğin bir bölümü diskte olabilir. Çalışma kümeleri toplamında paylaşılan sayfalar birden fazla kez sayılabilir. Satırları toplamayın.\n")?;
        writeln!(file,"En yüksek değer örnekler arasındaki en büyük ölçümdür. Kısa artışlar gözden kaçabilir. Her satır son geçerli örneği gösterir. Eksik işlem ölçümü nedeniyle atlanan örnek sayısı {}.",self.missed)?;
        if self.ram.n < self.commit.n {
            writeln!(
                file,
                "\nBazı örneklerde Windows özel fiziksel RAM sayacını sağlayamadı."
            )?;
        }
        file.flush()?;
        drop(file);
        temp.persist(root.join(name)).map_err(|e| e.error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_image() {
        let check = |name: &str| {
            crate::game::same_name(
                &name.encode_utf16().chain([0]).collect::<Vec<_>>(),
                b"msedgewebview2.exe",
            )
        };
        assert!(check("MSEdgeWebView2.EXE"));
        assert!(!check("msedgewebview2.exe.bak"));
        assert!(!check("cs2.exe"));
    }
    #[test]
    fn aggregate() {
        let mut stats = Stats::default();
        stats.push(3 * 1048576);
        stats.push(1048576);
        assert_eq!(stats.row("X"), "| X | 1,0 | 2,0 | 3,0 | 2 |");
    }
    #[test]
    fn first_minute_does_not_skew_later_mean() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let mut session = Session::new();
        session.ram.push(300 * 1048576);
        session.after_minute.push(100 * 1048576);
        session.after_minute.push(101 * 1048576);
        session.finish(root.path(), true)?;
        let text = std::fs::read_to_string(root.path().join("Rift-CS2-Test.md"))?;
        assert!(text.contains("**100,5 MiB** (2 örnek)"));
        Ok(())
    }
    #[test]
    fn isolated_report() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let mut session = Session::new();
        session.sample(root.path(), true, &snapshot()?)?;
        session.finish(root.path(), true)?;
        assert!(session.working.last > 0 && session.count >= 1);
        assert!(
            std::fs::read_to_string(root.path().join("Rift-CS2-Test.md"))?.contains("Tamamlandı")
        );
        assert!(!root.path().join("Rift-CS2-RAM.md").exists());
        Ok(())
    }
}
