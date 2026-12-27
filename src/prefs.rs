use super::*;
use std::sync::atomic::AtomicIsize;
pub static MAIN: AtomicIsize = AtomicIsize::new(0);
pub fn player() -> HWND {
    MAIN.load(Relaxed) as HWND
}
pub static CLICK: AtomicBool = AtomicBool::new(false);
pub static AUTO: AtomicBool = AtomicBool::new(false);
pub static FPS: AtomicBool = AtomicBool::new(false);
pub static ISLAND: AtomicBool = AtomicBool::new(false);
pub static THEME: AtomicBool = AtomicBool::new(true);
pub static SNAP: AtomicBool = AtomicBool::new(true);
pub static REMEMBER: AtomicBool = AtomicBool::new(true);
pub static START: AtomicBool = AtomicBool::new(false);
pub static EXIT: AtomicBool = AtomicBool::new(true);
pub static ALPHA: AtomicI32 = AtomicI32::new(100);
static X: AtomicI32 = AtomicI32::new(i32::MIN);
static Y: AtomicI32 = AtomicI32::new(i32::MIN);
pub static MINI: AtomicBool = AtomicBool::new(false);
static MANUAL: AtomicBool = AtomicBool::new(false);
static BOOT: AtomicBool = AtomicBool::new(true);
pub static LOW: AtomicBool = AtomicBool::new(false);
pub const FIELDS: [(&str, &AtomicBool); 17] = [
    ("updates", &updates::ENABLED),
    ("streamer", &display::STREAM),
    ("web", &web::ENABLED),
    ("click", &CLICK),
    ("auto", &AUTO),
    ("fps", &FPS),
    ("island", &ISLAND),
    ("theme", &THEME),
    ("snap", &SNAP),
    ("remember", &REMEMBER),
    ("start", &START),
    ("login", &install::LOGIN),
    ("exit", &EXIT),
    ("duck", &audio::DUCK),
    ("live", &audio::LIVE),
    ("wheel", &audio::WHEEL),
    ("song", &island::POP),
];
pub fn load(cfg: &str) {
    shortcuts::load(cfg);
    for line in cfg.lines().skip(3) {
        if let Some((k, v)) = line.split_once('=') {
            if k == "monitor" {
                display::load(v);
            }
            if k == "language" {
                lang::TR.store(v == "tr", Relaxed);
            }
            for (key, f) in FIELDS {
                if k == key {
                    f.store(v == "true", Relaxed);
                }
            }
            if let Ok(n) = v.parse::<i32>() {
                match k {
                    "x" => X.store(n, Relaxed),
                    "y" => Y.store(n, Relaxed),
                    "view" => island::VIEW.store(n.clamp(0, 2), Relaxed),
                    "cs2" => profiles::CS_MODE.store(n.clamp(0, 2), Relaxed),
                    "opacity" => ALPHA.store(n.clamp(10, 100), Relaxed),
                    _ => (),
                }
            }
        }
    }
}
pub fn extra() -> String {
    let mut out = format!(
        "\nopacity={}\nx={}\ny={}",
        profiles::base().1,
        X.load(Relaxed),
        Y.load(Relaxed)
    );
    out.push_str(lang::pick("\nlanguage=en", "\nlanguage=tr"));
    for (name, f) in FIELDS {
        out.push_str(&format!("\n{name}={}", f.load(Relaxed)));
    }
    out.push_str(&format!("\nmonitor={}", display::saved()));
    out.push_str(&format!("\nview={}", island::VIEW.load(Relaxed)));
    out.push_str(&format!("\ncs2={}", profiles::CS_MODE.load(Relaxed)));
    out.push_str(&shortcuts::save());
    out.push_str(concat!("\nversion=", env!("CARGO_PKG_VERSION")));
    out
}
pub fn mini() -> bool {
    MINI.load(Relaxed)
}
pub fn coords(n: i32) -> (i32, i32) {
    unsafe {
        let (x, y) =
            if REMEMBER.load(Relaxed) && X.load(Relaxed) != i32::MIN && Y.load(Relaxed) != i32::MIN
            {
                (X.load(Relaxed), Y.load(Relaxed))
            } else {
                ((GetSystemMetrics(0) - n) / 2, (GetSystemMetrics(1) - n) / 2)
            };
        display::start(n, x, y)
    }
}
pub unsafe fn style(h: HWND) {
    if h.is_null() {
        return;
    }
    let mut style = GetWindowLongW(h, GWL_EXSTYLE) as u32 | WS_EX_LAYERED;
    if CLICK.load(Relaxed) {
        style |= WS_EX_TRANSPARENT
    } else {
        style &= !WS_EX_TRANSPARENT
    }
    if h == player() && ISLAND.load(Relaxed) {
        // Reset constant-alpha mode before switching to per-pixel composition.
        let mut flags = 0;
        if GetLayeredWindowAttributes(h, nil(), nil(), &mut flags) != 0 {
            SetWindowLongW(h, GWL_EXSTYLE, (style & !WS_EX_LAYERED) as i32);
        }
        SetWindowLongW(h, GWL_EXSTYLE, style as i32);
        display::init(h);
        InvalidateRect(h, nil(), 0);
        return;
    }
    SetWindowLongW(h, GWL_EXSTYLE, style as i32);
    SetLayeredWindowAttributes(h, 0, (ALPHA.load(Relaxed) * 255 / 100) as u8, LWA_ALPHA);
}
pub unsafe fn remember(h: HWND) {
    if profiles::active() {
        return;
    }
    if ISLAND.load(Relaxed) {
        return;
    }
    let mut rect = zeroed();
    GetWindowRect(h, &mut rect);
    X.store(rect.left, Relaxed);
    Y.store(rect.top, Relaxed);
    save()
}
pub unsafe fn area(h: HWND) -> RECT {
    if let Some(a) = display::selected() {
        return a;
    }
    let mut m: MONITORINFO = zeroed();
    m.cbSize = std::mem::size_of_val(&m) as u32;
    GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m);
    m.rcWork
}
pub unsafe fn moving(_h: HWND, l: isize) {
    let r = &mut *(l as *mut RECT);
    let mut info: MONITORINFO = zeroed();
    info.cbSize = std::mem::size_of_val(&info) as u32;
    GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST), &mut info);
    let a = info.rcWork;
    let n = SIZE.load(Relaxed);
    if SNAP.load(Relaxed) {
        if (a.left - r.left).abs() < 17 {
            r.left = a.left;
            r.right = r.left + n
        }
        if (a.right - r.right).abs() < 17 {
            r.right = a.right;
            r.left = r.right - n
        }
        if (a.top - r.top).abs() < 17 {
            r.top = a.top;
            r.bottom = r.top + n
        }
        if (a.bottom - r.bottom).abs() < 17 {
            r.bottom = a.bottom;
            r.top = r.bottom - n
        }
    }
}
pub unsafe fn update(h: HWND) {
    KillTimer(h, 23);
    style(h);
    style(side::hwnd());
    if ISLAND.load(Relaxed) {
        KillTimer(h, 4);
        PANEL.store(0, Relaxed);
        lyrics::OPEN.store(false, Relaxed);
        island::setup(h, !OVER.load(Relaxed) || CLICK.load(Relaxed));
        side::layout(h, false);
    } else {
        if MINI.swap(false, Relaxed) {
            let (x, y) = coords(SIZE.load(Relaxed));
            SetWindowPos(h, HWND_TOPMOST, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        }
        resize(h);
    }
    lyric_timer(h);
    island::heartbeat(h);
    InvalidateRect(h, nil(), 0);
}
pub unsafe fn mode(h: HWND) {
    let fg = GetForegroundWindow();
    let mut r = zeroed();
    let mut m: MONITORINFO = zeroed();
    m.cbSize = std::mem::size_of_val(&m) as u32;
    let full = FPS.load(Relaxed)
        && fg != h
        && !fg.is_null()
        && fg != GetDesktopWindow()
        && fg != GetShellWindow()
        && GetWindowRect(fg, &mut r) != 0
        && GetMonitorInfoW(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST), &mut m) != 0
        && r.left <= m.rcMonitor.left
        && r.top <= m.rcMonitor.top
        && r.right >= m.rcMonitor.right
        && r.bottom >= m.rcMonitor.bottom;
    if LOW.swap(full, Relaxed) != full {
        lyric_timer(h);
        island::heartbeat(h);
    }
}
pub unsafe fn hide(h: HWND, manual: bool) {
    MANUAL.store(manual, Relaxed);
    KillTimer(h, 20);
    KillTimer(h, 5);
    side::hide();
    ShowWindow(h, SW_HIDE);
    OVER.store(false, Relaxed);
    HOVER.store(0, Relaxed);
    REVEAL.store(0, Relaxed);
}
pub unsafe fn shown(h: HWND) {
    MANUAL.store(false, Relaxed);
    KillTimer(h, 20);
    if AUTO.load(Relaxed) {
        SetTimer(h, 20, 4000, None);
    }
}
pub unsafe fn change(h: HWND, changed: bool) {
    let first = BOOT.swap(false, Relaxed);
    if !spotify::hidden() && (first || changed) && AUTO.load(Relaxed) && !MANUAL.load(Relaxed) {
        if IsWindowVisible(h) == 0 {
            ShowWindow(h, SW_SHOWNOACTIVATE);
            update(h);
        }
        shown(h);
    }
}
pub unsafe fn timer(h: HWND, id: usize) {
    match id {
        20 => {
            if !AUTO.load(Relaxed) {
                KillTimer(h, 20);
            } else if !OVER.load(Relaxed) && side::HOT.load(Relaxed) == 0 {
                hide(h, false);
            }
        }
        21 => {
            KillTimer(h, 21);
            if ISLAND.load(Relaxed) && !mini() && !OVER.load(Relaxed) && !lyrics::OPEN.load(Relaxed)
            {
                island::transition(h, true);
            }
        }
        22 => {
            mode(h);
            profiles::tick(h);
        }
        23 => island::tick(h),
        _ => (),
    }
}
pub fn accent(m: &Media) -> u32 {
    if THEME.load(Relaxed) {
        if let Some(b) = &m.bg {
            return b.accent();
        }
    }
    0x96eeb1
}
pub fn tone(bg: Option<&glow::Backdrop>, amount: f32) -> u32 {
    match bg {
        Some(b) if THEME.load(Relaxed) => b.tone(amount),
        _ if amount < 0.16 => BG,
        _ => 0x242221,
    }
}
#[test]
fn saved_options() {
    let before = format!("220\ntrue\ntrue{}", extra());
    load("220\ntrue\ntrue\nopacity=58\nclick=true\nstart=false\nx=420\ny=200\nview=2");
    assert_eq!(ALPHA.load(Relaxed), 58);
    assert!(CLICK.load(Relaxed));
    assert!(!START.load(Relaxed));
    assert_eq!(coords(220), (420, 200));
    assert_eq!(island::VIEW.load(Relaxed), 2);
    assert!(extra().contains("\nview=2"));
    load(&before);
    assert_eq!(island::VIEW.load(Relaxed), 0);
}
#[test]
#[ignore]
fn game_controls() {
    unsafe {
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            wide("STATIC").as_ptr(),
            nil(),
            WS_POPUP,
            160,
            70,
            220,
            220,
            nil(),
            nil(),
            GetModuleHandleW(nil()),
            nil(),
        );
        assert!(!h.is_null());
        SIZE.store(220, Relaxed);
        CLICK.store(true, Relaxed);
        ALPHA.store(60, Relaxed);
        style(h);
        assert_ne!(GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT, 0);
        let mut alpha = 0;
        assert_ne!(GetLayeredWindowAttributes(h, nil(), &mut alpha, nil()), 0);
        assert_eq!(alpha, 153);
        CLICK.store(false, Relaxed);
        ALPHA.store(100, Relaxed);
        style(h);
        assert_eq!(GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT, 0);
        let a = area(h);
        let mut r = RECT {
            left: a.left + 8,
            top: a.top + 6,
            right: a.left + 228,
            bottom: a.top + 226,
        };
        moving(h, &mut r as *mut _ as isize);
        assert_eq!((r.left, r.top), (a.left, a.top));
        ISLAND.store(true, Relaxed);
        island::setup(h, true);
        assert!(mini());
        island::transition(h, false);
        for _ in 0..16 {
            std::thread::sleep(Duration::from_millis(16));
            timer(h, 23);
        }
        assert!(!mini());
        island::transition(h, true);
        for _ in 0..16 {
            std::thread::sleep(Duration::from_millis(16));
            timer(h, 23);
        }
        assert!(mini());
        ISLAND.store(false, Relaxed);
        MINI.store(false, Relaxed);
        EXIT.store(false, Relaxed);
        proc(h, WM_APP + 60, 0, 0);
        assert_ne!(IsWindow(h), 0);
        EXIT.store(true, Relaxed);
        proc(h, WM_APP + 60, 0, 0);
        assert_eq!(IsWindow(h), 0);
    }
}
