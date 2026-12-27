#[path = "wizard.rs"]
pub mod wizard;
use super::*;
use prefs::*;
const W: i32 = 776;
const H: i32 = 568;
const GREEN: u32 = 0x81e45c;
const SOFT: u32 = 0xbab3af;
static TYPING: AtomicBool = AtomicBool::new(false);
static HOT: AtomicI32 = AtomicI32::new(-1);
static SLIDING: AtomicBool = AtomicBool::new(false);
pub unsafe fn show() {
    profiles::apply(player(), -1);
    let class = wide("KipSettings");
    let other = FindWindowW(class.as_ptr(), nil());
    if !other.is_null() {
        ShowWindow(other, SW_RESTORE);
        SetForegroundWindow(other);
        return;
    }
    let inst = GetModuleHandleW(nil());
    let wc = WNDCLASSW {
        hIcon: app_icon(32),
        lpfnWndProc: Some(events),
        hInstance: inst,
        lpszClassName: class.as_ptr(),
        hCursor: LoadCursorW(nil(), IDC_ARROW),
        ..zeroed()
    };
    RegisterClassW(&wc);
    let a = area(player());
    let h = CreateWindowExW(
        WS_EX_APPWINDOW | WS_EX_TOPMOST,
        class.as_ptr(),
        wide(lang::pick("Kip Settings", "Kip Ayarları")).as_ptr(),
        WS_POPUP | WS_SYSMENU,
        (a.left + a.right - W) / 2,
        (a.top + a.bottom - H) / 2,
        W,
        H,
        nil(),
        nil(),
        inst,
        nil(),
    );
    if !h.is_null() {
        SetWindowRgn(h, CreateRoundRectRgn(0, 0, W + 1, H + 1, 24, 24), 1);
        display::refresh();
        display::init(h);
        reset_search();
        HOT.store(-1, Relaxed);
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
        UpdateWindow(h);
    }
}
use lang::pick;
const LEFT: i32 = 208;
const X: i32 = 238;
const R: i32 = W - 30;
const P: i32 = R - X;
const CARD: u32 = 0x292626;
const HOVER_BG: u32 = 0x353231;
const MUTED: u32 = 0x99918d;
const ACTIVE: u32 = 0x302e20;
const EDGE: u32 = 0x3a3635;
const PAGE_BG: u32 = 0x1e1b1a;
const RAIL: u32 = 0x151313;

