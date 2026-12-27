#![windows_subsystem = "windows"]
#[cfg(windows)]
core::arch::global_asm!(
    include_str!(concat!(env!("OUT_DIR"), "/icon.s")),
    options(raw)
);
mod artists;
mod audio;
mod display;
mod install;
mod island;
mod profiles;
mod shortcuts;
mod spotify;
mod updates;
mod web;
static CREDITS_REFRESH: OnceLock<mpsc::SyncSender<i32>> = OnceLock::new();
mod glow;
mod lang;
mod lyrics;
mod prefs;
mod settings;
mod side;
static EXPAND: AtomicBool = AtomicBool::new(true);
fn expanded() -> bool {
    lyrics::OPEN.load(Relaxed) && EXPAND.load(Relaxed)
}
fn overlay() -> bool {
    lyrics::OPEN.load(Relaxed) && !EXPAND.load(Relaxed)
}
unsafe fn lyric_timer(h: HWND) {
    if lyrics::OPEN.load(Relaxed) && IsWindowVisible(h) != 0 {
        SetTimer(h, 5, if prefs::LOW.load(Relaxed) { 180 } else { 15 }, None);
    } else {
        KillTimer(h, 5);
    }
}
mod visuals;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::{
    mem::zeroed,
    ptr::null_mut as nil,
    sync::{mpsc, Mutex, OnceLock},
    time::Duration,
};
use windows::Graphics::Imaging::*;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
static TRACK_CHANGE: AtomicBool = AtomicBool::new(false);
static FADE: AtomicI32 = AtomicI32::new(18);
static PANEL: AtomicI32 = AtomicI32::new(0);
static RIGHT: AtomicBool = AtomicBool::new(false);
static LAST: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static OLD: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
fn smooth(x: f32) -> f32 {
    x * x * (3. - 2. * x)
}
unsafe fn dispose_frame(f: &std::sync::atomic::AtomicUsize) {
    let v = f.swap(0, Relaxed);
    if v != 0 {
        DeleteObject(v as HBITMAP);
    }
}
unsafe fn begin_panel(h: HWND) {
    lyric_timer(h);
    if prefs::ISLAND.load(Relaxed) && !EXPAND.load(Relaxed) {
        island::setup(h, false);
        return;
    }
    if prefs::ISLAND.load(Relaxed) && prefs::LOW.load(Relaxed) {
        PANEL.store(if expanded() { 16 } else { 0 }, Relaxed);
        side::layout(h, false);
        return;
    }
    if prefs::LOW.load(Relaxed) || !EXPAND.load(Relaxed) {
        resize(h);
        return;
    }
    if IsWindowVisible(h) == 0 {
        resize(h);
        return;
    }
    SetTimer(h, 4, 15, None);
}
static REVEAL: AtomicI32 = AtomicI32::new(0);
fn open_controls() -> bool {
    OVER.load(Relaxed) || DRAG.load(Relaxed) >= 0
}
unsafe fn animate(h: HWND) {
    let current = REVEAL.load(Relaxed);
    let target = if open_controls() { 12 } else { 0 };
    if prefs::LOW.load(Relaxed) {
        REVEAL.store(target, Relaxed);
        InvalidateRect(h, nil(), 0);
        return;
    }
    if current != target {
        SetTimer(h, 2, 15, None);
    }
}
static HOVER: AtomicI32 = AtomicI32::new(0);
#[derive(Default)]
struct Media {
    key: String,
    bg: Option<glow::Backdrop>,
    art: Vec<u8>,
    pos: i64,
    time_ms: i64,
    stamp: Option<std::time::Instant>,
    dur: i64,
    since: Option<std::time::Instant>,
    covers: usize,
}
static MEDIA: Mutex<Media> = Mutex::new(Media {
    key: String::new(),
    bg: None,
    art: Vec::new(),
    pos: 0,
    time_ms: 0,
    stamp: None,
    dur: 0,
    since: None,
    covers: 0,
});
impl Media {
    fn playhead_ms(&self) -> i64 {
        let ms = (self.time_ms + self.stamp.map_or(0, |s| s.elapsed().as_millis() as i64)).max(0);
        if self.dur > 0 {
            ms.min(self.dur * 1000 + 999)
        } else {
            ms
        }
    }
}
// Spotify can publish the new title before its thumbnail. Look again shortly after a
// track change, and a little longer while there is no cover at all.
fn cover_due(age_ms: u128, tries: usize, empty: bool) -> bool {
    const AT: [u128; 5] = [700, 2000, 5000, 10_000, 20_000];
    tries < if empty { 5 } else { 3 } && age_ms >= AT[tries]
}
#[test]
fn late_cover_is_fetched_again() {
    assert!(!cover_due(100, 0, true));
    assert!(cover_due(800, 0, true));
    assert!(cover_due(800, 0, false));
    assert!(!cover_due(800, 1, false));
    assert!(cover_due(2100, 1, false));
    assert!(!cover_due(60_000, 3, false));
    assert!(cover_due(60_000, 3, true));
    assert!(!cover_due(60_000, 5, true));
}
// Some players never set LastUpdatedTime. Zero means unknown, not the year 1601.
fn since_update(updated: i64, now_ms: i64) -> i64 {
    if updated <= 0 {
        return 0;
    }
    (now_ms - updated / 10000).max(0)
}
#[test]
fn playhead_stays_inside_the_track() {
    let now = 13_400_000_000_000;
    assert_eq!(since_update((now - 1500) * 10000, now), 1500);
    assert_eq!(since_update((now + 50) * 10000, now), 0);
    assert_eq!(since_update(0, now), 0);
    let m = Media {
        time_ms: 500_000,
        dur: 180,
        ..Default::default()
    };
    assert_eq!(m.playhead_ms(), 180_999);
    let unknown = Media {
        time_ms: 500_000,
        ..Default::default()
    };
    assert_eq!(unknown.playhead_ms(), 500_000);
}
fn cover(
    p: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> windows::core::Result<Vec<u8>> {
    let stream = p.Thumbnail()?.OpenReadAsync()?.get()?;
    let d = BitmapDecoder::CreateAsync(&stream)?.get()?;
    let t = BitmapTransform::new()?;
    t.SetScaledWidth(320)?;
    t.SetScaledHeight(320)?;
    let pixels = d
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Ignore,
            &t,
            ExifOrientationMode::IgnoreExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )?
        .get()?
        .DetachPixelData()?;
    Ok(pixels.to_vec())
}
type State = (String, String, bool);
static NOW: Mutex<Option<State>> = Mutex::new(None);
static TX: OnceLock<mpsc::SyncSender<(i32, web::Target)>> = OnceLock::new();

