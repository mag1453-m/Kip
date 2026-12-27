use super::*;
use std::sync::atomic::AtomicUsize;
static WINDOW: AtomicUsize = AtomicUsize::new(0);
static PID: AtomicI32 = AtomicI32::new(0);
static LOGO: AtomicUsize = AtomicUsize::new(0);
pub const BUTTON: i32 = 11;

unsafe extern "system" fn find(h: HWND, _: LPARAM) -> BOOL {
    let mut class = [0u16; 64];
    let n = GetClassNameW(h, class.as_mut_ptr(), 64);
    if n <= 0
        || !class[..n as usize]
            .iter()
            .copied()
            .eq("Chrome_WidgetWin_1".encode_utf16())
        || GetWindowLongW(h, GWL_STYLE) as u32 & WS_MINIMIZEBOX == 0
        || !GetWindow(h, GW_OWNER).is_null()
    {
        return 1;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if process.is_null() {
        return 1;
    }
    let mut path = [0u16; 1024];
    let mut len = 1023;
    let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut len);
    CloseHandle(process);
    if ok == 0
        || !String::from_utf16_lossy(&path[..len as usize])
            .to_ascii_lowercase()
            .ends_with("\\spotify.exe")
    {
        return 1;
    }
    if LOGO.load(Relaxed) == 0 {
        let mut img = nil();
        if PrivateExtractIconsW(path.as_ptr(), 0, 20, 20, &mut img, nil(), 1, 0) == 1 {
            LOGO.store(img as usize, Relaxed);
        }
    }
    PID.store(pid as i32, Relaxed);
    WINDOW.store(h as usize, Relaxed);
    0
}
unsafe fn window() -> HWND {
    let h = WINDOW.load(Relaxed) as HWND;
    let mut pid = 0;
    if !h.is_null() && GetWindowThreadProcessId(h, &mut pid) != 0 && pid as i32 == PID.load(Relaxed)
    {
        return h;
    }
    WINDOW.store(0, Relaxed);
    EnumWindows(Some(find), 0);
    WINDOW.load(Relaxed) as HWND
}
pub unsafe fn logo(dc: HDC, x: i32, y: i32, r: i32, hot: bool) {
    if web::active() {
        label(
            dc,
            "\u{e774}",
            x - r - 3,
            y - r * 11 / 10,
            2 * r + 6,
            r * 19 / 10,
            true,
            0x60d71e,
            true,
        );
        return;
    }
    let icon = LOGO.load(Relaxed) as HICON;
    let r = r + hot as i32;
    if !icon.is_null() {
        DrawIconEx(dc, x - r, y - r, icon, 2 * r, 2 * r, 0, nil(), DI_NORMAL);
    } else {
        label(
            dc,
            "↗",
            x - r - 1,
            y - r * 12 / 10,
            2 * r + 2,
            r * 19 / 10,
            true,
            0x54d71e,
            true,
        );
    }
}
pub unsafe fn open() {
    if web::focus() {
        return;
    }
    let h = window();
    if !h.is_null() && IsWindowVisible(h) != 0 {
        if IsIconic(h) != 0 {
            ShowWindowAsync(h, SW_RESTORE);
        }
        SetForegroundWindow(h);
        return;
    }
    // The tray window is owned by Spotify. Ask its existing instance to
    // reopen instead of activating a hidden Chromium window directly.
    if let Some(dir) = std::env::var_os("APPDATA") {
        let exe = std::path::PathBuf::from(dir)
            .join("Spotify")
            .join("Spotify.exe");
        if exe.is_file() && std::process::Command::new(exe).spawn().is_ok() {
            return;
        }
    }
    ShellExecuteW(
        nil(),
        wide("open").as_ptr(),
        wide("spotify:").as_ptr(),
        nil(),
        nil(),
        SW_SHOWNORMAL,
    );
}
pub unsafe fn dispose() {
    let icon = LOGO.swap(0, Relaxed) as HICON;
    if !icon.is_null() {
        DestroyIcon(icon);
    }
}

static HIDDEN: AtomicBool = AtomicBool::new(false);
static PREVIOUS: AtomicBool = AtomicBool::new(false);
pub fn hidden() -> bool {
    HIDDEN.load(Relaxed)
}
pub fn manual() {
    HIDDEN.store(false, Relaxed);
}
fn restore_after_switch(hidden: bool, front: bool, has_foreground: bool, background: bool) -> bool {
    hidden && !front && (has_foreground || background)
}
#[test]
fn focus_switches() {
    assert!(restore_after_switch(true, false, true, false));
    assert!(restore_after_switch(true, false, false, true));
    assert!(!restore_after_switch(true, false, false, false));
    assert!(!restore_after_switch(false, false, true, true));
    assert!(!restore_after_switch(true, true, true, false));
}
pub unsafe fn sync(h: HWND) {
    let fg = GetForegroundWindow();
    let browser = web::active();
    let sp = if browser { web::handle() } else { window() };
    let background = sp.is_null()
        || IsWindowVisible(sp) == 0
        || IsIconic(sp) != 0
        || (browser && (!web::front(sp)));
    let front = !background && fg == sp;
    let was = PREVIOUS.swap(front, Relaxed);
    if front && !was && IsWindowVisible(h) != 0 && DRAG.load(Relaxed) < 0 {
        HIDDEN.store(true, Relaxed);
        prefs::hide(h, false);
    } else if restore_after_switch(hidden(), front, !fg.is_null(), background)
        && HIDDEN.swap(false, Relaxed)
    {
        prefs::update(h);
        ShowWindow(h, SW_SHOWNOACTIVATE);
        prefs::shown(h);
        island::heartbeat(h);
        lyrics::check(h);
    }
}
