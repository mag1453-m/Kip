use super::*;
static PAGE: AtomicI32 = AtomicI32::new(0);
static DONE: AtomicBool = AtomicBool::new(false);
const HELP: &str = include_str!("../help.txt");
const NOTICES: &str = include_str!("../THIRD-PARTY-NOTICES.txt");
const LICENSE: &str = include_str!("../LICENSE");
const FONT_LICENSE: &str = include_str!("OFL.txt");
fn spot(x: i32, y: i32) -> i32 {
    if !(0..W).contains(&x) || !(0..H).contains(&y) {
        return -1;
    }
    if x > W - 54 && y < 54 {
        return 99;
    }
    if (502..543).contains(&y) && (17..191).contains(&x) {
        return if x < 104 { 51 } else { 50 };
    }
    if (446..482).contains(&y) && x < LEFT {
        return 40;
    }
    if (488..534).contains(&y) && x >= X && x < R {
        if x >= R - 188 {
            return 31;
        }
        if PAGE.load(Relaxed) == 1 && x < X + 122 {
            return 30;
        }
    }
    if !(X..R).contains(&x) {
        return -1;
    }
    if PAGE.load(Relaxed) == 0 {
        if (122..268).contains(&y) {
            return if x < X + P / 2 { 1 } else { 2 };
        }
        if (320..364).contains(&y) {
            return 3 + (x - X) * 4 / P;
        }
        if (384..443).contains(&y) {
            return 7;
        }
    } else {
        if (112..328).contains(&y) {
            return 10 + (y - 112) / 72;
        }
        if (338..399).contains(&y) {
            return 13;
        }
    }
    -1
}
fn choose(id: i32) {
    match id {
        1 | 2 => ISLAND.store(id == 1, Relaxed),
        3..=6 => SIZE.store([220, 280, 340, 400][(id - 3) as usize], Relaxed),
        7 => {
            FPS.fetch_xor(true, Relaxed);
        }
        10..=12 => {
            START.store(id == 11, Relaxed);
            install::LOGIN.store(id == 12, Relaxed);
        }
        13 => {
            EXIT.fetch_xor(true, Relaxed);
        }
        30 => PAGE.store(0, Relaxed),
        31 => PAGE.store(1, Relaxed),
        50 | 51 => lang::TR.store(id == 51, Relaxed),
        _ => (),
    }
}
unsafe fn tile(dc: HDC, x: i32, y: i32, w: i32, h: i32, id: i32, on: bool) {
    let bg = if HOT.load(Relaxed) == id {
        HOVER_BG
    } else {
        CARD
    };
    if on {
        shape(dc, x, y, w, h, 22, GREEN);
        shape(dc, x + 1, y + 1, w - 2, h - 2, 20, ACTIVE);
    } else {
        shape(dc, x, y, w, h, 22, bg);
    }
}
unsafe fn option(dc: HDC, y: i32, id: i32, title: &str, flag: bool) {
    shape(
        dc,
        X,
        y,
        P,
        58,
        18,
        if HOT.load(Relaxed) == id {
            HOVER_BG
        } else {
            CARD
        },
    );
    label(dc, title, X + 18, y + 18, P - 100, 15, true, WHITE, false);
    toggle(dc, id, y + 17, flag);
}
unsafe fn panel(dc: HDC) {
    let second = PAGE.load(Relaxed) == 1;
    let hot = HOT.load(Relaxed);
    SelectObject(dc, GetStockObject(NULL_PEN));
    SetBkMode(dc, TRANSPARENT as i32);
    shape(dc, 0, 0, W, H, 0, PAGE_BG);
    shape(dc, 0, 0, LEFT, H, 0, RAIL);
    DrawIconEx(dc, 24, 24, app_logo(), 38, 38, 0, nil(), DI_NORMAL);
    label(dc, "Kip", 73, 25, 115, 25, true, WHITE, false);
    label(
        dc,
        pick("SETUP", "KURULUM"),
        24,
        110,
        166,
        12,
        true,
        MUTED,
        false,
    );
    for (i, name) in [pick("Appearance", "Görünüm"), pick("Startup", "Başlangıç")]
        .iter()
        .enumerate()
    {
        let y = 144 + 54 * i as i32;
        let active = i as i32 == PAGE.load(Relaxed);
        if active {
            shape(dc, 14, y, 180, 44, 18, ACTIVE);
        }
        shape(
            dc,
            24,
            y + 10,
            24,
            24,
            24,
            if active { GREEN } else { CARD },
        );
        label(
            dc,
            if i == 0 { "1" } else { "2" },
            24,
            y + 14,
            24,
            13,
            true,
            if active { RAIL } else { SOFT },
            true,
        );
        label(
            dc,
            name,
            60,
            y + 12,
            128,
            15,
            true,
            if active { GREEN } else { SOFT },
            false,
        );
    }
    label(
        dc,
        pick("Help & license", "Yardım ve lisans"),
        22,
        455,
        170,
        14,
        false,
        if hot == 40 { WHITE } else { SOFT },
        false,
    );
    shape(dc, 17, 503, 174, 39, 16, CARD);
    for (i, name) in ["Türkçe", "English"].iter().enumerate() {
        let x = 20 + 84 * i as i32;
        let selected = lang::TR.load(Relaxed) == (i == 0);
        if selected {
            shape(dc, x, 506, 84, 33, 14, 0x484440);
        }
        label(dc, name, x, 513, 84, 14, selected, WHITE, true);
    }
    visuals::icon_at(
        dc,
        W - 31,
        31,
        20,
        5,
        if hot == 99 { WHITE } else { SOFT },
        false,
    );
    let heading = if second {
        pick("When should Kip start?", "Kip ne zaman açılsın?")
    } else {
        pick("Welcome to Kip", "Kip’e hoş geldin")
    };
    label(dc, heading, X, 27, P - 28, 28, true, WHITE, false);
    label(
        dc,
        if second {
            pick(
                "You can change this later in Settings under System.",
                "Bunu daha sonra Ayarlar › Sistem’den değiştirebilirsin.",
            )
        } else {
            pick(
                "Choose how to control Spotify on your desktop.",
                "Masaüstünde Spotify’ı nasıl kontrol etmek istediğini seç.",
            )
        },
        X,
        73,
        P,
        15,
        false,
        SOFT,
        false,
    );
    if !second {
        for i in 0..2 {
            let width = P / 2 - 7;
            let x = X + i * (P / 2 + 7);
            let center = x + width / 2;
            let on = ISLAND.load(Relaxed) == (i == 0);
            tile(dc, x, 122, width, 146, i + 1, on);
            if i == 0 {
                shape(dc, center - 94, 157, 188, 44, 44, 0x060606);
                DrawIconEx(
                    dc,
                    center - 84,
                    165,
                    app_logo(),
                    28,
                    28,
                    0,
                    nil(),
                    DI_NORMAL,
                );
                shape(dc, center - 45, 170, 76, 6, 6, WHITE);
                shape(dc, center - 45, 182, 52, 5, 5, MUTED);
                for (k, h) in [9, 18, 25, 14, 20].iter().enumerate() {
                    shape(dc, center + 49 + 6 * k as i32, 179 - h / 2, 3, *h, 3, GREEN);
                }
            } else {
                shape(dc, center - 40, 139, 80, 80, 18, 0x0e100e);
                DrawIconEx(
                    dc,
                    center - 15,
                    147,
                    app_logo(),
                    30,
                    30,
                    0,
                    nil(),
                    DI_NORMAL,
                );
                for (k, icon) in [11, 12, 13].iter().enumerate() {
                    visuals::icon_at(
                        dc,
                        center - 22 + k as i32 * 22,
                        195,
                        if k == 1 { 20 } else { 15 },
                        *icon,
                        WHITE,
                        false,
                    );
                }
            }
            let name = if i == 0 {
                pick("Dynamic Island", "Dinamik Ada")
            } else {
                pick("Square player", "Kare oynatıcı")
            };
            label(
                dc,
                name,
                x,
                231,
                width,
                16,
                true,
                if on { GREEN } else { WHITE },
                true,
            );
        }
        label(
            dc,
            pick("Player size", "Oynatıcı boyutu"),
            X,
            288,
            P,
            15,
            true,
            WHITE,
            false,
        );
        for (i, n) in [220, 280, 340, 400].iter().enumerate() {
            let x = X + i as i32 * P / 4;
            let active = *n == SIZE.load(Relaxed);
            tile(dc, x, 320, P / 4 - 6, 44, 3 + i as i32, active);
            label(
                dc,
                &format!("{n} px"),
                x,
                332,
                P / 4 - 6,
                15,
                true,
                if active { GREEN } else { WHITE },
                true,
            );
        }
        option(
            dc,
            384,
            7,
            pick(
                "Reduce animations in fullscreen games",
                "Tam ekran oyunlarda animasyonları azalt",
            ),
            FPS.load(Relaxed),
        );
    } else {
        let sp = START.load(Relaxed);
        let login = install::LOGIN.load(Relaxed);
        for (i, (name, note, active)) in [
            (
                pick("Manually", "Ben açtığımda"),
                pick(
                    "Launch Kip from the Start menu.",
                    "Kip’i Başlat menüsünden kendin aç.",
                ),
                !sp && !login,
            ),
            (
                pick("With Spotify", "Spotify ile"),
                pick(
                    "Wait in the background after signing in.",
                    "Oturum açılınca arka planda Spotify’ı bekle.",
                ),
                sp,
            ),
            (
                pick("With Windows", "Windows ile"),
                pick(
                    "Show Kip as soon as you sign in.",
                    "Windows oturumu açılınca Kip’i hemen göster.",
                ),
                login,
            ),
        ]
        .iter()
        .enumerate()
        {
            let y = 112 + i as i32 * 72;
            tile(dc, X, y, P, 65, i as i32 + 10, *active);
            shape(
                dc,
                X + 18,
                y + 23,
                18,
                18,
                18,
                if *active { GREEN } else { MUTED },
            );
            shape(dc, X + 20, y + 25, 14, 14, 14, RAIL);
            if *active {
                shape(dc, X + 23, y + 28, 8, 8, 8, GREEN);
            }
            label(dc, name, X + 52, y + 10, P - 70, 16, true, WHITE, false);
            label(dc, note, X + 52, y + 34, P - 70, 14, false, SOFT, false);
        }
        option(
            dc,
            338,
            13,
            pick(
                "Quit Kip when Spotify exits",
                "Spotify tamamen kapandığında Kip’i kapat",
            ),
            EXIT.load(Relaxed),
        );
        label(
            dc,
            pick(
                "Installs for your Windows account only.",
                "Yalnızca senin Windows hesabına kurulacak.",
            ),
            X,
            414,
            P,
            14,
            false,
            SOFT,
            false,
        );
        label(
            dc,
            &install::target().to_string_lossy(),
            X,
            437,
            P,
            13,
            false,
            MUTED,
            false,
        );
        chip(dc, 30, X, 488, 122, pick("Back", "Geri"), false);
    }
    shape(dc, X, 470, P, 1, 0, EDGE);
    chip(
        dc,
        31,
        R - 188,
        488,
        188,
        if second {
            if std::env::args_os().nth(1).is_some_and(|s| s == "--setup") {
                pick("Save & open", "Kaydet ve aç")
            } else {
                pick("Install & open", "Kur ve aç")
            }
        } else {
            pick("Continue", "Devam et")
        },
        true,
    );
}
unsafe extern "system" fn help_proc(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_SIZE {
        let edit = GetDlgItem(h, 1);
        if !edit.is_null() {
            MoveWindow(edit, 0, 0, l as u16 as i32, (l >> 16) as u16 as i32, 1);
        }
    }
    DefWindowProcW(h, msg, w, l)
}
pub unsafe fn help(owner: HWND) {
    let cls = wide("KipGuide");
    let mut other = nil();
    loop {
        other = FindWindowExW(nil(), other, cls.as_ptr(), nil());
        if other.is_null() {
            break;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(other, &mut pid);
        if pid == std::process::id() {
            ShowWindow(other, SW_RESTORE);
            SetForegroundWindow(other);
            return;
        }
    }
    let inst = GetModuleHandleW(nil());
    let wc = WNDCLASSW {
        lpfnWndProc: Some(help_proc),
        hInstance: inst,
        hIcon: app_icon(32),
        lpszClassName: cls.as_ptr(),
        hCursor: LoadCursorW(nil(), IDC_ARROW),
        ..zeroed()
    };
    RegisterClassW(&wc);
    let h = CreateWindowExW(
        WS_EX_TOPMOST,
        cls.as_ptr(),
        wide("Kip  ·  Help / Yardım").as_ptr(),
        WS_OVERLAPPEDWINDOW,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        680,
        520,
        owner,
        nil(),
        inst,
        nil(),
    );
    if !h.is_null() {
        let mut r = zeroed();
        GetClientRect(h, &mut r);
        display::init(h);
        let body = [HELP, NOTICES, LICENSE, FONT_LICENSE]
            .join("\n\n")
            .replace("\r\n", "\n")
            .replace("\n", "\r\n");
        let edit = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            wide(&body).as_ptr(),
            WS_CHILD
                | WS_VISIBLE
                | WS_VSCROLL
                | ES_MULTILINE as u32
                | ES_READONLY as u32
                | ES_AUTOVSCROLL as u32,
            0,
            0,
            r.right,
            r.bottom,
            h,
            1usize as HMENU,
            inst,
            nil(),
        );
        SendMessageW(
            edit,
            WM_SETFONT,
            GetStockObject(DEFAULT_GUI_FONT) as usize,
            1,
        );
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
    }
}
unsafe extern "system" fn events(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    let x = l as i16 as i32;
    let y = (l >> 16) as i16 as i32;
    match msg {
        WM_PAINT => {
            let mut ps = zeroed();
            let dst = BeginPaint(h, &mut ps);
            let dc = CreateCompatibleDC(dst);
            let bitmap = CreateCompatibleBitmap(dst, W, H);
            let old = SelectObject(dc, bitmap);
            panel(dc);
            BitBlt(dst, 0, 0, W, H, dc, 0, 0, SRCCOPY);
            SelectObject(dc, old);
            DeleteObject(bitmap);
            DeleteDC(dc);
            EndPaint(h, &ps);
        }
        WM_ERASEBKGND => return 1,
        WM_MOUSEMOVE => {
            let id = spot(x, y);
            if id >= 0 {
                SetCursor(LoadCursorW(nil(), IDC_HAND));
            }
            if HOT.swap(id, Relaxed) != id {
                InvalidateRect(h, nil(), 0);
            }
        }
        WM_KEYDOWN if w == 27 => {
            DestroyWindow(h);
        }
        WM_LBUTTONDOWN => {
            let id = spot(x, y);
            match id {
                99 => {
                    DestroyWindow(h);
                    return 0;
                }
                40 => help(h),
                31 if PAGE.load(Relaxed) == 1 => match install::commit() {
                    Ok(()) => {
                        DONE.store(true, Relaxed);
                        DestroyWindow(h);
                        return 0;
                    }
                    Err(e) => install::problem(h, e),
                },
                -1 if y < 80 => {
                    SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
                }
                _ => choose(id),
            }
            InvalidateRect(h, nil(), 0);
        }
        _ => return DefWindowProcW(h, msg, w, l),
    }
    0
}
pub unsafe fn show() -> bool {
    let cls = wide("KipFirstRun");
    let other = FindWindowW(cls.as_ptr(), nil());
    if !other.is_null() {
        ShowWindow(other, SW_RESTORE);
        SetForegroundWindow(other);
        return false;
    }
    let inst = GetModuleHandleW(nil());
    let wc = WNDCLASSW {
        lpfnWndProc: Some(events),
        hInstance: inst,
        hIcon: app_icon(32),
        lpszClassName: cls.as_ptr(),
        hCursor: LoadCursorW(nil(), IDC_ARROW),
        ..zeroed()
    };
    RegisterClassW(&wc);
    let a = area(nil());
    let h = CreateWindowExW(
        WS_EX_APPWINDOW,
        cls.as_ptr(),
        wide("Kip Setup").as_ptr(),
        WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
        (a.left + a.right - W) / 2,
        (a.top + a.bottom - H) / 2,
        W,
        H,
        nil(),
        nil(),
        inst,
        nil(),
    );
    if h.is_null() {
        return false;
    }
    SetWindowRgn(h, CreateRoundRectRgn(0, 0, W + 1, H + 1, 28, 28), 1);
    ShowWindow(h, SW_SHOW);
    SetForegroundWindow(h);
    UpdateWindow(h);
    let mut msg = zeroed();
    while IsWindow(h) != 0 && GetMessageW(&mut msg, nil(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    HOT.store(-1, Relaxed);
    DONE.load(Relaxed)
}

#[cfg(test)]
#[test]
#[ignore]
fn preview_setup() {
    unsafe {
        let oldtab = PAGE.load(Relaxed);
        let tr = lang::TR.swap(true, Relaxed);
        let screen = GetDC(nil());
        let dc = CreateCompatibleDC(screen);
        let mut bi: BITMAPINFO = zeroed();
        bi.bmiHeader.biSize = 40;
        bi.bmiHeader.biWidth = W;
        bi.bmiHeader.biHeight = -H;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let mut bits = nil();
        let bitmap = CreateDIBSection(screen, &bi, DIB_RGB_COLORS, &mut bits, nil(), 0);
        let old = SelectObject(dc, bitmap);
        let saved = config_text();
        for i in 0..4 {
            choose(if i < 2 { 51 } else { 50 });
            choose(if i < 2 { 1 } else { 2 });
            choose(if i < 2 { 3 } else { 5 });
            choose(if i < 2 { 10 } else { 11 });
            PAGE.store(i % 2, Relaxed);
            panel(dc);
            GdiFlush();
            let buf = std::slice::from_raw_parts(bits as *const u8, (W * H * 4) as usize);
            assert!(buf.iter().filter(|c| **c > 170).count() > 1000);
            if let Ok(path) = std::env::var("KIP_PREVIEW") {
                std::fs::write(format!("{path}/setup{i}.bgra"), buf).unwrap();
            }
        }
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        ReleaseDC(nil(), screen);
        install::load(&saved);
        PAGE.store(oldtab, Relaxed);
        lang::TR.store(tr, Relaxed);
    }
}

#[test]
fn choices() {
    let saved = config_text();
    PAGE.store(0, Relaxed);
    choose(spot(625, 190));
    assert!(!ISLAND.load(Relaxed));
    choose(spot(310, 171));
    assert!(ISLAND.load(Relaxed));
    choose(spot(603, 505));
    assert_eq!(PAGE.load(Relaxed), 1);
    for (y, sp, login) in [(211, true, false), (290, false, true), (135, false, false)] {
        choose(spot(360, y));
        assert_eq!(
            (START.load(Relaxed), install::LOGIN.load(Relaxed)),
            (sp, login)
        );
    }
    choose(spot(300, 510));
    assert_eq!(PAGE.load(Relaxed), 0);
    install::load(&saved);
}