fn read(m: &Manager) -> windows::core::Result<State> {
    if let Some((target, p)) = web::choose(m)? {
        let s = &target.session;
        let browser = target.web();
        let title = p.Title()?.to_string();
        let info = s.GetPlaybackInfo()?;
        let playing = info.PlaybackStatus()? == Status::Playing;
        lyrics::SHUFFLE.store(
            info.IsShuffleActive()
                .and_then(|x| x.Value())
                .map_or(-1, |x| x as i32),
            Relaxed,
        );
        lyrics::REPEAT.store(
            info.AutoRepeatMode()
                .and_then(|x| x.Value())
                .map_or(-1, |x| x.0),
            Relaxed,
        );
        let key = format!("{} / {}", title, p.Artist()?);
        let changed = MEDIA.lock().unwrap().key != key || web::active() != browser;
        let mut artist = if browser {
            p.Artist()?.to_string()
        } else {
            credits(
                &title,
                &p.Artist()?.to_string(),
                &p.AlbumArtist().unwrap_or_default().to_string(),
                &p.Subtitle().unwrap_or_default().to_string(),
            )
        };
        let full = if browser {
            String::new()
        } else {
            artists::get(&title, &p.Artist()?.to_string())
        };
        if full.len() > artist.len() {
            artist = full;
        }
        if !changed {
            if let Some((_, previous, _)) = NOW.lock().unwrap().as_ref() {
                if previous.len() > artist.len() && previous.starts_with(&p.Artist()?.to_string()) {
                    artist = previous.clone();
                }
            }
        }
        let due = !changed && {
            let m = MEDIA.lock().unwrap();
            m.since
                .is_some_and(|s| cover_due(s.elapsed().as_millis(), m.covers, m.art.is_empty()))
        };
        let art = if changed || due {
            cover(&p).unwrap_or_default()
        } else {
            vec![]
        };
        let bg = if changed || due {
            glow::Backdrop::sample(&art)
        } else {
            None
        };
        let (pos, dur) = s
            .GetTimelineProperties()
            .map(|t| {
                let dur = t.EndTime().map_or(0, |x| x.Duration / 10000000);
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as i64
                    + 11644473600000;
                let delta = if playing {
                    t.LastUpdatedTime()
                        .map_or(0, |x| since_update(x.UniversalTime, now))
                } else {
                    0
                };
                (t.Position().map_or(0, |x| x.Duration / 10000) + delta, dur)
            })
            .unwrap_or_default();
        {
            let mut m = MEDIA.lock().unwrap();
            if changed {
                if !m.key.is_empty() {
                    TRACK_CHANGE.store(true, Relaxed);
                }
                m.key = key;
                m.art = art;
                island::ART_VERSION.fetch_add(1, Relaxed);
                m.bg = bg;
                m.since = Some(std::time::Instant::now());
                m.covers = 0;
            } else if due {
                m.covers += 1;
                if !art.is_empty() && art != m.art {
                    m.art = art;
                    m.bg = bg;
                    island::ART_VERSION.fetch_add(1, Relaxed);
                    unsafe {
                        PostMessageW(prefs::player(), WM_APP, 0, 0);
                    }
                }
            }
            m.dur = dur;
            let estimate = m.playhead_ms();
            m.time_ms = if !changed && playing && m.stamp.is_some() && (estimate - pos).abs() < 90 {
                estimate + (pos - estimate) / 5
            } else {
                pos.max(0)
            };
            m.stamp = playing.then(std::time::Instant::now);
            m.pos = (m.time_ms / 1000).min(dur.max(0));
        }
        web::bind(Some(target));
        return Ok((
            if title.is_empty() {
                "Spotify".into()
            } else {
                title
            },
            artist,
            playing,
        ));
    }
    web::bind(None);
    if web::present() {
        return Ok((
            "Spotify Web".into(),
            lang::pick("Play a track in your browser", "Tarayıcıda bir şarkı çal").into(),
            false,
        ));
    }
    Ok((
        "Open Spotify".into(),
        "Play a track to get started".into(),
        false,
    ))
}
fn worker(hwnd: usize, rx: mpsc::Receiver<i32>) {
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(
            windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
        );
    }
    let mut manager = None;
    let mut follow = 0;
    loop {
        let state = (|| -> windows::core::Result<State> {
            if manager.is_none() {
                manager = Some(Manager::RequestAsync()?.get()?);
            }
            read(manager.as_ref().unwrap())
        })()
        .unwrap_or_else(|_| {
            manager = None;
            web::disconnected();
            ("Connecting".into(), "Windows media controls".into(), false)
        });
        {
            let mut now = NOW.lock().unwrap();
            if web::current().is_none() {
                *MEDIA.lock().unwrap() = Media::default();
            }
            if now.as_ref() != Some(&state)
                || lyrics::OPEN.load(Relaxed)
                || state.2
                || follow > 0
                || OVER.load(Relaxed)
            {
                *now = Some(state);
                unsafe {
                    PostMessageW(hwnd as HWND, WM_APP, 0, 0);
                }
            }
        }
        match rx.recv_timeout(Duration::from_millis(if follow > 0 { 95 } else { 1000 })) {
            Ok(_) => follow = 5,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if follow > 0 {
                    follow -= 1
                }
            }
            _ => break,
        }
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
const BG: u32 = 0x191818;
const WHITE: u32 = 0xfbf9f4;