const L: i32 = 230;
const END: i32 = W - 32;
const TOP: i32 = 80;
const BG_SETTINGS: u32 = 0x121212;
const TEXT: u32 = 0xb3b3b3;
const SPOT: u32 = 0x60d71e;
const SLIDER: i32 = END - 188;
static SCROLL: AtomicI32 = AtomicI32::new(0);
static DRAG_Y: AtomicI32 = AtomicI32::new(-1);
static MENU: AtomicI32 = AtomicI32::new(-1);
static SEARCH: AtomicBool = AtomicBool::new(false);
static QUERY: Mutex<String> = Mutex::new(String::new());
struct Row {
    id: i32,
    y: i32,
    name: &'static str,
}
struct Layout {
    rows: Vec<Row>,
    max: i32,
}
fn normalize(s: &str) -> String {
    s.to_lowercase().replace('\u{307}', "").replace('ı', "i")
}
static PAGE: AtomicI32 = AtomicI32::new(0);
const NAV_Y: i32 = 88;
const NAV_STEP: i32 = 51;
fn names() -> [&'static str; 7] {
    [
        pick("Dynamic Island", "Dinamik Ada"),
        pick("Player", "Oynatıcı"),
        pick("Audio & lyrics", "Ses ve sözler"),
        pick("Gaming", "Oyun"),
        pick("Shortcuts", "Kısayollar"),
        pick("System", "Sistem"),
        pick("Updates", "Güncellemeler"),
    ]
}
fn layout() -> Layout {
    let q = normalize(QUERY.lock().unwrap().trim());
    let current = PAGE.load(Relaxed);
    let pages = names();
    let mut rows = vec![];
    let mut y = TOP;
    if q.is_empty() && current == 0 {
        rows.push(Row {
            id: -2,
            name: "",
            y,
        });
        y += 133;
    }
    let mut section = |page: i32, title: &'static str, opts: &[(i32, &'static str)]| {
        if q.is_empty() && page != current {
            return;
        }
        let all = q.is_empty()
            || normalize(title).contains(&q)
            || normalize(pages[page as usize]).contains(&q);
        let mut first = true;
        for &(id, name) in opts {
            if !all && !normalize(name).contains(&q) {
                continue;
            }
            if first {
                rows.push(Row {
                    id: -1,
                    name: title,
                    y,
                });
                y += 39;
                first = false;
            }
            rows.push(Row { id, name, y });
            y += 48;
        }
        if !first {
            y += 15;
        }
    };
    section(
        0,
        pick("Island behavior", "Ada davranışı"),
        &[
            (100, pick("Enable Dynamic Island", "Dinamik Ada’yı aç")),
            (
                107,
                pick("Expand on track change", "Şarkı değişince genişlet"),
            ),
            (
                106,
                pick("Show live waveform", "Canlı ses dalgasını göster"),
            ),
            (
                108,
                pick("Show lyrics in the island", "Adada şarkı sözlerini göster"),
            ),
        ],
    );
    section(
        0,
        pick("Visibility", "Görünürlük"),
        &[(
            116,
            pick(
                "Only show for 4 s on track change",
                "Şarkı değişince 4 saniye göster",
            ),
        )],
    );
    section(
        1,
        pick("Appearance", "Görünüm"),
        &[
            (101, pick("Show album cover", "Albüm kapağını göster")),
            (102, pick("Use album colors", "Albüm renklerini kullan")),
            (81, pick("Player size", "Oynatıcı boyutu")),
            (41, pick("Opacity", "Opaklık")),
        ],
    );
    section(
        1,
        pick("Screen and position", "Ekran ve konum"),
        &[
            (86, pick("Monitor", "Monitör")),
            (
                113,
                pick("Snap to screen edges", "Ekran kenarlarına hizala"),
            ),
            (114, pick("Remember position", "Konumu hatırla")),
            (42, pick("Player position", "Oynatıcı konumu")),
        ],
    );
    section(
        2,
        pick("Spotify volume", "Spotify ses seviyesi"),
        &[
            (
                104,
                pick(
                    "Lower volume when Discord plays audio",
                    "Discord’dan ses gelince müziği kıs",
                ),
            ),
            (
                105,
                pick(
                    "Change volume with the mouse wheel",
                    "Fare tekerleğiyle sesi ayarla",
                ),
            ),
        ],
    );
    section(
        2,
        pick("Lyrics", "Şarkı sözleri"),
        &[(
            103,
            pick("Open in a side panel", "Şarkı sözlerini yan panelde aç"),
        )],
    );
    section(
        3,
        pick("Game mode", "Oyun modu"),
        &[
            (
                115,
                pick("Pass clicks through to the game", "Tıklamaları oyuna geçir"),
            ),
            (
                117,
                pick(
                    "Reduce animations in full screen",
                    "Tam ekranda animasyonları azalt",
                ),
            ),
            (
                118,
                pick(
                    "Streamer mode · Hide from capture",
                    "Yayıncı modu · Kayıtta gizle",
                ),
            ),
        ],
    );
    section(
        3,
        pick("Game profiles", "Oyun profilleri"),
        &[
            (
                87,
                pick(
                    "Counter-Strike 2 · Dynamic Island",
                    "Counter-Strike 2 · Dinamik Ada",
                ),
            ),
            (70, pick("Game file (.exe)", "Oyun dosyası (.exe)")),
        ],
    );
    if profiles::info().is_some() {
        section(
            3,
            pick("Selected profile", "Seçili profil"),
            &[
                (77, pick("Game", "Oyun")),
                (73, pick("Player size", "Oynatıcı boyutu")),
                (74, pick("Opacity", "Opaklık")),
                (75, pick("Position", "Konum")),
                (76, pick("Game profile", "Oyun profili")),
            ],
        );
    }
    section(
        4,
        pick("Playback", "Oynatma"),
        &[
            (60, pick("Previous track", "Önceki şarkı")),
            (61, pick("Play / pause", "Oynat / duraklat")),
            (62, pick("Next track", "Sonraki şarkı")),
        ],
    );
    section(
        4,
        pick("Volume", "Ses seviyesi"),
        &[
            (63, pick("Volume down", "Sesi azalt")),
            (64, pick("Volume up", "Sesi artır")),
        ],
    );
    section(
        5,
        pick("General", "Genel"),
        &[
            (80, pick("App language", "Uygulama dili")),
            (
                112,
                pick("Detect Spotify Web Player", "Spotify Web Player’ı algıla"),
            ),
        ],
    );
    section(
        5,
        pick("Startup and exit", "Başlangıç ve çıkış"),
        &[
            (109, pick("Launch with Spotify", "Spotify ile başlat")),
            (110, pick("Launch at Windows sign-in", "Windows ile başlat")),
            (111, pick("Quit with Spotify", "Spotify ile kapat")),
        ],
    );
    section(
        6,
        pick("Installed version", "Kurulu sürüm"),
        &[(89, concat!("Kip   ", env!("CARGO_PKG_VERSION")))],
    );
    section(
        6,
        pick("GitHub Releases", "GitHub Releases"),
        &[
            (119, pick("Automatic updates", "Otomatik güncellemeler")),
            (88, updates::status()),
        ],
    );
    Layout {
        rows,
        max: (y - 5 - H).max(0),
    }
}

