use super::*;
pub static STREAM: AtomicBool = AtomicBool::new(false);
static SELECTED: Mutex<String> = Mutex::new(String::new());
static SCREENS: Mutex<Vec<Screen>> = Mutex::new(Vec::new());
#[derive(Clone)]
struct Screen {
    device: String,
    work: RECT,
    number: i32,
    primary: bool,
    res: (i32, i32),
}
unsafe extern "system" fn collect(mon: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
    let mut info: MONITORINFOEXW = zeroed();
    info.monitorInfo.cbSize = std::mem::size_of_val(&info) as u32;
    if GetMonitorInfoW(mon, &mut info.monitorInfo) != 0 {
        let screens = &mut *(data as *mut Vec<Screen>);
        let name = String::from_utf16_lossy(&info.szDevice)
            .trim_end_matches('\0')
            .to_string();
        let number = name
            .trim_start_matches(|c: char| !c.is_ascii_digit())
            .parse()
            .unwrap_or(screens.len() as i32 + 1);
        let r = info.monitorInfo.rcMonitor;
        let mut d: DISPLAY_DEVICEW = zeroed();
        d.cb = std::mem::size_of_val(&d) as u32;
        let device = if EnumDisplayDevicesW(info.szDevice.as_ptr(), 0, &mut d, 1) != 0
            && d.DeviceID[0] != 0
        {
            String::from_utf16_lossy(&d.DeviceID)
                .trim_end_matches('\0')
                .to_string()
        } else {
            name
        };
        screens.push(Screen {
            device,
            work: info.monitorInfo.rcWork,
            number,
            primary: info.monitorInfo.dwFlags & 1 != 0,
            res: (r.right - r.left, r.bottom - r.top),
        });
    }
    1
}
pub fn refresh() {
    let mut screens: Vec<Screen> = vec![];
    unsafe {
        EnumDisplayMonitors(nil(), nil(), Some(collect), &mut screens as *mut _ as isize);
    }
    screens.sort_by_key(|s| s.number);
    *SCREENS.lock().unwrap() = screens;
}
pub fn load(id: &str) {
    *SELECTED.lock().unwrap() = id.into();
}
pub fn saved() -> String {
    SELECTED.lock().unwrap().clone()
}
fn resolve(screens: &[Screen], id: &str) -> Option<usize> {
    if id.is_empty() {
        return None;
    }
    screens
        .iter()
        .position(|s| s.device == id)
        .or_else(|| screens.iter().position(|s| s.primary))
        .or_else(|| (!screens.is_empty()).then_some(0))
}
pub fn chosen() -> i32 {
    let id = saved();
    resolve(&SCREENS.lock().unwrap(), &id).map_or(200, |i| 201 + i as i32)
}
pub fn choices() -> Vec<(i32, String)> {
    let mut out = vec![(200, lang::pick("Automatic", "Otomatik").into())];
    for (i, s) in SCREENS.lock().unwrap().iter().enumerate() {
        out.push((
            201 + i as i32,
            format!("{} · {}×{}", s.number, s.res.0, s.res.1),
        ));
    }
    out
}
pub fn selected() -> Option<RECT> {
    let id = saved();
    let screens = SCREENS.lock().unwrap();
    resolve(&screens, &id).map(|i| screens[i].work)
}
fn place(a: RECT, n: i32, x: i32, y: i32) -> (i32, i32) {
    if x < a.left || x >= a.right || y < a.top || y >= a.bottom {
        ((a.left + a.right - n) / 2, (a.top + a.bottom - n) / 2)
    } else {
        (
            x.min(a.right - n).max(a.left),
            y.min(a.bottom - n).max(a.top),
        )
    }
}
pub fn start(n: i32, x: i32, y: i32) -> (i32, i32) {
    selected().map_or((x, y), |a| place(a, n, x, y))
}
pub unsafe fn reposition(h: HWND) {
    if h.is_null() {
        return;
    }
    if !prefs::ISLAND.load(Relaxed) {
        let n = SIZE.load(Relaxed);
        let mut r = zeroed();
        GetWindowRect(h, &mut r);
        let a = prefs::area(h);
        let (x, y) = if let Some(anchor) = profiles::anchor() {
            profiles::position(a, n, n, anchor)
        } else {
            place(a, n, r.left, r.top)
        };
        SetWindowPos(h, HWND_TOPMOST, x, y, n, n, SWP_NOACTIVATE);
    }
    prefs::update(h);
}
pub unsafe fn choose(k: i32) {
    let id = if k == 200 {
        String::new()
    } else {
        let screens = SCREENS.lock().unwrap();
        let Some(s) = screens.get((k - 201) as usize) else {
            return;
        };
        s.device.clone()
    };
    load(&id);
    let h = prefs::player();
    reposition(h);
    prefs::remember(h);
    save();
}
pub unsafe fn moved(h: HWND) {
    if saved().is_empty() || prefs::ISLAND.load(Relaxed) || profiles::active() {
        return;
    }
    let mut info: MONITORINFO = zeroed();
    info.cbSize = std::mem::size_of_val(&info) as u32;
    if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info) != 0 {
        let a = info.rcWork;
        if let Some(s) = SCREENS
            .lock()
            .unwrap()
            .iter()
            .find(|s| s.work.left == a.left && s.work.top == a.top)
        {
            load(&s.device);
        }
    }
}
pub unsafe fn protect(h: HWND, on: bool) -> bool {
    if h.is_null() {
        return true;
    }
    let mode = if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
    let mut actual = 0;
    SetWindowDisplayAffinity(h, mode) != 0
        && GetWindowDisplayAffinity(h, &mut actual) != 0
        && actual == mode
}
pub unsafe fn stream(settings: HWND) {
    let next = !STREAM.load(Relaxed);
    let mut windows = vec![prefs::player(), side::hwnd(), settings];
    let mut guide = nil();
    loop {
        guide = FindWindowExW(nil(), guide, wide("KipGuide").as_ptr(), nil());
        if guide.is_null() {
            break;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(guide, &mut pid);
        if pid == std::process::id() {
            windows.push(guide);
        }
    }
    if windows.iter().all(|&h| protect(h, next)) {
        STREAM.store(next, Relaxed);
        save();
    } else {
        for h in windows {
            protect(h, !next);
        }
        warn(settings);
    }
}
pub unsafe fn warn(h: HWND) {
    MessageBoxW(
        h,
        wide(lang::pick(
            "Windows could not apply streamer mode. Check your capture preview.",
            "Windows yayıncı modunu uygulayamadı. Yayın önizlemesini kontrol et.",
        ))
        .as_ptr(),
        wide("Kip").as_ptr(),
        MB_OK | MB_ICONWARNING,
    );
}
pub unsafe fn init(h: HWND) {
    if STREAM.load(Relaxed) && !protect(h, true) {
        warn(h);
    }
}
#[test]
fn monitor_geometry() {
    let left = RECT {
        left: -1920,
        right: 0,
        top: -120,
        bottom: 960,
    };
    let right = RECT {
        left: 0,
        right: 1600,
        top: 0,
        bottom: 900,
    };
    let fake = |device: &str, work, primary| Screen {
        device: device.to_string(),
        work,
        primary,
        number: 1,
        res: (0, 0),
    };
    let v = [fake("left", left, false), fake("primary", right, true)];
    assert_eq!(resolve(&v, "left"), Some(0));
    assert_eq!(resolve(&v, "offline"), Some(1));
    assert_eq!(resolve(&v, ""), None);
    assert_eq!(place(left, 220, 30, 30), (-1070, 310));
    assert_eq!(place(left, 220, -20, 920), (-220, 740));
    assert_eq!(place(right, 220, 50, 30), (50, 30));
}
#[test]
#[ignore]
fn windows_capture() {
    refresh();
    println!("Detected displays: {}", choices().len() - 1);
    assert!(choices().len() > 1);
    unsafe {
        for flags in [
            WS_EX_APPWINDOW,
            WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
        ] {
            let h = CreateWindowExW(
                flags,
                wide("STATIC").as_ptr(),
                nil(),
                WS_POPUP,
                0,
                0,
                80,
                80,
                nil(),
                nil(),
                GetModuleHandleW(nil()),
                nil(),
            );
            assert!(!h.is_null());
            let ok = protect(h, true);
            let reset = protect(h, false);
            DestroyWindow(h);
            assert!(ok && reset, "affinity flags {flags}");
        }
    }
}