unsafe fn shape(dc: HDC, x: i32, y: i32, w: i32, h: i32, r: i32, color: u32) {
    let brush = CreateSolidBrush(color);
    let old = SelectObject(dc, brush);
    RoundRect(dc, x, y, x + w + 1, y + h + 1, r, r);
    SelectObject(dc, old);
    DeleteObject(brush);
}
unsafe fn label(
    dc: HDC,
    s: &str,
    x: i32,
    y: i32,
    w: i32,
    size: i32,
    bold: bool,
    c: u32,
    center: bool,
) {
    let font = CreateFontW(
        -size,
        0,
        0,
        0,
        if bold { 700 } else { 400 },
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide(
            if s.starts_with(|c: char| ('\u{E000}'..='\u{F8FF}').contains(&c)) {
                "Segoe MDL2 Assets"
            } else {
                visuals::face()
            },
        )
        .as_ptr(),
    );
    let old = SelectObject(dc, font);
    SetTextColor(dc, c);
    let mut rect = RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + size + 9,
    };
    DrawTextW(
        dc,
        wide(s).as_ptr(),
        -1,
        &mut rect,
        DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX | if center { DT_CENTER } else { 0 },
    );
    SelectObject(dc, old);
    DeleteObject(font);
}
// Right-aligned at `x`.
unsafe fn label_right(dc: HDC, s: &str, x: i32, y: i32, size: i32, c: u32) {
    let font = CreateFontW(
        -size,
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide(visuals::face()).as_ptr(),
    );
    let old = SelectObject(dc, font);
    SetTextColor(dc, c);
    let mut r = RECT {
        left: x - 200,
        top: y,
        right: x,
        bottom: y + size + 9,
    };
    let flags = DT_SINGLELINE | DT_NOPREFIX | DT_RIGHT;
    DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, flags);
    SelectObject(dc, old);
    DeleteObject(font);
}
fn clock(pos: i64, dur: i64) -> String {
    let time = |v: i64| format!("{}:{:02}", v / 60, v % 60);
    if dur > 0 {
        format!("{} / {}", time(pos.clamp(0, dur)), time(dur))
    } else {
        time(pos.max(0))
    }
}
#[test]
fn clock_text() {
    assert_eq!(clock(85, 203), "1:25 / 3:23");
    assert_eq!(clock(999, 203), "3:23 / 3:23");
    assert_eq!(clock(5, 0), "0:05");
}