unsafe fn sidebar(dc: HDC, hot: i32) {
    shape(dc, 0, 0, 200, H, 0, 0x0b0b0b);
    DrawIconEx(dc, 22, 23, app_logo(), 34, 34, 0, nil(), DI_NORMAL);
    label(dc, "Kip", 67, 21, 115, 26, true, WHITE, false);
    let icons = [
        "\u{e91b}", "\u{e768}", "\u{e767}", "\u{e7fc}", "\u{e765}", "\u{e713}", "\u{e895}",
    ];
    for (i, name) in names().iter().enumerate() {
        let y = NAV_Y + i as i32 * NAV_STEP;
        let active = PAGE.load(Relaxed) == i as i32;
        let hover = hot == 130 + i as i32;
        if active || hover {
            shape(
                dc,
                12,
                y,
                176,
                43,
                14,
                if active { 0x262626 } else { 0x191919 },
            );
        }
        let c = if active {
            SPOT
        } else if hover {
            WHITE
        } else {
            TEXT
        };
        if i == 0 {
            shape(dc, 25, y + 15, 24, 13, 13, c);
            shape(
                dc,
                27,
                y + 17,
                20,
                9,
                9,
                if active {
                    0x262626
                } else if hover {
                    0x191919
                } else {
                    0x0b0b0b
                },
            );
            shape(dc, 30, y + 19, 5, 5, 5, c);
        } else {
            glyph(dc, icons[i], 24, y + 12, c);
        }
        label(
            dc,
            name,
            60,
            y + 12,
            128,
            15,
            active,
            if active || hover { WHITE } else { TEXT },
            false,
        );
    }
}
unsafe fn preview(dc: HDC, y: i32) {
    let mid = (L + END) / 2;
    let saved = SaveDC(dc);
    let region = CreateRoundRectRgn(L, y + 3, END + 1, y + 120, 24, 24);
    ExtSelectClipRgn(dc, region, RGN_AND);
    DeleteObject(region);
    let m = MEDIA.lock().unwrap();
    let a = if THEME.load(Relaxed) {
        prefs::accent(&m)
    } else {
        SPOT
    };
    for i in 0..117 {
        let v = 1. - ((i as f32 - 56.) / 72.).powi(2);
        shape(
            dc,
            L,
            y + 3 + i,
            END - L,
            1,
            0,
            mix(0x191919, a, 0.06 + v * 0.14),
        );
    }
    for i in 0..86 {
        let height =
            (6. + (i as f32 * 0.43).sin().abs() * 32. + (i as f32 * 1.3).sin().abs() * 13.) as i32;
        for dir in [-1, 1] {
            let x = mid + dir * (158 + i * 6);
            if x > L && x < END - 3 {
                shape(
                    dc,
                    x,
                    y + 61 - height / 2,
                    3,
                    height,
                    3,
                    mix(0x202020, a, 0.42),
                );
            }
        }
    }
    shape(dc, mid - 147, y + 31, 294, 62, 62, 0x030303);
    let (title, artist) = m.key.rsplit_once(" / ").unwrap_or(("Kip", "Spotify"));
    if ART.load(Relaxed) && m.art.len() >= 320 * 320 * 4 {
        let mut b: BITMAPINFO = zeroed();
        b.bmiHeader.biSize = 40;
        b.bmiHeader.biWidth = 320;
        b.bmiHeader.biHeight = -320;
        b.bmiHeader.biBitCount = 32;
        b.bmiHeader.biPlanes = 1;
        let clip = SaveDC(dc);
        let r = CreateRoundRectRgn(mid - 134, y + 41, mid - 91, y + 84, 13, 13);
        ExtSelectClipRgn(dc, r, RGN_AND);
        DeleteObject(r);
        SetStretchBltMode(dc, HALFTONE);
        StretchDIBits(
            dc,
            mid - 134,
            y + 41,
            42,
            42,
            0,
            0,
            320,
            320,
            m.art.as_ptr().cast(),
            &b,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        RestoreDC(dc, clip);
    } else {
        DrawIconEx(
            dc,
            mid - 134,
            y + 41,
            app_logo(),
            42,
            42,
            0,
            nil(),
            DI_NORMAL,
        );
    }
    label(dc, title, mid - 80, y + 41, 177, 16, true, WHITE, false);
    label(dc, artist, mid - 80, y + 63, 177, 14, false, TEXT, false);
    for (i, n) in [9, 19, 27, 15, 22, 10].iter().enumerate() {
        let h = if audio::LIVE.load(Relaxed) { *n } else { 4 };
        shape(dc, mid + 100 + i as i32 * 5, y + 62 - h / 2, 3, h, 3, a);
    }
    RestoreDC(dc, saved);
}
fn flag(id: i32) -> &'static AtomicBool {
    let flags = [
        &ISLAND,
        &ART,
        &THEME,
        &EXPAND,
        &audio::DUCK,
        &audio::WHEEL,
        &audio::LIVE,
        &island::POP,
        &island::ALLOW_LYRICS,
        &START,
        &install::LOGIN,
        &EXIT,
        &web::ENABLED,
        &SNAP,
        &REMEMBER,
        &CLICK,
        &AUTO,
        &FPS,
        &display::STREAM,
        &updates::ENABLED,
    ];
    flags[(id - 100) as usize]
}
fn options(id: i32) -> Vec<(i32, String)> {
    if id == 86 {
        return display::choices();
    }
    let values: &[(i32, &str)] = match id {
        87 => &[
            (90, pick("Default", "Varsayılan")),
            (91, pick("Right of score", "Skorun sağında")),
            (92, pick("Left of score", "Skorun solunda")),
        ],
        80 => &[(51, "Türkçe"), (50, "English")],
        81 => &[
            (30, "220 px"),
            (31, "280 px"),
            (32, "340 px"),
            (33, "400 px"),
        ],
        _ => &[],
    };
    values.iter().map(|(k, s)| (*k, s.to_string())).collect()
}
fn chosen(id: i32) -> i32 {
    if id == 87 {
        return 90 + profiles::CS_MODE.load(Relaxed);
    }
    if id == 86 {
        return display::chosen();
    }
    if id == 80 {
        50 + lang::TR.load(Relaxed) as i32
    } else {
        30 + [220, 280, 340, 400]
            .iter()
            .position(|n| *n == SIZE.load(Relaxed))
            .unwrap_or(1) as i32
    }
}
impl Layout {
    fn offset(&self) -> i32 {
        SCROLL.load(Relaxed).clamp(0, self.max)
    }
    fn thumb(&self) -> (i32, i32) {
        let h = H - TOP;
        let len = (h * h / (h + self.max)).max(40);
        (TOP + self.offset() * (h - len) / self.max.max(1), len)
    }
    fn menu(&self) -> Option<(i32, i32)> {
        let id = MENU.load(Relaxed);
        if id < 0 {
            return None;
        }
        let y = self.rows.iter().find(|r| r.id == id)?.y - self.offset();
        let height = options(id).len() as i32 * 36;
        Some((
            id,
            if y + 43 + height > H - 6 {
                (y - height - 1).max(TOP + 4)
            } else {
                y + 43
            },
        ))
    }
    fn index(&self, x: i32, y: i32) -> i32 {
        if !(0..W).contains(&x) || !(0..H).contains(&y) {
            return -1;
        }
        if let Some((id, top)) = self.menu() {
            if (END - 188..END).contains(&x) && y >= top {
                if let Some(item) = options(id).get(((y - top) / 36) as usize) {
                    return item.0;
                }
            }
            return 84;
        }
        if (12..188).contains(&x) && (NAV_Y..NAV_Y + NAV_STEP * 7).contains(&y) {
            return 130 + (y - NAV_Y) / NAV_STEP;
        }
        if y < TOP {
            if x >= W - 43 && y < 57 {
                return 99;
            }
            if (22..62).contains(&y) {
                if SEARCH.load(Relaxed) && x >= END - 54 && x < END - 18 {
                    return 83;
                }
                if (if SEARCH.load(Relaxed) {
                    END - 258
                } else {
                    END - 58
                }..END - 18)
                    .contains(&x)
                {
                    return 82;
                }
            }
            return -1;
        }
        if self.max > 0 && x >= W - 15 {
            return 85;
        }
        if !(L..END).contains(&x) {
            return -1;
        }
        let sy = y + self.offset();
        for r in &self.rows {
            if r.id < 0 || r.id == 89 || !(r.y..r.y + 48).contains(&sy) {
                continue;
            }
            return match r.id {
                77 if x >= END - 36 => 72,
                77 if (END - 330..END - 252).contains(&x) => 71,
                77 => -1,
                41 if x < SLIDER - 8 => -1,
                _ => r.id,
            };
        }
        -1
    }
}
static SWITCH: Mutex<Option<(i32, std::time::Instant)>> = Mutex::new(None);
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let channel = |n: u32| {
        let a = ((a >> n) & 255) as f32;
        let b = ((b >> n) & 255) as f32;
        ((a + (b - a) * t).round() as u32) << n
    };
    channel(0) | channel(8) | channel(16)
}
unsafe fn toggle(dc: HDC, id: i32, y: i32, on: bool) {
    let mut t = if on { 1. } else { 0. };
    if let Some((k, start)) = *SWITCH.lock().unwrap() {
        if k == id {
            let p = smooth((start.elapsed().as_secs_f32() / 0.175).min(1.));
            t = if on { p } else { 1. - p };
        }
    }
    let bg = if HOT.load(Relaxed) == id {
        HOVER_BG
    } else {
        CARD
    };
    let track = mix(0x575352, GREEN, t);
    let knob = mix(0xfafafa, 0x191710, t);
    let mut pixels = [0u32; 44 * 24];
    for (i, pixel) in pixels.iter_mut().enumerate() {
        let x = (i % 44) as f32 + 0.5;
        let dy = (i / 44) as f32 - 11.5;
        let coverage =
            |cx: f32, r: f32| (r + 0.5 - ((x - cx).powi(2) + dy * dy).sqrt()).clamp(0., 1.);
        let fill = mix(bg, track, coverage(x.clamp(12., 32.), 12.));
        let c = mix(fill, knob, coverage(12. + 20. * t, 9.));
        *pixel = (c & 0xff00) | ((c >> 16) & 255) | ((c & 255) << 16);
    }
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader.biSize = 40;
    info.bmiHeader.biWidth = 44;
    info.bmiHeader.biHeight = -24;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    SetDIBitsToDevice(
        dc,
        R - 65,
        y,
        44,
        24,
        0,
        0,
        0,
        24,
        pixels.as_ptr().cast(),
        &info,
        DIB_RGB_COLORS,
    );
}
unsafe fn glyph(dc: HDC, s: &str, x: i32, y: i32, c: u32) {
    label(dc, s, x, y, 26, 17, false, c, true);
}
unsafe fn chip(dc: HDC, id: i32, x: i32, y: i32, w: i32, text: &str, primary: bool) {
    let hot = HOT.load(Relaxed) == id;
    let color = match (primary, hot) {
        (true, true) => 0x9cf58b,
        (true, false) => GREEN,
        (false, true) => 0x46413f,
        _ => 0x343030,
    };
    shape(dc, x, y, w, 44, 18, color);
    label(
        dc,
        text,
        x + 3,
        y + 12,
        w - 6,
        15,
        true,
        if primary { RAIL } else { WHITE },
        true,
    );
}
unsafe fn switch(dc: HDC, id: i32, y: i32, on: bool) {
    let mut t = if on { 1. } else { 0. };
    if let Some((k, start)) = *SWITCH.lock().unwrap() {
        if k == id {
            let p = smooth((start.elapsed().as_secs_f32() / 0.175).min(1.));
            t = if on { p } else { 1. - p };
        }
    }
    let bg = BG_SETTINGS;
    let track = mix(0x727272, SPOT, t);
    let knob = 0x000000;
    let mut pixels = [0u32; 32 * 16];
    for (i, pixel) in pixels.iter_mut().enumerate() {
        let x = (i % 32) as f32 + 0.5;
        let dy = (i / 32) as f32 - 7.5;
        let coverage =
            |cx: f32, r: f32| (r + 0.5 - ((x - cx).powi(2) + dy * dy).sqrt()).clamp(0., 1.);
        let fill = mix(bg, track, coverage(x.clamp(8., 24.), 8.));
        let c = mix(fill, knob, coverage(8. + 16. * t, 6.));
        *pixel = (c & 0xff00) | ((c >> 16) & 255) | ((c & 255) << 16);
    }
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader.biSize = 40;
    info.bmiHeader.biWidth = 32;
    info.bmiHeader.biHeight = -16;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    SetDIBitsToDevice(
        dc,
        END - 32,
        y,
        32,
        16,
        0,
        0,
        0,
        16,
        pixels.as_ptr().cast(),
        &info,
        DIB_RGB_COLORS,
    );
}

