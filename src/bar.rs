//! A small Win32 child window. No HTML renderer or script calls on the FACEIT hot path.
use super::{Msg, SendTo, Window, BAR};
use anyhow::Result;
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
use tao::platform::windows::WindowExtWindows;
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

struct State {
    tx: SendTo,
    host: String,
    loading: bool,
    game: bool,
    scale: f64,
    hot: Option<usize>,
    down: Option<usize>,
}
// Rift has one top-level window per process. Windows dispatches these messages on its UI thread.
thread_local! {static STATE:RefCell<Option<State>>=const{RefCell::new(None)};}
pub struct Bar(HWND);
const ACTIONS: [&str; 6] = ["panel", "back", "next", "refresh", "home", "panel"];
fn positions(width: i32) -> [(i32, i32); 6] {
    [
        (16, 120),
        (147, 185),
        (187, 225),
        (227, 265),
        (267, 305),
        (width - 182, width - 24),
    ]
}
fn hit(w: i32, h: i32, x: i32, y: i32) -> Option<usize> {
    (y >= 10 && y < h - 10)
        .then(|| positions(w).iter().position(|(a, b)| x >= *a && x < *b))
        .flatten()
}
impl Bar {
    pub fn new(win: &Window, tx: SendTo) -> Result<Self> {
        unsafe {
            let instance = GetModuleHandleW(null());
            let name = w!("RiftNativeNavigation");
            let class = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: instance,
                lpszClassName: name,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            STATE.with(|slot| {
                *slot.borrow_mut() = Some(State {
                    tx,
                    host: "www.faceit.com".into(),
                    scale: win.scale_factor(),
                    hot: None,
                    down: None,
                    loading: true,
                    game: false,
                })
            });
            let hwnd = CreateWindowExW(
                0,
                name,
                w!("Rift"),
                WS_CHILD | WS_CLIPSIBLINGS,
                0,
                0,
                1,
                1,
                win.hwnd() as HWND,
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(Self(hwnd))
        }
    }
    pub fn layout(&self, win: &Window) {
        let scale = win.scale_factor();
        STATE.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                s.scale = scale;
            }
        });
        unsafe {
            let _ = SetWindowPos(
                self.0,
                HWND_TOP,
                0,
                0,
                win.inner_size().width as i32,
                (scale * BAR).round() as i32,
                SWP_NOACTIVATE,
            );
        }
    }
    pub fn visible(&self, v: bool) {
        unsafe {
            ShowWindow(self.0, if v { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }
    pub fn game(&self, on: bool) {
        STATE.with(|slot| {
            if let Some(s) = slot.borrow_mut().as_mut() {
                s.game = on;
            }
        });
        unsafe {
            InvalidateRect(self.0, null(), 0);
        }
    }
    pub fn page(&self, host: &str, loading: bool) {
        let changed = STATE.with(|slot| {
            let mut guard = slot.borrow_mut();
            let Some(s) = guard.as_mut() else {
                return false;
            };
            if s.host == host && s.loading == loading {
                return false;
            }
            s.host = host.into();
            s.loading = loading;
            true
        });
        if changed {
            unsafe {
                InvalidateRect(self.0, null(), 0);
            }
        }
    }
    #[cfg(feature = "qa")]
    pub fn snapshot(&self, path: &std::path::Path) {
        unsafe {
            let mut r = RECT::default();
            GetClientRect(self.0, &mut r);
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = r.right;
            info.bmiHeader.biHeight = -r.bottom;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut ptr = null_mut();
            let dc = CreateCompatibleDC(null_mut());
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut ptr, null_mut(), 0);
            if !ptr.is_null() {
                let old = SelectObject(dc, bmp);
                STATE.with(|slot| {
                    if let Some(s) = slot.borrow().as_ref() {
                        paint(dc, r.right, r.bottom, s)
                    }
                });
                GdiFlush();
                let bytes =
                    std::slice::from_raw_parts(ptr as *const u8, (r.right * r.bottom * 4) as usize);
                let mut out = Vec::new();
                out.extend_from_slice(&r.right.to_le_bytes());
                out.extend_from_slice(&r.bottom.to_le_bytes());
                out.extend_from_slice(bytes);
                let _ = std::fs::write(path, out);
                SelectObject(dc, old);
                DeleteObject(bmp);
            }
            DeleteDC(dc);
        }
    }
    #[cfg(feature = "qa")]
    pub fn test_panel(&self) {
        let mut rect = RECT::default();
        unsafe {
            GetClientRect(self.0, &mut rect);
            let point = ((rect.bottom / 2) << 16) | (rect.right - 85 * rect.bottom / 60);
            SendMessageW(self.0, WM_LBUTTONDOWN, 1, point as isize);
            SendMessageW(self.0, WM_LBUTTONUP, 0, point as isize);
        }
    }
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut rect = RECT::default();
            GetClientRect(hwnd, &mut rect);
            STATE.with(|slot| {
                if let Some(s) = slot.borrow().as_ref() {
                    paint(dc, rect.right, rect.bottom, s)
                }
            });
            EndPaint(hwnd, &ps);
            0
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | 0x02A3 => {
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r);
            let mut hover = false;
            let mut changed = false;
            let mut action = None;
            STATE.with(|slot| {
                let mut guard = slot.borrow_mut();
                let Some(s) = guard.as_mut() else { return };
                let px = |n: i32| (n as f64 / s.scale).round() as i32;
                let hot = if msg == 0x02A3 {
                    None
                } else {
                    hit(
                        px(r.right),
                        px(r.bottom),
                        px(lp as i16 as i32),
                        px((lp >> 16) as i16 as i32),
                    )
                };
                hover = hot.is_some();
                changed = hot != s.hot || msg == WM_LBUTTONDOWN || msg == WM_LBUTTONUP;
                s.hot = hot;
                if msg == WM_LBUTTONDOWN {
                    s.down = hot;
                }
                if msg == WM_LBUTTONUP {
                    if let Some(i) = s.down.take().filter(|v| Some(*v) == hot) {
                        action = Some((s.tx.clone(), ACTIONS[i]));
                    }
                }
            });
            if msg == WM_LBUTTONDOWN {
                SetCapture(hwnd);
            }
            if msg == WM_LBUTTONUP {
                ReleaseCapture();
            }
            if msg == WM_MOUSEMOVE {
                SetCursor(LoadCursorW(
                    null_mut(),
                    if hover { IDC_HAND } else { IDC_ARROW },
                ));
                if changed {
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut t);
                }
            }
            if changed {
                InvalidateRect(hwnd, null(), 0);
            }
            if let Some((tx, key)) = action {
                let _ = tx.send_event(Msg::Command(key.into()));
            }
            0
        }
        WM_SIZE => {
            InvalidateRect(hwnd, null(), 0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
unsafe fn paint(target: HDC, width: i32, height: i32, s: &State) {
    if width <= 0 || height <= 0 {
        return;
    }
    let dc = CreateCompatibleDC(target);
    let bitmap = CreateCompatibleBitmap(target, width, height);
    let original = SelectObject(dc, bitmap);
    let px = |n: i32| (n as f64 * s.scale).round() as i32;
    let width_dip = (width as f64 / s.scale).round() as i32;
    let rect = |a, b, c, d| RECT {
        left: px(a),
        top: px(b),
        right: px(c),
        bottom: px(d),
    };
    let brush = GetStockObject(DC_BRUSH);
    let saved = SelectObject(dc, brush);
    let pen = SelectObject(dc, GetStockObject(NULL_PEN));
    let fill = |r: RECT, c: u32| {
        SetDCBrushColor(dc, c);
        FillRect(dc, &r, brush);
    };
    fill(
        RECT {
            right: width,
            bottom: height,
            ..Default::default()
        },
        0x1f1917,
    );
    fill(rect(132, 19, 133, 41), 0x453a38);
    fill(
        RECT {
            top: height - 1,
            right: width,
            bottom: height,
            left: 0,
        },
        0x372e2c,
    );
    if s.loading {
        fill(rect(0, 58, 135, 60), 0x3869ff);
    }
    SetBkMode(dc, TRANSPARENT as i32);
    let text =
        |mut r: RECT, label: &str, size: i32, bold: i32, color: u32, align: u32, icon: bool| {
            let font = CreateFontW(
                -px(size),
                0,
                0,
                0,
                bold,
                (size == 23) as u32,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                if icon {
                    w!("Segoe MDL2 Assets")
                } else {
                    w!("Segoe UI")
                },
            );
            let prev = SelectObject(dc, font);
            SetTextColor(dc, color);
            let chars: Vec<u16> = label.encode_utf16().collect();
            DrawTextW(
                dc,
                chars.as_ptr(),
                chars.len() as i32,
                &mut r,
                DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS | align,
            );
            SelectObject(dc, prev);
            DeleteObject(font);
        };
    for (i, (left, right)) in positions(width_dip).into_iter().enumerate() {
        if i == 5 || s.hot == Some(i) {
            SetDCBrushColor(
                dc,
                if s.down == Some(i) {
                    0x56433d
                } else if s.hot == Some(i) {
                    0x493f39
                } else {
                    0x352d29
                },
            );
            RoundRect(dc, px(left), px(11), px(right), px(49), px(13), px(13));
        }
        match i {
            0 => {
                let poly = |v: &[(i32, i32)], color| {
                    let points: Vec<_> = v
                        .iter()
                        .map(|&(x, y)| POINT { x: px(x), y: px(y) })
                        .collect();
                    SetDCBrushColor(dc, color);
                    Polygon(dc, points.as_ptr(), points.len() as i32);
                };
                poly(
                    &[(28, 18), (56, 18), (49, 30), (42, 30), (46, 23), (31, 23)],
                    0x3869ff,
                );
                poly(&[(26, 41), (35, 26), (42, 26), (33, 41)], 0x2250ff);
                poly(&[(37, 41), (42, 34), (47, 34), (54, 41)], 0xf0f4ff);
                text(
                    rect(61, 0, 120, 58),
                    "RIFT",
                    23,
                    900,
                    0xffffff,
                    DT_LEFT,
                    false,
                );
            }
            5 => {
                text(
                    rect(left + 12, 0, left + 35, 60),
                    "\u{e74c}",
                    16,
                    400,
                    0x5891ff,
                    DT_CENTER,
                    true,
                );
                text(
                    rect(left + 42, 0, right, 60),
                    crate::i18n::t("extensions"),
                    14,
                    600,
                    0xfaf9f8,
                    DT_LEFT,
                    false,
                );
            }
            _ => text(
                rect(left, 0, right, 60),
                ["", "\u{e76b}", "\u{e76c}", "\u{e72c}", "\u{e80f}"][i],
                16,
                400,
                0xded7cf,
                DT_CENTER,
                true,
            ),
        }
    }
    if s.game {
        text(
            rect(width_dip - 380, 0, width_dip - 195, 60),
            crate::i18n::t("low"),
            13,
            600,
            0x75acff,
            DT_RIGHT,
            false,
        );
    }
    text(
        rect(323, 0, width_dip - if s.game { 392 } else { 195 }, 60),
        &s.host,
        13,
        400,
        0xcfc2bb,
        DT_LEFT,
        false,
    );
    BitBlt(target, 0, 0, width, height, dc, 0, 0, SRCCOPY);
    SelectObject(dc, pen);
    SelectObject(dc, saved);
    SelectObject(dc, original);
    DeleteObject(bitmap);
    DeleteDC(dc);
}
#[cfg(test)]
mod tests {
    #[test]
    fn nav() {
        assert_eq!(super::hit(1280, 60, 1200, 30), Some(5));
        assert_eq!(super::hit(830, 60, 166, 30), Some(1));
        assert_eq!(super::hit(830, 60, 200, 2), None);
    }
}
