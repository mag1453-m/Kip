use super::*;
use std::sync::atomic::AtomicUsize;
static SIDE: AtomicUsize = AtomicUsize::new(0);
pub static HOT: AtomicI32 = AtomicI32::new(0);
pub fn hwnd() -> HWND {
    SIDE.load(Relaxed) as HWND
}
pub unsafe fn hide() {
    let h = hwnd();
    if !h.is_null() {
        ShowWindow(h, SW_HIDE);
    }
    HOT.store(0, Relaxed);
}
pub unsafe fn refresh(parent: HWND) {
    let h = if overlay() { parent } else { hwnd() };
    if !h.is_null() && IsWindowVisible(h) != 0 {
        InvalidateRect(h, nil(), 0);
    }
}
unsafe fn ensure(owner: HWND) -> HWND {
    if !hwnd().is_null() && IsWindow(hwnd()) != 0 {
        return hwnd();
    }
    let name = wide("KipLyricsSurface");
    let inst = GetModuleHandleW(nil());
    let wc = WNDCLASSW {
        lpfnWndProc: Some(side_proc),
        hInstance: inst,
        lpszClassName: name.as_ptr(),
        hCursor: LoadCursorW(nil(), IDC_ARROW),
        ..zeroed()
    };
    RegisterClassW(&wc);
    let h = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
        name.as_ptr(),
        nil(),
        WS_POPUP,
        0,
        0,
        1,
        1,
        owner,
        nil(),
        inst,
        nil(),
    );
    prefs::style(h);
    display::init(h);
    SIDE.store(h as usize, Relaxed);
    h
}
pub unsafe fn layout(owner: HWND, moving: bool) {
    let n = SIZE.load(Relaxed);
    let full = n.clamp(260, 360);
    let width = if moving {
        (smooth(PANEL.load(Relaxed) as f32 / 16.) * full as f32).round() as i32
    } else if expanded() {
        full
    } else {
        0
    };
    let previous = lyrics::OFFSET.swap(width, Relaxed);
    if width == 0 {
        hide();
        return;
    }
    let mut r: RECT = zeroed();
    GetWindowRect(owner, &mut r);
    let mut m: MONITORINFO = zeroed();
    m.cbSize = std::mem::size_of_val(&m) as u32;
    GetMonitorInfoW(MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST), &mut m);
    let right = if previous == 0 || !moving {
        let l = r.left - m.rcWork.left;
        let r = m.rcWork.right - r.right;
        let side = l < full && r > l;
        RIGHT.store(side, Relaxed);
        side
    } else {
        RIGHT.load(Relaxed)
    };
    let h = ensure(owner);
    if h.is_null() {
        return;
    }
    let x = if right { r.right } else { r.left - width };
    let mut flags = SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOREDRAW | SWP_NOCOPYBITS;
    if IsWindowVisible(owner) != 0 {
        flags |= SWP_SHOWWINDOW;
    }
    SetWindowPos(h, HWND_TOPMOST, x, r.top, width, n, flags);
    if previous != width || !moving {
        SetWindowRgn(
            h,
            CreateRoundRectRgn(0, 0, width + 1, n + 1, 18.min(width), 18.min(width)),
            0,
        );
    }
    InvalidateRect(h, nil(), 0);
    UpdateWindow(h);
}
unsafe extern "system" fn side_proc(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    let owner = GetWindow(h, GW_OWNER);
    match msg {
        WM_ERASEBKGND => return 1,
        WM_DESTROY => {
            SIDE.store(0, Relaxed);
            HOT.store(0, Relaxed);
        }
        WM_PAINT => {
            let mut ps = zeroed();
            let dc = BeginPaint(h, &mut ps);
            {
                let m = MEDIA.lock().unwrap();
                lyrics::panel(dc, SIZE.load(Relaxed), m.playhead_ms(), m.bg.as_ref());
            }
            EndPaint(h, &ps);
        }
        WM_MOUSEMOVE => {
            let k = if l as i16 as i32 > lyrics::width() - 40 && ((l >> 16) as i16) < 38 {
                10
            } else {
                9
            };
            let last = HOT.swap(k, Relaxed);
            if last == 0 {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut t);
            }
            if k == 10 || lyrics::clickable(l) {
                SetCursor(LoadCursorW(nil(), IDC_HAND));
            }
            if k != last {
                InvalidateRect(h, nil(), 0);
            }
        }
        0x02A3 => {
            HOT.store(0, Relaxed);
            InvalidateRect(h, nil(), 0);
        }
        WM_LBUTTONDOWN => {
            lyrics::panel_click(owner, l);
            if prefs::ISLAND.load(Relaxed) && !lyrics::OPEN.load(Relaxed) {
                SetTimer(owner, 21, 380, None);
            }
        }
        WM_MOUSEWHEEL => {
            lyrics::scroll(((w >> 16) as i16 as i32).signum());
            InvalidateRect(h, nil(), 0);
        }
        WM_CLOSE => {
            if expanded() {
                lyrics::toggle(owner);
            }
        }
        _ => return DefWindowProcW(h, msg, w, l),
    }
    0
}
