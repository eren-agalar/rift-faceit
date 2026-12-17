//! Uses process names and window geometry. Never opens a handle to the game.
use crate::{Msg, SendTo};
use std::time::Instant;
use std::{thread, time::Duration};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::ClientToScreen,
    UI::WindowsAndMessaging::*,
};
pub fn same_name(wide: &[u16], name: &[u8]) -> bool {
    wide.get(name.len()) == Some(&0)
        && wide
            .iter()
            .zip(name)
            .all(|(&a, b)| a <= 127 && (a as u8).eq_ignore_ascii_case(b))
}

// Use *client* coordinates. The outer border can include invisible resize handles.
unsafe fn client_area(window: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    if GetClientRect(window, &mut r) == 0 {
        return None;
    }
    let mut a = POINT {
        x: r.left,
        y: r.top,
    };
    let mut b = POINT {
        x: r.right,
        y: r.bottom,
    };
    if ClientToScreen(window, &mut a) == 0 || ClientToScreen(window, &mut b) == 0 {
        return None;
    }
    Some(RECT {
        left: a.x,
        top: a.y,
        right: b.x,
        bottom: b.y,
    })
}
fn covers(outer: RECT, inner: RECT) -> bool {
    inner.right > inner.left
        && inner.bottom > inner.top
        && outer.left <= inner.left
        && outer.top <= inner.top
        && outer.right >= inner.right
        && outer.bottom >= inner.bottom
}
fn covered_by_game(own: isize, games: &[u32], fg: HWND) -> bool {
    unsafe {
        let win = own as HWND;
        if fg.is_null() || fg == win {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(fg, &mut pid);
        if !games.contains(&pid)
            || IsWindowVisible(fg) == 0
            || IsIconic(fg) != 0
            || IsIconic(win) != 0
        {
            return false;
        }
        let style = GetWindowLongW(fg, GWL_EXSTYLE) as u32;
        if style & (WS_EX_LAYERED | WS_EX_TRANSPARENT) != 0
            || GetWindowLongW(win, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0
        {
            return false;
        }
        match (client_area(fg), client_area(win)) {
            (Some(outer), Some(inner)) => covers(outer, inner),
            _ => false,
        }
    }
}
pub struct Monitor {
    stop: std::sync::mpsc::Sender<()>,
    job: Option<thread::JoinHandle<()>>,
}
impl Monitor {
    pub fn close(&mut self) {
        if let Some(job) = self.job.take() {
            let _ = self.stop.send(());
            let _ = job.join();
        }
    }
}
pub fn watch(tx: SendTo, root: std::path::PathBuf, own: isize) -> std::io::Result<Monitor> {
    let (stop, receiver) = std::sync::mpsc::channel();
    let job = thread::Builder::new()
        .name("Rift game state".into())
        .stack_size(256 * 1024)
        .spawn(move || {
            let mut session: Option<crate::meter::Session> = None;
            #[cfg(feature = "qa")]
            let simulation =
                crate::bench::enabled() && std::env::var_os("RIFT_GAME_TEST").is_some();
            #[cfg(not(feature = "qa"))]
            let simulation = false;
            let mut games = Vec::new();
            let mut covered = false;
            let mut background = false;
            let mut ticks = 0;
            let start = Instant::now();
            let mut next = start;
            let mut next_check = start + Duration::from_secs(12);
            // With a QA profile use only the requested coverage, independent of the desktop.
            #[cfg(feature = "qa")]
            let force_cover = crate::qa::dir().map(|_| {
                if crate::bench::enabled() && std::env::var_os("RIFT_COVERED").is_some() {
                    std::env::var("RIFT_COVER_AFTER")
                        .ok()
                        .and_then(|s| s.parse::<u64>().ok())
                        .unwrap_or(0)
                } else {
                    u64::MAX
                }
            });
            loop {
                let now = Instant::now();
                if now >= next {
                    next = now + Duration::from_secs(4);
                    if let Ok(list) = crate::meter::snapshot() {
                        let active = simulation || !list.games.is_empty();
                        if active != session.is_some() && tx.send_event(Msg::Game(active)).is_err()
                        {
                            break;
                        }
                        if active {
                            ticks += 1;
                            if ticks == 3 {
                                let _ = tx.send_event(Msg::Reclaim);
                            }
                            let stats = session.get_or_insert_with(crate::meter::Session::new);
                            let _ = stats.sample(&root, simulation, &list);
                        } else if let Some(stats) = session.take() {
                            ticks = 0;
                            let _ = stats.finish(&root, simulation);
                        }
                        if !active && now >= next_check {
                            next_check = now + Duration::from_secs(6 * 60 * 60);
                            let _ = tx.send_event(Msg::Update(crate::update::Event::Poll));
                        }
                        games = list.games;
                    }
                }
                // Never enumerate processes at the visibility polling rate.
                let foreground = if ticks > 0 {
                    unsafe { GetForegroundWindow() }
                } else {
                    std::ptr::null_mut()
                };
                let cover = !games.is_empty() && covered_by_game(own, &games, foreground);
                #[cfg(feature = "qa")]
                let cover = force_cover.map_or(cover, |after| {
                    ticks > 0 && start.elapsed().as_secs() >= after
                });
                let inactive = ticks > 0 && foreground as isize != own;
                if inactive != background {
                    if tx.send_event(Msg::CheckFocus).is_err() {
                        break;
                    }
                    background = inactive;
                }
                if cover != covered {
                    if tx.send_event(Msg::Coverage(cover)).is_err() {
                        break;
                    }
                    covered = cover;
                }
                let mut wait = next.saturating_duration_since(Instant::now());
                if !games.is_empty() {
                    wait = wait.min(Duration::from_millis(if covered { 150 } else { 600 }));
                }
                match receiver.recv_timeout(wait) {
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                    _ => break,
                }
            }
            if let Some(stats) = session {
                let _ = stats.finish(&root, simulation);
            }
        })?;
    Ok(Monitor {
        stop,
        job: Some(job),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn match_exact() {
        let name =
            |s: &str| same_name(&s.encode_utf16().chain([0]).collect::<Vec<_>>(), b"cs2.exe");
        assert!(name("CS2.Exe"));
        assert!(!name("cs2.exe.bak"));
        assert!(!name("mycs2.exe"));
        assert!(!name(""));
    }
    #[test]
    fn cover_requires_full_overlap() {
        let r = |x, y, w, h| RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        assert!(covers(r(0, 0, 1920, 1080), r(50, 20, 1080, 820)));
        assert!(covers(r(-1920, 0, 1920, 1080), r(-1920, 0, 1920, 1080)));
        assert!(!covers(r(0, 0, 1920, 1080), r(1920, 0, 1200, 820)));
        assert!(!covers(r(0, 0, 1920, 1080), r(-1, 0, 1200, 820)));
        assert!(!covers(r(0, 0, 1920, 1080), r(0, 0, 0, 0)));
    }
}