use std::sync::atomic::AtomicBool;
use windows_sys::Win32::{System::Threading::*, UI::Shell::*};
static SIZE: AtomicI32 = AtomicI32::new(280);
static ART: AtomicBool = AtomicBool::new(true);
static DRAG: AtomicI32 = AtomicI32::new(-1);
static OVER: AtomicBool = AtomicBool::new(false);
static PENDING: AtomicI32 = AtomicI32::new(-1);
static TASKBAR: OnceLock<u32> = OnceLock::new();
const CALLBACK: u32 = WM_APP + 1;
const QUIT: u32 = WM_APP + 62;
unsafe extern "system" fn caption(h: HWND, data: LPARAM) -> BOOL {
    let pair = &mut *(data as *mut (String, String));
    let mut buf = [0u16; 512];
    let n = GetWindowTextW(h, buf.as_mut_ptr(), 512);
    if n <= 0 {
        return 1;
    }
    let text = String::from_utf16_lossy(&buf[..n as usize]);
    let Some(a) = text.strip_suffix(&pair.0) else {
        return 1;
    };
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if !p.is_null() {
        let mut len = 512;
        let ok = QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut len) != 0;
        CloseHandle(p);
        if ok
            && String::from_utf16_lossy(&buf[..len as usize])
                .to_ascii_lowercase()
                .ends_with("\\spotify.exe")
        {
            pair.1 = a.to_string();
            return 0;
        }
    }
    1
}
fn credits(title: &str, artist: &str, album: &str, sub: &str) -> String {
    let mut pair = (format!(" - {title}"), String::new());
    if !title.is_empty() {
        unsafe {
            EnumWindows(Some(caption), &mut pair as *mut _ as isize);
        }
    }
    merge(title, artist, &[&pair.1, album, sub])
}
fn merge(title: &str, artist: &str, extras: &[&str]) -> String {
    let mut out = artist.to_string();
    for a in extras {
        if a.len() > out.len()
            && !artist.is_empty()
            && a.starts_with(artist)
            && a[artist.len()..].starts_with([',', ';', '&', '/', ' '])
        {
            out = a.to_string()
        }
    }
    for prefix in [
        "(feat. ", "(Feat. ", "(ft. ", "(with ", "[feat. ", " feat. ", " ft. ",
    ] {
        if let Some((_, rest)) = title.split_once(prefix) {
            let guest = rest.split([')', ']']).next().unwrap_or("").trim();
            if !guest.is_empty() && !out.to_lowercase().contains(&guest.to_lowercase()) {
                out.push_str(", ");
                out.push_str(guest)
            }
            break;
        }
    }
    out
}
fn controls(rx: mpsc::Receiver<(i32, web::Target)>, refresh: mpsc::SyncSender<i32>) {
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(
            windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
        );
    }
    for (cmd, target) in rx {
        let _result = (|| -> windows::core::Result<bool> {
            if !target.valid() || (cmd >= 10 && !target.web() && !target.still_same()) {
                return Ok(false);
            }
            let s = target.session;
            match cmd {
                1 => s.TrySkipPreviousAsync()?,
                2 => s.TryTogglePlayPauseAsync()?,
                3 => s.TrySkipNextAsync()?,
                6 => s.TryChangeShuffleActiveAsync(
                    !s.GetPlaybackInfo()?.IsShuffleActive()?.Value()?,
                )?,
                7 => {
                    use windows::Media::MediaPlaybackAutoRepeatMode as Mode;
                    let next = match s.GetPlaybackInfo()?.AutoRepeatMode()?.Value()? {
                        Mode::None => Mode::List,
                        Mode::List => Mode::Track,
                        _ => Mode::None,
                    };
                    s.TryChangeAutoRepeatModeAsync(next)?
                }
                _ => s.TryChangePlaybackPositionAsync((cmd - 10) as i64 * 10_000)?,
            }
            .get()
        })();
        let _ = refresh.try_send(1);
    }
}
fn config() -> std::path::PathBuf {
    install::data().join("Kip.ini")
}
fn config_text() -> String {
    format!(
        "{}\n{}\n{}{}",
        profiles::base().0,
        ART.load(Relaxed),
        EXPAND.load(Relaxed),
        prefs::extra()
    )
}
fn save() {
    let _ = install::replace_file(&config(), config_text().as_bytes(), 2);
}
unsafe fn resize(h: HWND) {
    KillTimer(h, 4);
    PANEL.store(if expanded() { 16 } else { 0 }, Relaxed);
    let n = SIZE.load(Relaxed);
    let mut r: RECT = zeroed();
    GetWindowRect(h, &mut r);
    let a = prefs::area(h);
    let (x, y) = display::start(n, r.left, r.top);
    let x = x.min(a.right - n).max(a.left);
    let y = y.min(a.bottom - n).max(a.top);
    SetWindowPos(h, HWND_TOPMOST, x, y, n, n, SWP_NOACTIVATE);
    SetWindowRgn(h, CreateRoundRectRgn(0, 0, n + 1, n + 1, 18, 18), 1);
    side::layout(h, false);
    InvalidateRect(h, nil(), 0);
}
unsafe fn app_icon(size: i32) -> HICON {
    LoadImageW(
        GetModuleHandleW(nil()),
        1usize as _,
        IMAGE_ICON,
        size,
        size,
        0,
    ) as HICON
}
unsafe fn icon() -> HICON {
    static TRAY: OnceLock<usize> = OnceLock::new();
    *TRAY.get_or_init(|| app_icon(GetSystemMetrics(SM_CXSMICON).max(16)) as usize) as HICON
}
unsafe fn tray(h: HWND, action: u32) -> bool {
    let mut d: NOTIFYICONDATAW = zeroed();
    d.cbSize = std::mem::size_of_val(&d) as u32;
    d.hWnd = h;
    d.uID = 1;
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    d.uCallbackMessage = CALLBACK;
    d.hIcon = icon();
    d.szTip[..4].copy_from_slice(&[75, 105, 112, 0]);
    Shell_NotifyIconW(action, &d) != 0
}
unsafe fn restore(h: HWND) {
    spotify::manual();
    ShowWindow(h, SW_SHOW);
    prefs::shown(h);
    prefs::update(h);
    SetForegroundWindow(h);
    lyrics::check(h);
}
unsafe fn menu(h: HWND) {
    let root = CreatePopupMenu();
    AppendMenuW(
        root,
        MF_STRING,
        1,
        wide(lang::pick("Show player", "Oynatıcıyı göster")).as_ptr(),
    );
    AppendMenuW(
        root,
        MF_STRING,
        2,
        wide(lang::pick("Settings", "Ayarlar")).as_ptr(),
    );
    AppendMenuW(
        root,
        MF_STRING,
        4,
        wide(lang::pick("Help & license", "Yardım ve lisans")).as_ptr(),
    );
    AppendMenuW(root, MF_SEPARATOR, 0, nil());
    AppendMenuW(
        root,
        MF_STRING,
        3,
        wide(lang::pick("Exit", "Çıkış")).as_ptr(),
    );
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    SetForegroundWindow(h);
    let choice = TrackPopupMenu(
        root,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        0,
        h,
        nil(),
    );
    DestroyMenu(root);
    PostMessageW(h, WM_NULL, 0, 0);
    match choice {
        1 => restore(h),
        2 => settings::show(),
        4 => settings::wizard::help(h),
        3 => {
            DestroyWindow(h);
        }
        _ => (),
    }
}
unsafe fn paint(h: HWND) {
    let mut ps = zeroed();
    let dst = BeginPaint(h, &mut ps);
    if prefs::ISLAND.load(Relaxed) && !overlay() {
        island::draw(h, dst);
        EndPaint(h, &ps);
        return;
    }
    let size = SIZE.load(Relaxed);
    if overlay() {
        let m = MEDIA.lock().unwrap();
        lyrics::panel(dst, size, m.playhead_ms(), m.bg.as_ref());
        drop(m);
        EndPaint(h, &ps);
        return;
    }
    let dc = CreateCompatibleDC(dst);

    let n = SIZE.load(Relaxed);
    let bmp = CreateCompatibleBitmap(dst, n, n);
    let old = SelectObject(dc, bmp);
    SelectObject(dc, GetStockObject(NULL_PEN));
    SetBkMode(dc, TRANSPARENT as i32);
    shape(dc, 0, 0, n, n, 0, BG);
    let guard = NOW.lock().unwrap();
    let def = ("Connecting".into(), String::new(), false);
    let (title, artist, playing) = guard.as_ref().unwrap_or(&def);
    let media = MEDIA.lock().unwrap();
    let (title, artist) = lang::metadata(title, artist, media.key.is_empty());
    let accent = prefs::accent(&media);
    let art = ART.load(Relaxed) && media.art.len() >= 320 * 320 * 4;
    let t = REVEAL.load(Relaxed) as f32 / 12.;
    let ease = t * t * (3. - 2. * t);
    let hot = HOVER.load(Relaxed);
    let c = cover_height(n);
    shape(dc, 0, 0, n, n, 0, prefs::tone(media.bg.as_ref(), 0.13));
    if art {
        // Fill the wide area with the middle of the cover.
        let rows = 320 * c / n;
        let skip = ((320 - rows) / 2 * 320 * 4) as usize;
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader.biSize = 40;
        info.bmiHeader.biWidth = 320;
        info.bmiHeader.biHeight = -rows;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        SetStretchBltMode(dc, HALFTONE);
        SetBrushOrgEx(dc, 0, 0, nil());
        StretchDIBits(
            dc,
            0,
            0,
            n,
            c,
            0,
            0,
            320,
            rows,
            media.art.as_ptr().add(skip).cast(),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
    } else {
        shape(dc, 0, 0, n, c, 0, settings::mix(BG, accent, 0.12));
        label(dc, "♪", 0, c / 2 - n / 7, n, n / 5, true, accent, true);
    }
    if ease > 0. {
        // The corner buttons fade in over the cover.
        let layer = CreateCompatibleDC(dst);
        let surface = CreateCompatibleBitmap(dst, n, 42);
        let previous = SelectObject(layer, surface);
        SelectObject(layer, GetStockObject(NULL_PEN));
        SetBkMode(layer, TRANSPARENT as i32);
        BitBlt(layer, 0, 0, n, 42, dc, 0, 0, SRCCOPY);
        spotify::logo(layer, 21, 21, 10, hot == spotify::BUTTON);
        let contrast = visuals::contrast(layer, n - 19, 19);
        let size = if hot == 5 { 21 } else { 18 };
        visuals::icon_at(layer, n - 19, 19, size, 5, contrast, false);
        AlphaBlend(
            dc,
            0,
            0,
            n,
            42,
            layer,
            0,
            0,
            n,
            42,
            BLENDFUNCTION {
                BlendOp: 0,
                BlendFlags: 0,
                SourceConstantAlpha: (ease * 255.).round() as u8,
                AlphaFormat: 0,
            },
        );
        SelectObject(layer, previous);
        DeleteObject(surface);
        DeleteDC(layer);
    }
    let drag = DRAG.load(Relaxed);
    let pos = if drag >= 0 { drag as i64 } else { media.pos };
    let seeking = hot == 4 || drag >= 0;
    let bar = if seeking { 5 } else { 3 };
    shape(dc, 0, c - bar / 2, n, bar, 0, 0x676565);
    if media.dur > 0 {
        let w = (n as i64 * pos / media.dur).clamp(0, n as i64) as i32;
        let color = if seeking { accent } else { WHITE };
        shape(dc, 0, c - bar / 2, w, bar, 0, color);
        if seeking {
            shape(dc, (w - 6).clamp(0, n - 13), c - 6, 12, 12, 12, WHITE);
        }
    }
    let pending = PENDING.load(Relaxed);
    let active = if pending >= 0 { pending == 1 } else { *playing };
    for i in [1, 2, 3, 6, 7, 8] {
        let (x, y) = button(n, i);
        let mode = match i {
            6 => lyrics::SHUFFLE.load(Relaxed),
            7 => lyrics::REPEAT.load(Relaxed),
            8 if lyrics::missing() => -1,
            8 => lyrics::OPEN.load(Relaxed) as i32,
            _ => 0,
        };
        let size = match i {
            2 => (n / 9).clamp(28, 38),
            1 | 3 => (n / 12).clamp(20, 28),
            _ => (n / 15).clamp(17, 22),
        } + if hot == i && mode >= 0 { 2 } else { 0 };
        let color = if mode < 0 {
            0x737373
        } else if mode > 0 {
            accent
        } else if i <= 3 || hot == i {
            WHITE
        } else {
            0xb4b4b4
        };
        visuals::icon_at(
            dc,
            x,
            y,
            size,
            if i == 2 { 12 } else { i },
            color,
            if i == 2 { active } else { mode == 1 },
        );
        if mode > 0 {
            shape(dc, x - 2, y + size / 2 + 2, 4, 4, 4, color);
        }
    }
    let title_size = (n / 17).clamp(15, 20);
    let artist_size = (n / 21).clamp(12, 16);
    let m = margin(n);
    let y = c + (n - c) * 11 / 100;
    let artist_y = y + title_size + 5;
    label(dc, title, m, y, n - 2 * m, title_size, true, WHITE, false);
    // Small players have no room for the time next to the buttons.
    let (time_y, reserved) = if n < 340 {
        (artist_y, 82)
    } else {
        (button(n, 1).1 - 9, 0)
    };
    let shown = media.dur > 0;
    let width = n - 2 * m - if shown { reserved } else { 0 };
    label(
        dc,
        artist,
        m,
        artist_y,
        width,
        artist_size,
        false,
        0xc4c4c4,
        false,
    );
    if shown {
        label_right(dc, &clock(pos, media.dur), n - m, time_y, 12, 0xc4c4c4);
    }
    if hot == 8 && lyrics::missing() {
        shape(dc, 6, 8, n - 12, 46, 12, 0x1d1d1d);
        label(
            dc,
            lang::pick("Lyrics haven’t been added", "Bu şarkının sözleri"),
            6,
            12,
            n - 12,
            13,
            false,
            WHITE,
            true,
        );
        label(
            dc,
            lang::pick("for this song yet.", "henüz eklenmedi."),
            6,
            29,
            n - 12,
            13,
            false,
            WHITE,
            true,
        );
    }
    let prev = OLD.load(Relaxed) as HBITMAP;
    if !prev.is_null() {
        let other = CreateCompatibleDC(dst);
        let prior = SelectObject(other, prev);
        let mut obj: BITMAP = zeroed();
        GetObjectW(
            prev,
            std::mem::size_of_val(&obj) as i32,
            (&mut obj as *mut BITMAP).cast(),
        );
        let progress = smooth((FADE.load(Relaxed) as f32 / 18.).min(1.));
        AlphaBlend(
            dc,
            0,
            0,
            n,
            n,
            other,
            0,
            0,
            obj.bmWidth,
            obj.bmHeight,
            BLENDFUNCTION {
                BlendOp: 0,
                BlendFlags: 0,
                SourceConstantAlpha: ((1. - progress) * 255.) as u8,
                AlphaFormat: 0,
            },
        );
        SelectObject(other, prior);
        DeleteDC(other);
    }

    if let Some(txt) = audio::notice() {
        shape(dc, n / 2 - 76, 41, 152, 30, 28, 0x141414);
        label(dc, &txt, n / 2 - 74, 47, 148, 14, true, WHITE, true);
    }
    BitBlt(dst, 0, 0, n, n, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    dispose_frame(&LAST);
    LAST.store(bmp as usize, Relaxed);
    DeleteDC(dc);
    EndPaint(h, &ps);
}
fn cover_height(n: i32) -> i32 {
    n - 92 - (n - 220) * 48 / 180
}
fn margin(n: i32) -> i32 {
    n / 15
}
fn button(n: i32, i: i32) -> (i32, i32) {
    let wide = 33 + (n - 220) * 11 / 180;
    let near = 26 + (n - 220) * 8 / 180;
    let x = match i {
        6 => 0,
        1 => near + 2,
        2 => near + 2 + wide,
        3 => near + 2 + 2 * wide,
        7 => 2 * near + 4 + 2 * wide,
        _ => 3 * near + 4 + 2 * wide,
    };
    (margin(n) + 10 + x, n - (n - cover_height(n)) * 23 / 100)
}
fn hit(l: isize) -> i32 {
    if prefs::ISLAND.load(Relaxed) && !overlay() {
        return island::hit(l);
    }
    if overlay() {
        return if l as i16 as i32 > SIZE.load(Relaxed) - 40 && ((l >> 16) as i16) < 38 {
            10
        } else {
            9
        };
    }
    let n = SIZE.load(Relaxed);
    let x = l as i16 as i32;
    let y = (l >> 16) as i16 as i32;
    if (x - 21).abs() <= 16 && (y - 21).abs() <= 16 {
        return spotify::BUTTON;
    }
    if x >= n - 38 && y <= 38 {
        return 5;
    }
    if (y - cover_height(n)).abs() <= 7 && MEDIA.lock().unwrap().dur > 0 {
        return 4;
    }
    for i in [1, 2, 3, 6, 7, 8] {
        let (a, b) = button(n, i);
        let reach = if i <= 3 { n / 14 } else { n / 17 };
        if (x - a).pow(2) + (y - b).pow(2) <= reach.pow(2) {
            return i;
        }
    }
    0
}
fn seek(l: isize) -> i32 {
    if prefs::ISLAND.load(Relaxed) {
        return island::seek(l);
    }
    let len = SIZE.load(Relaxed);
    let x = (l as i16 as i32).clamp(0, len);
    let dur = MEDIA.lock().unwrap().dur;
    ((x as i64 * dur / len as i64).min((dur - 1).max(0))) as i32
}
unsafe fn send(h: HWND, c: i32) {
    if let Some(tx) = TX.get() {
        let Some(target) = web::current() else { return };
        if tx.try_send((c, target)).is_ok() && c == 2 {
            let last = PENDING.load(Relaxed);
            let current = if last < 0 {
                NOW.lock().unwrap().as_ref().is_some_and(|s| s.2)
            } else {
                last == 1
            };
            PENDING.store((!current) as i32, Relaxed);
            SetTimer(h, 1, 360, None);
            InvalidateRect(h, nil(), 0);
            UpdateWindow(h);
        }
    }
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        m if m == WM_APP + 60 => {
            if prefs::EXIT.load(Relaxed) {
                DestroyWindow(h);
                if !cfg!(test) {
                    install::wait_again();
                }
            }
        }
        QUIT => {
            DestroyWindow(h);
        }
        m if m == WM_APP + 61 => {
            settings::show();
        }
        WM_TIMER if w == 27 => install::monitor(h),
        WM_TIMER if w == 25 => spotify::sync(h),
        WM_TIMER if w == 24 => {
            if prefs::ISLAND.load(Relaxed) && !overlay() && IsWindowVisible(h) != 0 {
                InvalidateRect(h, nil(), 0);
            } else {
                KillTimer(h, 24);
            }
        }
        WM_TIMER if (20..=23).contains(&w) => prefs::timer(h, w),
        WM_MOVING => {
            prefs::moving(h, l);
            return 1;
        }
        WM_EXITSIZEMOVE => {
            display::moved(h);
            prefs::remember(h);
        }
        WM_DISPLAYCHANGE => {
            display::refresh();
            display::reposition(h);
        }
        WM_MOVE if lyrics::width() > 0 => {
            side::layout(h, false);
        }
        WM_DESTROY => {
            audio::stop();
            spotify::dispose();
            if !side::hwnd().is_null() {
                DestroyWindow(side::hwnd());
            }
            dispose_frame(&LAST);
            dispose_frame(&OLD);
            tray(h, NIM_DELETE);
            DestroyIcon(icon());
            PostQuitMessage(0)
        }
        // Restore Spotify's volume before Windows ends the process during sign-out.
        WM_ENDSESSION if w != 0 => audio::stop(),
        WM_CLOSE => {
            spotify::manual();
            if tray(h, NIM_MODIFY) || tray(h, NIM_ADD) {
                KillTimer(h, 2);
                REVEAL.store(0, Relaxed);
                OVER.store(false, Relaxed);
                HOVER.store(0, Relaxed);
                KillTimer(h, 5);
                side::hide();
                prefs::hide(h, true);
            }
        }
        CALLBACK => match l as u32 {
            WM_LBUTTONUP => restore(h),
            WM_RBUTTONUP => menu(h),
            _ => (),
        },
        m if Some(&m) == TASKBAR.get() => {
            if !tray(h, NIM_ADD) {
                restore(h)
            }
        }
        m if m == WM_APP + 12 => {
            restore(h);
        }
        WM_APP => {
            let changed = TRACK_CHANGE.swap(false, Relaxed);
            prefs::change(h, changed);
            if changed {
                island::song(h);
            }
            island::heartbeat(h);
            if changed && !prefs::LOW.load(Relaxed) && !prefs::ISLAND.load(Relaxed) {
                dispose_frame(&OLD);
                if IsWindowVisible(h) != 0 && LAST.load(Relaxed) != 0 {
                    OLD.store(LAST.swap(0, Relaxed), Relaxed);
                    FADE.store(0, Relaxed);
                    SetTimer(h, 3, 15, None);
                }
            }
            lyrics::check(h);
            side::refresh(h);
            if !prefs::LOW.load(Relaxed)
                || changed
                || OVER.load(Relaxed)
                || prefs::mini()
                || !prefs::ISLAND.load(Relaxed)
                || LAST.load(Relaxed) == 0
            {
                InvalidateRect(h, nil(), 0);
            }
        }
        WM_TIMER if w == 5 => {
            if !lyrics::OPEN.load(Relaxed) || IsWindowVisible(h) == 0 {
                KillTimer(h, 5);
            } else {
                side::refresh(h);
            }
        }
        WM_TIMER if w == 4 => {
            let v = PANEL.load(Relaxed);
            let target = if expanded() { 16 } else { 0 };
            let next = v + (target - v).signum();
            PANEL.store(next, Relaxed);
            if next == target {
                KillTimer(h, 4);
            }
            side::layout(h, true);
        }
        WM_TIMER if w == 3 => {
            if FADE.fetch_add(1, Relaxed) >= 17 {
                KillTimer(h, 3);
                dispose_frame(&OLD);
            }
            InvalidateRect(h, nil(), 0);
        }
        WM_TIMER if w == 2 => {
            let v = REVEAL.load(Relaxed);
            let target = if open_controls() { 12 } else { 0 };
            let next = v + (target - v).signum();
            REVEAL.store(next, Relaxed);
            if next == target {
                KillTimer(h, 2);
            }
            InvalidateRect(h, nil(), 0);
        }
        WM_TIMER if w == 1 => {
            KillTimer(h, 1);
            PENDING.store(-1, Relaxed);
            InvalidateRect(h, nil(), 0);
        }
        WM_PAINT => paint(h),
        WM_HOTKEY => match w {
            1..=3 => send(h, w as i32),
            4 => audio::adjust(-4),
            5 => audio::adjust(4),
            _ => (),
        },
        m if m == WM_APP + 73 => {
            SetTimer(h, 26, 1300, None);
            InvalidateRect(h, nil(), 0);
        }
        WM_TIMER if w == 26 => {
            KillTimer(h, 26);
            audio::NOTICE.store(-1, Relaxed);
            InvalidateRect(h, nil(), 0);
        }
        WM_KEYDOWN if l & (1 << 30) == 0 => match w {
            37 => send(h, 1),
            32 | 40 => send(h, 2),
            39 => send(h, 3),
            27 => {
                PostMessageW(h, WM_CLOSE, 0, 0);
            }
            _ => (),
        },
        WM_MOUSEMOVE => {
            KillTimer(h, 21);
            if (prefs::mini() || island::folding()) && profiles::game_side() == 0 {
                island::transition(h, false);
            }
            let first = !OVER.swap(true, Relaxed);
            let k = hit(l);
            if first {
                if !prefs::ISLAND.load(Relaxed) {
                    animate(h);
                }
                let mut t = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut t);
            }
            if (k != 0 && k != 9) || (k == 9 && lyrics::clickable(l)) {
                SetCursor(LoadCursorW(nil(), IDC_HAND));
            }
            if DRAG.load(Relaxed) >= 0 {
                DRAG.store(seek(l), Relaxed);
                InvalidateRect(h, nil(), 0);
            }
            if HOVER.swap(k, Relaxed) != k || first {
                InvalidateRect(h, nil(), 0);
            }
        }
        0x02A3 => {
            if prefs::ISLAND.load(Relaxed) {
                SetTimer(h, 21, 350, None);
            }
            OVER.store(false, Relaxed);
            if !prefs::ISLAND.load(Relaxed) {
                animate(h);
            }
            HOVER.store(0, Relaxed);
            InvalidateRect(h, nil(), 0);
        }
        WM_MOUSEWHEEL if overlay() => {
            lyrics::scroll(((w >> 16) as i16 as i32).signum());
            InvalidateRect(h, nil(), 0);
        }
        WM_MOUSEWHEEL if audio::WHEEL.load(Relaxed) => {
            let delta = (w >> 16) as i16 as i32;
            static REM: AtomicI32 = AtomicI32::new(0);
            let sum = REM.load(Relaxed) + delta;
            REM.store(sum % 120, Relaxed);
            audio::adjust(sum / 120 * 4);
        }
        WM_LBUTTONDOWN => match hit(l) {
            12 => lyrics::jump(h, None),
            8 if prefs::ISLAND.load(Relaxed) => island::view(h, !island::lyrics_visible() as i32),
            spotify::BUTTON => spotify::open(),
            8 => lyrics::toggle(h),
            9 | 10 => lyrics::panel_click(h, l),
            5 => {
                PostMessageW(h, WM_CLOSE, 0, 0);
            }
            4 => {
                SetCapture(h);
                DRAG.store(seek(l), Relaxed);
                InvalidateRect(h, nil(), 0);
            }
            0 if prefs::ISLAND.load(Relaxed) => (),
            0 => {
                SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
            }
            i => send(h, i),
        },
        WM_LBUTTONUP if DRAG.load(Relaxed) >= 0 => {
            let pos = seek(l);
            DRAG.store(-1, Relaxed);
            ReleaseCapture();
            animate(h);
            {
                let mut m = MEDIA.lock().unwrap();
                m.pos = pos as i64;
                m.time_ms = m.pos * 1000;
                m.stamp = None;
            }
            send(h, 10 + pos.saturating_mul(1000).min(i32::MAX - 10));
            InvalidateRect(h, nil(), 0);
        }
        WM_CAPTURECHANGED => {
            DRAG.store(-1, Relaxed);
            animate(h);
            InvalidateRect(h, nil(), 0);
        }
        _ => return DefWindowProcW(h, msg, w, l),
    }
    0
}
fn main() {
    unsafe {
        if install::uninstall() || updates::before_start() || !install::ready() {
            return;
        }
        let class = wide("KipSpotifyControlWindow");
        let other = FindWindowW(class.as_ptr(), nil());
        if !other.is_null() {
            ShowWindow(other, SW_RESTORE);
            PostMessageW(other, WM_APP + 12, 0, 0);
            SetForegroundWindow(other);
            return;
        }
        let n = SIZE.load(Relaxed);
        let _ = TASKBAR.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
        let instance = GetModuleHandleW(nil());
        let wc = WNDCLASSW {
            hIcon: app_icon(32),
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(nil(), IDC_ARROW),
            ..zeroed()
        };
        RegisterClassW(&wc);
        display::refresh();
        let (x, y) = prefs::coords(n);
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class.as_ptr(),
            wide("Kip").as_ptr(),
            WS_POPUP,
            x,
            y,
            n,
            n,
            nil(),
            nil(),
            instance,
            nil(),
        );
        if h.is_null() {
            return;
        }
        prefs::MAIN.store(h as isize, Relaxed);
        prefs::update(h);
        if !prefs::ISLAND.load(Relaxed) {
            display::init(h);
        }
        install::monitor(h);
        SetTimer(h, 27, 850, None);
        SetTimer(h, 22, 900, None);
        tray(h, NIM_ADD);
        shortcuts::start(h);
        audio::start(h);
        profiles::load();
        save();
        install::register();
        let (tx, rx) = mpsc::sync_channel(3);
        TX.set(tx).unwrap();
        let handle = h as usize;
        let (refresh, updates) = mpsc::sync_channel(1);
        let _ = CREDITS_REFRESH.set(refresh.clone());
        std::thread::spawn(move || controls(rx, refresh));
        std::thread::spawn(move || worker(handle, updates));
        updates::schedule();
        ShowWindow(h, SW_SHOWNOACTIVATE);
        prefs::shown(h);
        spotify::sync(h);
        SetTimer(h, 25, 200, None);
        UpdateWindow(h);
        let mut msg = zeroed();
        while GetMessageW(&mut msg, nil(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guest() {
        assert_eq!(merge("Track (feat. B)", "A", &[]), "A, B");
    }
    #[test]
    fn multiple() {
        assert_eq!(merge("Track", "A", &["A, B", "A"]), "A, B");
    }
    #[test]
    fn duplicate() {
        assert_eq!(merge("Track (feat. B)", "A, B", &[]), "A, B");
    }
    #[test]
    fn position() {
        MEDIA.lock().unwrap().dur = 120;
        for n in [220, 280, 340, 400] {
            SIZE.store(n, Relaxed);
            assert_eq!(seek(0), 0);
            assert_eq!(seek((n / 2) as isize), 60);
            assert_eq!(seek(n as isize), 119);
            assert_eq!(hit((cover_height(n) << 16 | n / 2) as isize), 4);
            for i in [1, 2, 3, 6, 7, 8] {
                let (x, y) = button(n, i);
                assert_eq!(hit((y << 16 | x) as isize), i);
                assert!(x + 10 < n && y + 14 < n);
            }
        }
    }
}
#[cfg(test)]
#[test]
#[ignore]
fn player_render() {
    unsafe {
        let class = wide("KipPaintTest");
        unsafe extern "system" fn quiet(h: HWND, m: u32, w: usize, l: isize) -> isize {
            DefWindowProcW(h, m, w, l)
        }
        let wc = WNDCLASSW {
            lpfnWndProc: Some(quiet),
            hInstance: GetModuleHandleW(nil()),
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        RegisterClassW(&wc);
        let sample = island::sample_art();
        for (name, n, over, art, title) in [
            ("220", 220, false, true, "Son Vapur"),
            (
                "280",
                280,
                true,
                true,
                "Çok Uzun Bir Şarkı Adı Böyle Görünür",
            ),
            ("400", 400, true, true, "Son Vapur"),
            ("plain", 280, false, false, "Son Vapur"),
        ] {
            SIZE.store(n, Relaxed);
            let art = if art { sample.clone() } else { vec![] };
            *MEDIA.lock().unwrap() = Media {
                key: "k / a".into(),
                bg: glow::Backdrop::sample(&art),
                art,
                pos: 85,
                dur: 203,
                ..Default::default()
            };
            *NOW.lock().unwrap() = Some((title.into(), "Deniz Ay".into(), true));
            REVEAL.store(if over { 12 } else { 0 }, Relaxed);
            HOVER.store(if over { 4 } else { 0 }, Relaxed);
            lyrics::SHUFFLE.store(0, Relaxed);
            lyrics::REPEAT.store(1, Relaxed);
            let h = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class.as_ptr(),
                nil(),
                WS_POPUP,
                20,
                20,
                n,
                n,
                nil(),
                nil(),
                GetModuleHandleW(nil()),
                nil(),
            );
            ShowWindow(h, SW_SHOWNOACTIVATE);
            InvalidateRect(h, nil(), 0);
            paint(h);
            let bmp = LAST.load(Relaxed) as HBITMAP;
            assert!(!bmp.is_null());
            let screen = GetDC(nil());
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = 40;
            info.bmiHeader.biWidth = n;
            info.bmiHeader.biHeight = -n;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut buf = vec![0u8; (n * n * 4) as usize];
            let rows = GetDIBits(
                screen,
                bmp,
                0,
                n as u32,
                buf.as_mut_ptr().cast(),
                &mut info,
                DIB_RGB_COLORS,
            );
            assert_eq!(rows, n);
            assert!(buf.iter().filter(|v| **v > 170).count() > 300);
            if let Ok(dir) = std::env::var("KIP_PREVIEW") {
                std::fs::write(format!("{dir}/player-{name}.bgra"), buf).unwrap();
            }
            ReleaseDC(nil(), screen);
            DestroyWindow(h);
            dispose_frame(&LAST);
        }
        *MEDIA.lock().unwrap() = Media::default();
        *NOW.lock().unwrap() = None;
        REVEAL.store(0, Relaxed);
        HOVER.store(0, Relaxed);
    }
}
#[cfg(test)]
#[test]
#[ignore]
fn transitions() {
    unsafe {
        SIZE.store(220, Relaxed);
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            wide("STATIC").as_ptr(),
            nil(),
            WS_POPUP,
            100,
            60,
            220,
            220,
            nil(),
            nil(),
            GetModuleHandleW(nil()),
            nil(),
        );
        assert!(!h.is_null());
        let screen = GetDC(h);
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, 220, 220);
        let old = SelectObject(dc, bitmap);
        PatBlt(dc, 0, 0, 220, 220, WHITENESS);
        assert_eq!(visuals::contrast(dc, 20, 20), 0x0b0b0b);
        PatBlt(dc, 0, 0, 220, 220, BLACKNESS);
        assert_eq!(visuals::contrast(dc, 20, 20), 0xffffff);
        SelectObject(dc, old);
        DeleteDC(dc);
        ReleaseDC(h, screen);
        SetWindowPos(
            h,
            HWND_BOTTOM,
            -10000,
            -10000,
            220,
            220,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        LAST.store(bitmap as usize, Relaxed);
        TRACK_CHANGE.store(true, Relaxed);
        proc(h, WM_APP, 0, 0);
        assert_ne!(OLD.load(Relaxed), 0);
        for frame in 1..=18 {
            proc(h, WM_TIMER, 3, 0);
            assert_eq!(FADE.load(Relaxed), frame);
        }
        assert_eq!(OLD.load(Relaxed), 0);
        ShowWindow(h, SW_HIDE);
        for anchor in [100, 480] {
            SetWindowPos(h, HWND_BOTTOM, anchor, 60, 220, 220, SWP_NOACTIVATE);
            PANEL.store(0, Relaxed);
            for opening in [true, false] {
                lyrics::OPEN.store(opening, Relaxed);
                let mut last = lyrics::width();
                for _ in 0..16 {
                    proc(h, WM_TIMER, 4, 0);
                    let current = lyrics::width();
                    assert!(if opening {
                        current > last
                    } else {
                        current < last
                    });
                    let mut r = zeroed();
                    GetWindowRect(h, &mut r);
                    assert_eq!(r.right - r.left, 220);
                    if current > 0 {
                        let mut p: RECT = zeroed();
                        GetWindowRect(side::hwnd(), &mut p);
                        assert_eq!(p.right - p.left, current);
                        assert_eq!(
                            if anchor == 100 { p.left } else { p.right },
                            if anchor == 100 { r.right } else { r.left }
                        );
                    }
                    assert_eq!(r.left, anchor);
                    assert_eq!(r.top, 60);
                    assert_eq!(RIGHT.load(Relaxed), anchor == 100);
                    let (x, y) = button(220, 8);
                    assert_eq!(hit(((y << 16) + x) as isize), 8);
                    last = current;
                }
                assert_eq!(last, if opening { 260 } else { 0 });
            }
        }
        DestroyWindow(h);
    }
}