unsafe fn render(dc: HDC) {
    let list = layout();
    let hot = HOT.load(Relaxed);
    SelectObject(dc, GetStockObject(NULL_PEN));
    SetBkMode(dc, TRANSPARENT as i32);
    shape(dc, 0, 0, W, H, 0, BG_SETTINGS);
    sidebar(dc, hot);
    label(
        dc,
        if SEARCH.load(Relaxed) {
            pick("Search", "Ara")
        } else {
            names()[PAGE.load(Relaxed) as usize]
        },
        L,
        21,
        300,
        27,
        true,
        WHITE,
        false,
    );
    visuals::icon_at(
        dc,
        W - 26,
        27,
        18,
        5,
        if hot == 99 { WHITE } else { TEXT },
        false,
    );
    if SEARCH.load(Relaxed) {
        shape(dc, END - 258, 23, 240, 38, 8, 0x303030);
        glyph(dc, "\u{e721}", END - 294, 33, TEXT);
        let q = QUERY.lock().unwrap();
        let value = if q.is_empty() {
            pick("Search settings", "Ayarlarda ara").to_string()
        } else {
            format!("{}{}", q, if TYPING.load(Relaxed) { "|" } else { "" })
        };
        label(
            dc,
            &value,
            END - 219,
            32,
            166,
            15,
            false,
            if q.is_empty() { TEXT } else { WHITE },
            false,
        );
        visuals::icon_at(dc, END - 36, 42, 14, 5, WHITE, false);
    } else {
        if hot == 82 {
            shape(dc, END - 58, 22, 40, 40, 40, 0x292929);
        }
        glyph(dc, "\u{e721}", END - 51, 33, WHITE);
    }
    if list.offset() > 0 {
        shape(dc, 200, TOP - 1, W, 1, 0, 0x242424);
    }
    let state = SaveDC(dc);
    IntersectClipRect(dc, 0, TOP, W, H);
    if list.rows.is_empty() {
        label(
            dc,
            pick("No results found", "Sonuç bulunamadı"),
            L,
            TOP + 20,
            500,
            16,
            false,
            TEXT,
            false,
        );
    }
    for row in &list.rows {
        let y = row.y - list.offset();
        if y + 52 < TOP || y >= H {
            continue;
        }
        let id = row.id;
        let hover = hot == id;
        if id == -2 {
            preview(dc, y);
            continue;
        }
        if id < 0 {
            label(dc, row.name, L, y + 6, END - L, 18, true, WHITE, false);
            shape(dc, L, y + 36, END - L, 1, 0, 0x292929);
            continue;
        }
        let width = match id {
            100..=119 => END - L - 56,
            77 => END - L - 340,
            41 => SLIDER - L - 60,
            _ => END - L - 206,
        };
        label(
            dc,
            row.name,
            L,
            y + 13,
            width,
            16,
            false,
            if hover { WHITE } else { TEXT },
            false,
        );
        match id {
            100..=119 => switch(dc, id, y + 14, flag(id).load(Relaxed)),
            80 | 81 | 86 | 87 | 73..=75 => {
                let text = if id < 80 {
                    profiles::info()
                        .map(|p| p[(id - 71) as usize].clone())
                        .unwrap_or_default()
                } else {
                    options(id)
                        .iter()
                        .find(|v| v.0 == chosen(id))
                        .unwrap()
                        .1
                        .to_string()
                };
                shape(
                    dc,
                    END - 188,
                    y + 5,
                    188,
                    36,
                    7,
                    if hover { 0x454545 } else { 0x333333 },
                );
                label(dc, &text, END - 176, y + 13, 144, 15, false, WHITE, false);
                glyph(
                    dc,
                    if id < 80 { "\u{e76c}" } else { "\u{e70d}" },
                    END - 32,
                    y + 14,
                    TEXT,
                );
            }
            41 => {
                let a = ALPHA.load(Relaxed);
                let len = (a - 10) * 180 / 90;
                label(
                    dc,
                    &format!("{a}%"),
                    SLIDER - 60,
                    y + 14,
                    50,
                    14,
                    false,
                    TEXT,
                    true,
                );
                shape(dc, SLIDER, y + 21, 180, 4, 4, 0x535353);
                if len > 0 {
                    shape(
                        dc,
                        SLIDER,
                        y + 21,
                        len,
                        4,
                        4,
                        if hover || SLIDING.load(Relaxed) {
                            SPOT
                        } else {
                            WHITE
                        },
                    );
                }
                shape(dc, SLIDER + len - 6, y + 17, 12, 12, 12, WHITE);
            }
            42 | 70 | 76 | 88 | 60..=64 => {
                let edit = shortcuts::EDIT.load(Relaxed) == id - 60 && id >= 60 && id <= 64;
                let name = match id {
                    88 => pick("Check now", "Şimdi denetle").into(),
                    42 => pick("Center player", "Ortala").to_string(),
                    70 => pick("Choose game", "Oyun seç").to_string(),
                    76 => pick("Remove profile", "Profili kaldır").to_string(),
                    _ => shortcuts::name((id - 60) as usize),
                };
                let width = if (60..=64).contains(&id) { 188 } else { 144 };
                shape(
                    dc,
                    END - width,
                    y + 5,
                    width,
                    36,
                    36,
                    if edit {
                        SPOT
                    } else if hover {
                        WHITE
                    } else {
                        0x747474
                    },
                );
                shape(dc, END - width + 1, y + 6, width - 2, 34, 34, BG_SETTINGS);
                label(
                    dc,
                    &name,
                    END - width + 5,
                    y + 14,
                    width - 10,
                    14,
                    true,
                    if edit { SPOT } else { WHITE },
                    true,
                );
            }
            77 => {
                if let Some(p) = profiles::info() {
                    glyph(dc, "\u{e76b}", END - 325, y + 14, WHITE);
                    label(dc, &p[0], END - 294, y + 13, 258, 15, true, WHITE, true);
                    glyph(dc, "\u{e76c}", END - 31, y + 14, WHITE);
                }
            }
            _ => (),
        }
    }
    if list.max > 0 {
        let (y, h) = list.thumb();
        shape(
            dc,
            W - 11,
            y,
            9,
            h,
            0,
            if hot == 85 { 0xaaaaaa } else { 0x555555 },
        );
    }
    if let Some((id, y)) = list.menu() {
        let opts = options(id);
        shape(
            dc,
            END - 192,
            y - 4,
            196,
            opts.len() as i32 * 36 + 8,
            9,
            0x303030,
        );
        for (i, &(k, ref s)) in opts.iter().enumerate() {
            let dy = y + i as i32 * 36;
            if k == hot {
                shape(dc, END - 188, dy, 188, 36, 5, 0x474747);
            }
            label(
                dc,
                s,
                END - 176,
                dy + 8,
                142,
                15,
                false,
                if k == chosen(id) { SPOT } else { WHITE },
                false,
            );
            if k == chosen(id) {
                glyph(dc, "\u{e73e}", END - 32, dy + 9, SPOT);
            }
        }
    }
    RestoreDC(dc, state);
    let error = shortcuts::ERROR.load(Relaxed);
    if error || shortcuts::EDIT.load(Relaxed) >= 0 {
        shape(dc, L + 180, 20, END - L - 180, 46, 8, BG_SETTINGS);
        let msg = if error {
            pick("Shortcut unavailable", "Kısayol kullanılamıyor")
        } else {
            pick(
                "Ctrl / Alt + key, F1–F24    Delete: clear    Esc: cancel",
                "Ctrl / Alt + tuş, F1–F24    Delete ile sil    Esc ile iptal et",
            )
        };
        label(
            dc,
            msg,
            L + 180,
            32,
            END - L - 180,
            14,
            false,
            if error { 0x8888ff } else { TEXT },
            true,
        );
    }
}
unsafe fn app_logo() -> HICON {
    static LOGO: OnceLock<usize> = OnceLock::new();
    *LOGO.get_or_init(|| app_icon(40) as usize) as HICON
}
unsafe fn draw(h: HWND) {
    let mut ps = zeroed();
    let dst = BeginPaint(h, &mut ps);
    let dc = CreateCompatibleDC(dst);
    let bmp = CreateCompatibleBitmap(dst, W, H);
    let old = SelectObject(dc, bmp);
    render(dc);
    BitBlt(dst, 0, 0, W, H, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    EndPaint(h, &ps);
}
unsafe fn opacity(x: i32) {
    ALPHA.store(10 + ((x - SLIDER).clamp(0, 180) + 1) / 2, Relaxed);
    style(player());
    style(side::hwnd());
}
unsafe fn change(id: i32) {
    let main = player();
    let island = ISLAND.load(Relaxed);
    match id {
        100..=119 => {
            let v = flag(id);
            let old = (START.load(Relaxed), install::LOGIN.load(Relaxed));
            v.fetch_xor(true, Relaxed);
            if matches!(id, 109 | 110) {
                if id == 109 {
                    install::LOGIN.store(false, Relaxed);
                } else {
                    START.store(false, Relaxed);
                }
                if let Err(e) = install::startup() {
                    START.store(old.0, Relaxed);
                    install::LOGIN.store(old.1, Relaxed);
                    install::problem(nil(), e);
                    return;
                }
            }
            if matches!(id, 104..=108 | 112) {
                if !island::ALLOW_LYRICS.load(Relaxed) {
                    island::PIN.store(false, Relaxed);
                }
                save();
                InvalidateRect(main, nil(), 0);
                return;
            }
        }
        30..=33 => SIZE.store([220, 280, 340, 400][(id - 30) as usize], Relaxed),
        42 => {
            ISLAND.store(false, Relaxed);
            MINI.store(false, Relaxed);
            let r = area(main);
            let n = SIZE.load(Relaxed);
            SetWindowPos(
                main,
                HWND_TOPMOST,
                (r.left + r.right - n) / 2,
                (r.top + r.bottom - n) / 2,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        _ => return,
    }
    if island && !ISLAND.load(Relaxed) && id != 42 {
        MINI.store(true, Relaxed);
    }
    if !ISLAND.load(Relaxed) && !MINI.load(Relaxed) {
        remember(main);
    }
    mode(main);
    save();
    ShowWindow(main, SW_SHOWNOACTIVATE);
    shown(main);
    update(main);
}

fn scroll(y: i32) {
    MENU.store(-1, Relaxed);
    HOT.store(-1, Relaxed);
    SCROLL.store(y.clamp(0, layout().max), Relaxed);
}
fn reset_search() {
    SEARCH.store(false, Relaxed);
    TYPING.store(false, Relaxed);
    QUERY.lock().unwrap().clear();
    scroll(0);
}
unsafe extern "system" fn events(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    let x = l as i16 as i32;
    let y = (l >> 16) as i16 as i32;
    match msg {
        m if m == WM_APP + 85 => (),
        WM_PAINT => {
            draw(h);
            return 0;
        }
        WM_TIMER if w == 72 => {
            let mut anim = SWITCH.lock().unwrap();
            if anim
                .as_ref()
                .is_none_or(|a| a.1.elapsed().as_millis() >= 175)
            {
                KillTimer(h, 72);
                *anim = None;
            }
        }
        WM_ERASEBKGND => return 1,
        0x02A3 => {
            HOT.store(-1, Relaxed);
        }
        WM_DISPLAYCHANGE => {
            display::refresh();
            MENU.store(-1, Relaxed);
        }
        WM_KILLFOCUS | WM_DESTROY => {
            shortcuts::EDIT.store(-1, Relaxed);
            shortcuts::ERROR.store(false, Relaxed);
            MENU.store(-1, Relaxed);
            if msg == WM_DESTROY {
                return 0;
            }
        }
        WM_KEYDOWN | WM_SYSKEYDOWN if shortcuts::EDIT.load(Relaxed) >= 0 => {
            if l & (1 << 30) == 0 {
                shortcuts::key(w as u32);
            }
        }
        WM_KEYDOWN => {
            let offset = layout().offset();
            match w {
                27 if MENU.load(Relaxed) >= 0 => {
                    MENU.store(-1, Relaxed);
                }
                27 if SEARCH.load(Relaxed) => reset_search(),
                27 => {
                    DestroyWindow(h);
                    return 0;
                }
                70 if GetKeyState(17) < 0 => {
                    SEARCH.store(true, Relaxed);
                    TYPING.store(true, Relaxed);
                }
                33 => scroll(offset - 400),
                34 => scroll(offset + 400),
                36 => scroll(0),
                35 => scroll(i32::MAX),
                38 => scroll(offset - 46),
                40 => scroll(offset + 46),
                _ => return DefWindowProcW(h, msg, w, l),
            }
        }
        WM_CHAR if TYPING.load(Relaxed) && shortcuts::EDIT.load(Relaxed) < 0 => {
            if let Some(c) = char::from_u32(w as u32) {
                let mut q = QUERY.lock().unwrap();
                if c == '\u{8}' {
                    q.pop();
                } else if !c.is_control() && q.chars().count() < 26 {
                    q.push(c);
                }
                drop(q);
                scroll(0);
            }
        }
        WM_MOUSEWHEEL => {
            let delta = (w >> 16) as i16 as i32;
            scroll(layout().offset() - delta * 105 / 120);
        }
        WM_MOUSEMOVE => {
            let list = layout();
            let drag = DRAG_Y.load(Relaxed);
            if drag >= 0 {
                let range = H - TOP - list.thumb().1;
                if range > 0 {
                    scroll((y - drag - TOP) * list.max / range);
                }
            } else if SLIDING.load(Relaxed) {
                opacity(x);
            } else {
                let id = list.index(x, y);
                if id >= 0 {
                    SetCursor(LoadCursorW(nil(), IDC_HAND));
                }
                if HOT.swap(id, Relaxed) == id {
                    return 0;
                }
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut track);
            }
        }
        WM_LBUTTONDOWN => {
            TYPING.store(false, Relaxed);
            let list = layout();
            let id = list.index(x, y);
            MENU.store(-1, Relaxed);
            shortcuts::EDIT.store(-1, Relaxed);
            shortcuts::ERROR.store(false, Relaxed);
            match id {
                99 => {
                    DestroyWindow(h);
                    return 0;
                }
                130..=136 => {
                    PAGE.store(id - 130, Relaxed);
                    reset_search();
                }
                88 => updates::run(true),
                90..=92 => {
                    profiles::CS_MODE.store(id - 90, Relaxed);
                    save();
                }
                200.. => display::choose(id),
                80 | 81 | 86 | 87 => {
                    MENU.store(id, Relaxed);
                }
                82 => {
                    SEARCH.store(true, Relaxed);
                    TYPING.store(true, Relaxed);
                }
                83 => reset_search(),
                85 => {
                    let (top, len) = list.thumb();
                    if (top..top + len).contains(&y) {
                        DRAG_Y.store(y - top, Relaxed);
                        SetCapture(h);
                    } else {
                        scroll(list.offset() + if y < top { -400 } else { 400 });
                    }
                }
                60..=64 => {
                    shortcuts::EDIT.store(id - 60, Relaxed);
                }
                70..=76 => profiles::edit(h, id),
                50 | 51 => {
                    lang::TR.store(id == 51, Relaxed);
                    reset_search();
                    save();
                    SetWindowTextW(h, wide(pick("Kip Settings", "Kip Ayarları")).as_ptr());
                    InvalidateRect(player(), nil(), 0);
                    side::refresh(player());
                }
                41 => {
                    SLIDING.store(true, Relaxed);
                    SetCapture(h);
                    opacity(x);
                }
                -1 if y < TOP => {
                    SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
                }
                100..=119 => {
                    *SWITCH.lock().unwrap() = Some((id, std::time::Instant::now()));
                    SetTimer(h, 72, 15, None);
                    if id == 119 {
                        if !updates::ENABLED.fetch_xor(true, Relaxed) {
                            updates::run(false);
                        }
                        save();
                    } else if id == 118 {
                        display::stream(h);
                    } else {
                        change(id);
                    }
                }
                _ => change(id),
            }
        }
        WM_CAPTURECHANGED | WM_LBUTTONUP => {
            let sliding = SLIDING.swap(false, Relaxed);
            let dragging = DRAG_Y.swap(-1, Relaxed) >= 0;
            if msg == WM_LBUTTONUP && (sliding || dragging) {
                ReleaseCapture();
            }
            if sliding {
                save();
            }
        }
        _ => return DefWindowProcW(h, msg, w, l),
    }
    InvalidateRect(h, nil(), 0);
    0
}
#[cfg(test)]
static TEST_LOCK: Mutex<()> = Mutex::new(());
#[test]
fn settings_controls() {
    let _guard = TEST_LOCK.lock().unwrap();
    let mut ids = vec![];
    for page in 0..7 {
        PAGE.store(page, Relaxed);
        let list = layout();
        assert_eq!(list.index(32, NAV_Y + page * NAV_STEP + 18), 130 + page);
        for r in list
            .rows
            .iter()
            .filter(|r| r.id >= 0 && r.id != 77 && r.id != 89)
        {
            ids.push(r.id);
            scroll(r.y - 200);
            let y = r.y - list.offset() + 23;
            assert_eq!(list.index(END - 20, y), r.id, "{}", r.name);
            if !options(r.id).is_empty() {
                MENU.store(r.id, Relaxed);
                let (_, top) = list.menu().unwrap();
                for (i, option) in options(r.id).iter().enumerate() {
                    assert_eq!(list.index(END - 40, top + 18 + 36 * i as i32), option.0);
                }
                MENU.store(-1, Relaxed);
            }
        }
    }
    PAGE.store(0, Relaxed);
    for id in 100..=119 {
        assert_eq!(ids.iter().filter(|&&v| v == id).count(), 1);
    }
    assert_eq!(normalize("IŞIK İZİ"), "işik izi");
    *QUERY.lock().unwrap() = "spotify web".into();
    assert!(layout().rows.iter().any(|r| r.id == 112));
    reset_search();
}
#[cfg(test)]
#[test]
#[ignore]
fn preview_tabs() {
    unsafe {
        let _guard = TEST_LOCK.lock().unwrap();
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
        for i in 0..14 {
            PAGE.store(i % 7, Relaxed);
            lang::TR.store(i < 7, Relaxed);
            scroll(0);
            render(dc);
            GdiFlush();
            let buf = std::slice::from_raw_parts(bits as *const u8, (W * H * 4) as usize);
            assert!(buf.iter().filter(|c| **c > 170).count() > 1000);
            if let Ok(path) = std::env::var("KIP_PREVIEW") {
                std::fs::write(format!("{path}/prefs{i}.bgra"), buf).unwrap();
            }
        }
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        ReleaseDC(nil(), screen);
        scroll(0);
        PAGE.store(0, Relaxed);
        lang::TR.store(tr, Relaxed);
    }
}
