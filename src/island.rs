use super::*;
use prefs::{ISLAND, LOW, MINI};
pub static POP: AtomicBool = AtomicBool::new(true);
// What the resting island shows: 0 track title, 1 lyrics, 2 cover only.
pub static VIEW: AtomicI32 = AtomicI32::new(0);
pub fn lyrics_visible() -> bool {
    ISLAND.load(Relaxed) && VIEW.load(Relaxed) == 1
}
pub unsafe fn view(h: HWND, v: i32) {
    VIEW.store(v, Relaxed);
    save();
    if lyrics_visible() {
        lyrics::retry();
    }
    lyrics::check(h);
    heartbeat(h);
    InvalidateRect(h, nil(), 0);
}
pub unsafe fn song(h: HWND) {
    if profiles::game_side() == 0
        && POP.load(Relaxed)
        && ISLAND.load(Relaxed)
        && !OVER.load(Relaxed)
        && !LOW.load(Relaxed)
        && IsWindowVisible(h) != 0
    {
        transition(h, false);
        SetTimer(h, 21, 2100, None);
    }
}
const STEPS: i32 = 1000;
static MOTION: Mutex<Option<Motion>> = Mutex::new(None);
struct Motion {
    start: std::time::Instant,
    from: f32,
    to: f32,
}
impl Motion {
    fn sample(&self, ms: f32) -> i32 {
        let duration = if self.to > self.from { 235. } else { 195. };
        let t = (ms / duration).clamp(0., 1.);
        let v = self.from + (self.to - self.from) * (1. - (1. - t).powi(3));
        (v * STEPS as f32).round() as i32
    }
}
#[test]
fn variable_frame_times() {
    let start = std::time::Instant::now();
    for fps in [30, 60, 90, 120, 144, 165, 240] {
        let m = Motion {
            start,
            from: 0.,
            to: 1.,
        };
        let mut prev = 0;
        for i in 0..fps {
            let v = m.sample(1000. * i as f32 / fps as f32);
            assert!(v >= prev && v <= STEPS);
            prev = v;
        }
        assert_eq!(prev, STEPS);
    }
    let a = Motion {
        start,
        from: 0.,
        to: 1.,
    };
    let value = a.sample(82.);
    let b = Motion {
        start,
        from: value as f32 / STEPS as f32,
        to: 0.,
    };
    assert_eq!(value, b.sample(0.));
    assert_eq!(b.sample(220.), 0);
}
static STEP: AtomicI32 = AtomicI32::new(0);
static TARGET: AtomicI32 = AtomicI32::new(0);
pub fn folding() -> bool {
    ISLAND.load(Relaxed) && TARGET.load(Relaxed) == 0 && STEP.load(Relaxed) > 0
}
// The player size setting also scales the island, in percent. Beside the game score
// it keeps its normal size.
fn zoom() -> i32 {
    if profiles::game_side() != 0 {
        100
    } else {
        100 + (SIZE.load(Relaxed).clamp(220, 400) - 220) / 4
    }
}
fn z(v: i32) -> i32 {
    (v * zoom() + 50) / 100
}
fn wave() -> bool {
    audio::LIVE.load(Relaxed)
}
fn width() -> i32 {
    z(204) * 2
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Rest {
    Title,
    Lyric,
    Cover,
    Volume,
    Game,
}
const GAME: i32 = 76;
// Keep the title when there is no line to show, such as during an intro.
fn rest(line: bool) -> Rest {
    if profiles::game_side() != 0 {
        Rest::Game
    } else if audio::NOTICE.load(Relaxed) != -1 {
        Rest::Volume
    } else {
        match VIEW.load(Relaxed) {
            1 if line => Rest::Lyric,
            2 => Rest::Cover,
            _ => Rest::Title,
        }
    }
}
fn rest_size(k: Rest) -> (i32, i32) {
    let h = z(23) * 2;
    let w = match k {
        Rest::Title => 113,
        Rest::Lyric => 202,
        Rest::Cover if !wave() => return (h, h),
        Rest::Cover => 48,
        Rest::Volume => 125,
        Rest::Game if !wave() && audio::level().is_none() => return (30, 30),
        Rest::Game => return (GAME, 30),
    };
    (z(w) * 2, h)
}
// Slide between resting sizes. Independent of opening, so both can overlap.
struct Morph {
    start: std::time::Instant,
    from: (f32, f32),
    to: (i32, i32),
}
static MORPH: Mutex<Option<Morph>> = Mutex::new(None);
impl Morph {
    fn at(&self, ms: f32) -> (f32, f32, f32) {
        let t = 1. - (1. - (ms / 220.).clamp(0., 1.)).powi(3);
        let mix = |a: f32, b: i32| a + (b as f32 - a) * t;
        (mix(self.from.0, self.to.0), mix(self.from.1, self.to.1), t)
    }
    fn now(&self) -> (f32, f32, f32) {
        self.at(self.start.elapsed().as_secs_f32() * 1000.)
    }
}
fn morphing() -> bool {
    MORPH
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|m| m.now().2 < 1.)
}
fn settle(want: (i32, i32), animate: bool) -> (i32, i32, f32) {
    let mut slot = MORPH.lock().unwrap();
    if !animate {
        *slot = None;
    }
    let now = slot.as_ref().map(|m| (m.to, m.now()));
    match now {
        Some((to, _)) if to == want => (),
        previous => {
            let from = previous.map_or((want.0 as f32, want.1 as f32), |(_, v)| (v.0, v.1));
            *slot = Some(Morph {
                start: std::time::Instant::now(),
                from,
                to: want,
            });
            if previous.is_none() {
                return (want.0, want.1, 1.);
            }
        }
    }
    let (w, h, t) = slot.as_ref().unwrap().now();
    let even = |v: f32| (v / 2.).round() as i32 * 2;
    (even(w), even(h), t)
}
pub fn progress() -> f32 {
    let x = STEP.load(Relaxed) as f32 / STEPS as f32;
    x
}
#[cfg(test)]
fn ease(x: f32) -> f32 {
    1. - (1. - x).powi(3)
}
const OPEN_H: i32 = 150;
fn lerp(a: i32, b: i32, t: f32) -> i32 {
    a + ((b - a) as f32 * t).round() as i32
}
fn dims(t: f32, (w, h): (i32, i32)) -> (i32, i32, i32) {
    (
        lerp(w, width(), t),
        lerp(h, z(OPEN_H), t),
        lerp(h, z(64), t),
    )
}
fn canvas() -> i32 {
    width() + 16
}
unsafe fn place(h: HWND) {
    let a = prefs::area(h);
    let w = canvas();
    let (left, top) = profiles::island_position(a, w, profiles::game_side(), GAME);
    SetWindowPos(
        h,
        HWND_TOPMOST,
        left,
        top,
        w,
        228,
        SWP_NOACTIVATE | SWP_NOREDRAW,
    );
}
unsafe fn clip(h: HWND) {
    InvalidateRect(h, nil(), 0);
    UpdateWindow(h);
}
pub unsafe fn setup(h: HWND, small: bool) {
    let small = small || (profiles::game_side() != 0 && !overlay());
    KillTimer(h, 23);
    *MOTION.lock().unwrap() = None;
    KillTimer(h, 21);
    STEP.store(if small { 0 } else { STEPS }, Relaxed);
    TARGET.store(STEP.load(Relaxed), Relaxed);
    MINI.store(small, Relaxed);
    if overlay() {
        let a = prefs::area(h);
        let n = SIZE.load(Relaxed);
        SetWindowPos(
            h,
            HWND_TOPMOST,
            (a.left + a.right - n) / 2,
            a.top + 8,
            n,
            n,
            SWP_NOACTIVATE,
        );
        resize(h);
        return;
    }
    SetWindowRgn(h, nil(), 0);
    place(h);
    clip(h);
    heartbeat(h);
}
pub unsafe fn heartbeat(h: HWND) {
    let playing = NOW
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|v| v.2 || v.1.chars().count() > 14 || v.0.chars().count() > 14);
    if ISLAND.load(Relaxed)
        && MOTION.lock().unwrap().is_none()
        && (profiles::game_side() == 0
            || OVER.load(Relaxed)
            || lyrics_visible()
            || audio::LIVE.load(Relaxed))
        && !LOW.load(Relaxed)
        && playing
        && !overlay()
        && IsWindowVisible(h) != 0
    {
        SetTimer(h, 24, 32, None);
    } else {
        KillTimer(h, 24);
    }
}
pub unsafe fn transition(h: HWND, small: bool) {
    if LOW.load(Relaxed) {
        setup(h, small);
        return;
    }
    let goal = if small { 0 } else { STEPS };
    if TARGET.swap(goal, Relaxed) == goal {
        return;
    }
    *MOTION.lock().unwrap() = Some(Motion {
        start: std::time::Instant::now(),
        from: progress(),
        to: if small { 0. } else { 1. },
    });
    MINI.store(false, Relaxed);
    KillTimer(h, 24);
    SetTimer(h, 23, 10, None);
}
pub unsafe fn tick(h: HWND) {
    if !ISLAND.load(Relaxed) || overlay() {
        KillTimer(h, 23);
        *MOTION.lock().unwrap() = None;
        return;
    }
    let goal = TARGET.load(Relaxed);
    let next = MOTION
        .lock()
        .unwrap()
        .as_ref()
        .map_or(goal, |m| m.sample(m.start.elapsed().as_secs_f32() * 1000.));
    let prev = STEP.swap(next, Relaxed);
    let sliding = morphing();
    if next == goal {
        if !sliding {
            KillTimer(h, 23);
        }
        let opened = MOTION.lock().unwrap().take().is_some();
        MINI.store(next == 0, Relaxed);
        if opened || !sliding {
            heartbeat(h);
        }
        if !sliding {
            InvalidateRect(h, nil(), 0);
        }
    }
    if prev != next || sliding {
        InvalidateRect(h, nil(), 0);
    }
}
// Open layout, before scaling with `z`.
const TEXT_X: i32 = 160;
const TOP_Y: i32 = 29;
const SEEK_Y: i32 = 78;
const ROW_Y: i32 = 115;
fn right() -> i32 {
    canvas() - 8 - z(18)
}
fn xpos(i: i32) -> i32 {
    match i {
        6 => z(TEXT_X + 9),
        1 => z(TEXT_X + 42),
        2 => z(TEXT_X + 77),
        3 => z(TEXT_X + 112),
        7 => z(TEXT_X + 145),
        5 => right() - z(7),
        8 => right() - z(35),
        _ => right() - z(65),
    }
}
fn at(l: isize) -> (i32, i32) {
    (l as i16 as i32, (l >> 16) as i16 as i32)
}
pub fn hit(l: isize) -> i32 {
    if STEP.load(Relaxed) < STEPS * 3 / 8 {
        return 0;
    }
    let (x, y) = at(l);
    if (y - z(TOP_Y)).abs() <= z(14) && OVER.load(Relaxed) {
        for i in [5, 8, spotify::BUTTON] {
            if (x - xpos(i)).abs() <= z(14) {
                return i;
            }
        }
    }
    if (z(40)..z(64)).contains(&y)
        && (z(TEXT_X)..xpos(spotify::BUTTON) - z(14)).contains(&x)
        && lyrics_visible()
        && lyrics::island_clickable()
    {
        return 12;
    }
    if (y - z(SEEK_Y)).abs() <= z(9)
        && (z(TEXT_X) - 6..=right() + 6).contains(&x)
        && MEDIA.lock().unwrap().dur > 0
    {
        return 4;
    }
    if (y - z(ROW_Y)).abs() <= z(20) {
        for (i, reach) in [(1, 18), (2, 18), (3, 18), (6, 14), (7, 14)] {
            if (x - xpos(i)).abs() < z(reach) {
                return i;
            }
        }
    }
    0
}
pub fn seek(l: isize) -> i32 {
    let len = right() - z(TEXT_X);
    let x = (at(l).0 - z(TEXT_X)).clamp(0, len);
    let d = MEDIA.lock().unwrap().dur;
    (x as i64 * d / len as i64).min((d - 1).max(0)) as i32
}
fn dim(color: u32, k: f32) -> u32 {
    let f = |x: u32| ((x & 255) as f32 * k).round() as u32;
    f(color) | (f(color >> 8) << 8) | (f(color >> 16) << 16)
}
// Long text scrolls. `rest` and `open` are the space it has in the two states.
unsafe fn line(
    dc: HDC,
    text: &str,
    (x, y, w): (i32, i32, i32),
    (rest, open): (i32, i32),
    size: i32,
    bold: bool,
    color: u32,
) {
    if w <= 0 {
        return;
    }
    if LOW.load(Relaxed) && progress() == 0. {
        label(dc, text, x, y, w, size, bold, color, false);
        return;
    }
    let text = wide(text);
    {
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
            wide(visuals::face()).as_ptr(),
        );
        let old = SelectObject(dc, font);
        let mut metrics: windows_sys::Win32::Foundation::SIZE = zeroed();
        GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32 - 1, &mut metrics);
        let saved = SaveDC(dc);
        IntersectClipRect(dc, x, y, x + w, y + size * 3 / 2);
        SetTextColor(dc, color);
        // Interpolate two stable marquee positions, since the changing clip width
        // would otherwise change the scroll period on every animation frame.
        static START: OnceLock<std::time::Instant> = OnceLock::new();
        let t = START
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_secs_f32();
        let offset = |available: i32| {
            let overflow = (metrics.cx - available).max(0) as f32;
            let duration = overflow / 27. + 1.6;
            let q = t % (2. * duration);
            let u = q.min(2. * duration - q);
            ((u - 0.8) * 27.).clamp(0., overflow)
        };
        let small = offset(rest);
        let large = offset(open);
        let shift = (small + (large - small) * progress()).round() as i32;
        TextOutW(dc, x - shift, y, text.as_ptr(), text.len() as i32 - 1);
        RestoreDC(dc, saved);
        SelectObject(dc, old);
        DeleteObject(font);
    }
}
// GDI writes RGB. The island needs premultiplied alpha, the cover blends onto black.
fn round_edges(
    pixels: &mut [[u8; 4]],
    stride: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    r: f32,
    outer: bool,
) {
    for row in 0..h {
        let start = ((y + row) * stride + x) as usize;
        let dy = r - (row.min(h - 1 - row) as f32 + 0.5);
        for (i, p) in pixels[start..start + w as usize].iter_mut().enumerate() {
            let dx = r - ((i as i32).min(w - 1 - i as i32) as f32 + 0.5);
            if dx <= -1.5 && dy <= -1.5 {
                if outer {
                    p[3] = 255;
                }
                continue;
            }
            let depth = if dx > 0. && dy > 0. {
                r - (dx * dx + dy * dy).sqrt()
            } else {
                r - dx.max(dy)
            };
            let a = (depth + 0.5).clamp(0., 1.);
            if outer {
                p[3] = (255. * a).round() as u8;
                if depth < 1.5 {
                    let edge = (40. * (a - (depth - 0.5).max(0.))).round() as u8;
                    p[..3].fill(edge);
                }
            } else if a < 1. {
                for c in &mut p[..3] {
                    *c = (*c as f32 * a).round() as u8;
                }
            }
        }
    }
}
const COVER: i32 = 122;
const COVER_MIN: i32 = 20;
unsafe fn meter(dc: HDC, x: i32, y: i32, w: i32, percent: i32, a: f32) {
    let r = z(3);
    shape(dc, x, y - r, w, 2 * r, 2 * r, dim(0x3b3b3b, a));
    let fill = w * percent.clamp(0, 100) / 100;
    if fill > 0 {
        shape(dc, x, y - r, fill, 2 * r, 2 * r, dim(WHITE, a));
    }
}
struct Surface {
    w: i32,
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut std::ffi::c_void,
    album: Vec<Option<Vec<u8>>>,
    generation: usize,
    icons: std::collections::HashMap<(i32, i32, bool), Vec<u8>>,
}
pub static ART_VERSION: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
impl Surface {
    // Reuse the antialiased glyph mask on the island's black background.
    unsafe fn icon(&mut self, x: i32, y: i32, size: i32, id: i32, color: u32, active: bool) {
        let n = size + size % 2;
        let xx = x - n / 2;
        let yy = y - n / 2;
        let bits = self.bits.cast::<u8>();
        let mask = self.icons.entry((n, id, active)).or_insert_with(|| {
            // The sound wave can still be fading out here. Keep it out of the mask.
            PatBlt(self.dc, xx, yy, n, n, BLACKNESS);
            visuals::icon_at(self.dc, x, y, n, id, WHITE, active);
            GdiFlush();
            let mut alpha = Vec::with_capacity((n * n) as usize);
            for row in yy..yy + n {
                for col in xx..xx + n {
                    alpha.push(*bits.add(((row * self.w + col) * 4) as usize));
                }
            }
            alpha
        });
        GdiFlush();
        let rgb = [(color >> 16) & 255, (color >> 8) & 255, color & 255];
        for (row, src) in mask.chunks_exact(n as usize).enumerate() {
            let start = bits.add((((yy + row as i32) * self.w + xx) * 4) as usize);
            for (col, &alpha) in src.iter().enumerate() {
                for k in 0..3 {
                    *start.add(col * 4 + k) = ((rgb[k] * alpha as u32 + 127) / 255) as u8;
                }
            }
        }
    }
    unsafe fn create(dst: HDC, w: i32) -> Option<Self> {
        let dc = CreateCompatibleDC(dst);
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader.biSize = 40;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -228;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = nil();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, nil(), 0);
        if bmp.is_null() {
            DeleteDC(dc);
            return None;
        }
        let old = SelectObject(dc, bmp);

        Some(Self {
            w,
            dc,
            bmp,
            old,
            bits,
            album: vec![None; (z(COVER) - COVER_MIN + 1) as usize],
            generation: 0,
            icons: Default::default(),
        })
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
thread_local! {static FRAME:std::cell::RefCell<Option<Surface>>=const{std::cell::RefCell::new(None)};}
pub unsafe fn draw(h: HWND, dst: HDC) {
    let w = canvas();
    let t = progress();
    FRAME.with(|slot| {
        let Ok(mut frame) = slot.try_borrow_mut() else {
            return;
        };
        if frame.as_ref().is_none_or(|f| f.w != w) {
            *frame = Surface::create(dst, w);
        }
        let Some(f) = frame.as_mut() else { return };
        let dc = f.dc;
        let bits = f.bits;
        SelectObject(dc, GetStockObject(NULL_PEN));
        SetBkMode(dc, TRANSPARENT as i32);
        PatBlt(dc, 0, 0, w, 228, BLACKNESS);
        let guard = NOW.lock().unwrap();
        let m = MEDIA.lock().unwrap();
        let accent = prefs::accent(&m);
        let default = ("Connecting".into(), String::new(), false);
        let (title, artist, playing) = guard.as_ref().unwrap_or(&default);
        let (title, artist) = lang::metadata(title, artist, m.key.is_empty());
        let pending = PENDING.load(Relaxed);
        let active = if pending >= 0 { pending == 1 } else { *playing };
        let hot = HOVER.load(Relaxed);
        let sung = if lyrics_visible() {
            lyrics::island_now(&m.key, m.playhead_ms())
        } else {
            None
        };
        let kind = rest(sung.is_some());
        let animate = !h.is_null() && !LOW.load(Relaxed);
        let (bw, bh, fade) = settle(rest_size(kind), animate);
        if animate && fade < 1. {
            SetTimer(h, 23, 10, None);
        }
        let (cw, ch, d) = dims(t, (bw, bh));
        let x = (w - cw) / 2;
        let left = (w - bw) / 2;
        let small = COVER_MIN + (bh - 30) * 6 / 8;
        let size = lerp(small, z(COVER), t);
        let ax = lerp(left + (bh - small) / 2, 8 + z(14), t);
        let ay = lerp((bh - small) / 2, z(14), t);
        if m.art.len() >= 320 * 320 * 4 && ART.load(Relaxed) {
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = 40;
            info.bmiHeader.biWidth = 320;
            info.bmiHeader.biHeight = -320;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let version = ART_VERSION.load(Relaxed);
            if f.generation != version {
                f.album.fill(None);
                f.generation = version;
            }
            let slot = &mut f.album[(size - COVER_MIN) as usize];
            if let Some(buf) = slot {
                info.bmiHeader.biWidth = size;
                info.bmiHeader.biHeight = -size;
                SetDIBitsToDevice(
                    dc,
                    ax,
                    ay,
                    size as u32,
                    size as u32,
                    0,
                    0,
                    0,
                    size as u32,
                    buf.as_ptr().cast(),
                    &info,
                    DIB_RGB_COLORS,
                );
            } else {
                SetStretchBltMode(dc, HALFTONE);
                SetBrushOrgEx(dc, 0, 0, nil());
                StretchDIBits(
                    dc,
                    ax,
                    ay,
                    size,
                    size,
                    0,
                    0,
                    320,
                    320,
                    m.art.as_ptr().cast(),
                    &info,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );

                GdiFlush();
                let mut buf = Vec::with_capacity((size * size * 4) as usize);
                for y in ay..ay + size {
                    buf.extend_from_slice(std::slice::from_raw_parts(
                        bits.cast::<u8>().add(((y * w + ax) * 4) as usize),
                        (size * 4) as usize,
                    ));
                }
                *slot = Some(buf);
            }
        } else {
            shape(dc, ax, ay, size, size, 14, dim(accent, 0.22));
            label(
                dc,
                "♪",
                ax,
                ay + size / 9,
                size,
                size * 2 / 3,
                true,
                accent,
                true,
            );
        }
        let a = smooth(((t - 0.58) / 0.42).clamp(0., 1.));
        // Resting content disappears early while the island opens.
        let b = (1. - t * 2.5).clamp(0., 1.) * fade;
        let over = OVER.load(Relaxed);
        let level = audio::level();
        let volume = kind == Rest::Volume;
        let bx = lerp(left + bw - z(42), right() - z(28), t);
        let by = lerp(bh / 2, z(TOP_Y), t);
        let shown = (if over { 1. - a } else { 1. })
            * if volume || (kind == Rest::Game && level.is_some()) {
                t
            } else {
                1.
            };
        if shown > 0. && wave() {
            for i in 0..6 {
                let level = if active && !web::active() {
                    audio::BARS[i as usize].load(Relaxed) as f32 / 100.
                } else {
                    0.
                };
                let bar = z(4) + z((level * (15. + 6. * t)).round() as i32);
                shape(
                    dc,
                    bx + z(i * 5),
                    by - bar / 2,
                    z(3),
                    bar,
                    z(3),
                    dim(accent, (0.8 + level * 0.2) * shown),
                );
            }
        }
        // Text starts after the cover and ends before the wave.
        let inset = (bh - small) / 2 + small + z(10);
        let rest_w = bw - inset - z(if wave() { 50 } else { 18 });
        let open_w = right()
            - z(TEXT_X)
            - z(if over {
                88
            } else if wave() {
                38
            } else {
                0
            });
        let font = z(15);
        let ty = lerp((bh - font * 7 / 5) / 2, z(16), t);
        let tx = lerp(left + inset, z(TEXT_X), t);
        let tw = lerp(rest_w, open_w, t);
        if kind == Rest::Title || t > 0. {
            let k = if kind == Rest::Title { fade.max(t) } else { t };
            line(
                dc,
                title,
                (tx, ty, tw),
                (rest_w, open_w),
                lerp(font, z(18), t),
                true,
                dim(WHITE, k),
            );
        }
        if b > 0. {
            match (kind, &sung) {
                (Rest::Lyric, Some((text, k))) => lyrics::island_line(
                    dc,
                    (text, *k),
                    (left + inset, ty, rest_w),
                    font,
                    dim(WHITE, b),
                    true,
                ),
                (Rest::Volume, _) => {
                    if let Some(v) = level {
                        meter(dc, left + inset, bh / 2, bw - inset - z(62), v, b);
                        label_right(
                            dc,
                            &format!("{v}%"),
                            left + bw - z(16),
                            (bh - z(14) * 7 / 5) / 2,
                            z(14),
                            dim(WHITE, b),
                        );
                    } else if let Some(text) = audio::notice() {
                        label(
                            dc,
                            &text,
                            left + inset - z(4),
                            ty,
                            bw - inset - z(10),
                            font,
                            true,
                            dim(WHITE, b),
                            true,
                        );
                    }
                }
                (Rest::Game, _) => {
                    if let Some(v) = level {
                        label_right(
                            dc,
                            &format!("{v}%"),
                            left + bw - 12,
                            (bh - 17) / 2,
                            12,
                            dim(WHITE, b),
                        );
                    }
                }
                _ => (),
            }
        }
        if a > 0. {
            let dy = ((1. - a) * 8.) as i32;
            let soft = dim(0xb3b4a9, a);
            if let Some(v) = level {
                meter(dc, z(TEXT_X), z(51), open_w - z(46), v, a);
                label_right(
                    dc,
                    &format!("{v}%"),
                    z(TEXT_X) + open_w,
                    z(42),
                    z(13),
                    dim(WHITE, a),
                );
            } else if let Some(text) = audio::notice() {
                label(
                    dc,
                    &text,
                    z(TEXT_X),
                    z(41),
                    open_w,
                    z(14),
                    false,
                    soft,
                    false,
                );
            } else if hot == 8 && lyrics_visible() && sung.is_none() {
                label(
                    dc,
                    lyrics::island_note(),
                    z(TEXT_X),
                    z(41),
                    open_w,
                    z(14),
                    false,
                    soft,
                    false,
                );
            } else if let Some((text, k)) = &sung {
                lyrics::island_line(
                    dc,
                    (text, *k),
                    (z(TEXT_X), z(41), open_w),
                    z(14),
                    dim(accent, a),
                    false,
                );
            } else {
                line(
                    dc,
                    artist,
                    (z(TEXT_X), z(41), open_w),
                    (open_w, open_w),
                    z(14),
                    false,
                    soft,
                );
            }
            if over {
                if a > 0.5 {
                    spotify::logo(
                        dc,
                        xpos(spotify::BUTTON),
                        z(TOP_Y),
                        z(10),
                        hot == spotify::BUTTON,
                    );
                }
                let on = lyrics_visible();
                let color = if on {
                    accent
                } else if hot == 8 {
                    WHITE
                } else {
                    0xb0b0b0
                };
                f.icon(xpos(8), z(TOP_Y), z(18), 8, dim(color, a), on);
                let color = if hot == 5 { WHITE } else { 0xb0b0b0 };
                f.icon(xpos(5), z(TOP_Y), z(16), 5, dim(color, a), false);
            }
            let drag = DRAG.load(Relaxed);
            let ms = if drag >= 0 {
                drag as i64 * 1000
            } else {
                m.playhead_ms()
            };
            let len = right() - z(TEXT_X);
            let y = z(SEEK_Y) + dy;
            let hover = hot == 4 || drag >= 0;
            let (r, knob) = (z(2), z(6));
            shape(dc, z(TEXT_X), y - r, len, 2 * r, 2 * r, dim(0x3b3b3b, a));
            if m.dur > 0 {
                let dx = (ms * len as i64 / (m.dur * 1000)).clamp(0, len as i64) as i32;
                if dx > 0 {
                    let color = if hover { accent } else { 0xededed };
                    shape(dc, z(TEXT_X), y - r, dx, 2 * r, 2 * r, dim(color, a));
                }
                if hover {
                    shape(
                        dc,
                        z(TEXT_X) + dx - knob,
                        y - knob,
                        2 * knob,
                        2 * knob,
                        2 * knob,
                        dim(WHITE, a),
                    );
                }
            }
            label_right(
                dc,
                &clock(ms / 1000, m.dur),
                right(),
                z(ROW_Y) + dy - z(9),
                z(12),
                soft,
            );
            for i in [6, 1, 2, 3, 7] {
                let state = match i {
                    6 => lyrics::SHUFFLE.load(Relaxed),
                    7 => lyrics::REPEAT.load(Relaxed),
                    _ => 0,
                };
                let color = if state < 0 {
                    0x515151
                } else if state > 0 {
                    accent
                } else if i < 4 || hot == i {
                    WHITE
                } else {
                    0x9ea093
                };
                let size = match i {
                    2 => z(32),
                    1 | 3 => z(23),
                    _ => z(18),
                } + if i == hot { 2 } else { 0 };
                f.icon(
                    xpos(i),
                    z(ROW_Y) + dy,
                    size,
                    if i == 2 { 12 } else { i },
                    dim(color, a),
                    if i == 2 { active } else { state == 1 },
                );
                if state > 0 {
                    shape(
                        dc,
                        xpos(i) - r,
                        z(ROW_Y) + dy + z(13),
                        2 * r,
                        2 * r,
                        2 * r,
                        dim(accent, a),
                    );
                }
            }
        }
        drop(m);
        drop(guard);
        GdiFlush();
        let pixels = std::slice::from_raw_parts_mut(bits as *mut [u8; 4], (w * 228) as usize);
        let r = if bh < 38 {
            8. + (38 - bh) as f32 / 4.
        } else {
            small as f32 * 0.31
        };
        round_edges(
            pixels,
            w,
            ax,
            ay,
            size,
            size,
            r + (z(20) as f32 - r) * t,
            false,
        );
        round_edges(pixels, w, x, 0, cw, ch, d as f32 / 2., true);
        let blend = BLENDFUNCTION {
            BlendOp: 0,
            BlendFlags: 0,
            SourceConstantAlpha: (prefs::ALPHA.load(Relaxed) * 255 / 100) as u8,
            AlphaFormat: 1,
        };
        let extent = windows_sys::Win32::Foundation::SIZE { cx: w, cy: 228 };
        if h.is_null()
            || UpdateLayeredWindow(
                h,
                nil(),
                nil(),
                &extent,
                dc,
                &POINT { x: 0, y: 0 },
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
        {
            BitBlt(dst, 0, 0, w, 228, dc, 0, 0, SRCCOPY);
        }
    });
}
#[test]
fn animation_never_reverses() {
    for kind in [
        Rest::Title,
        Rest::Lyric,
        Rest::Cover,
        Rest::Volume,
        Rest::Game,
    ] {
        let base = rest_size(kind);
        let mut prev = dims(0., base);
        assert_eq!((prev.0, prev.1), base);
        for step in 1..=STEPS {
            let t = ease(step as f32 / STEPS as f32);
            let next = dims(t, base);
            assert!(t <= 1. && next.0 >= prev.0 && next.1 >= prev.1 && next.2 >= prev.2);
            prev = next;
        }
        assert_eq!(prev, dims(1., base));
    }
}
#[test]
fn resting_sizes_slide() {
    let m = Morph {
        start: std::time::Instant::now(),
        from: (212., 38.),
        to: (388, 38),
    };
    let mut last = m.at(0.);
    assert_eq!(last, (212., 38., 0.));
    for ms in (0..=220).step_by(10) {
        let v = m.at(ms as f32);
        assert!(v.0 >= last.0 && v.2 >= last.2);
        last = v;
    }
    assert_eq!(last, (388., 38., 1.));
}
#[test]
fn resting_content() {
    let view = VIEW.swap(1, Relaxed);
    assert_eq!(rest(true), Rest::Lyric);
    assert_eq!(rest(false), Rest::Title);
    VIEW.store(2, Relaxed);
    assert_eq!(rest(true), Rest::Cover);
    VIEW.store(view, Relaxed);
}
#[test]
fn soft_edges() {
    let mut p = vec![[255; 4]; 34 * 34];
    round_edges(&mut p, 34, 0, 0, 34, 34, 6., false);
    assert_eq!(p[0][0], 0);
    assert!(p.iter().any(|v| v[0] > 0 && v[0] < 255));
    assert_eq!(p[17][0], 255);
    round_edges(&mut p, 34, 0, 0, 34, 34, 17., true);
    assert_eq!(p[0], [0; 4]);
    assert!(p.iter().any(|v| v[3] > 0 && v[3] < 255));
    assert_eq!(p[17 * 34 + 17][3], 255);
}
#[test]
fn sizes() {
    for n in [220, 280, 340, 400] {
        SIZE.store(n, Relaxed);
        assert!(rest_size(Rest::Title).0 < width());
        assert!(rest_size(Rest::Lyric).0 <= width());
        let open = dims(1., rest_size(Rest::Title));
        assert!(open.0 < canvas());
        assert_eq!(open.1, z(OPEN_H));
        assert!(xpos(7) + z(14) + z(70) < right());
    }
}

#[cfg(test)]
pub fn sample_art() -> Vec<u8> {
    let mut art = vec![0u8; 320 * 320 * 4];
    for (i, p) in art.chunks_mut(4).enumerate() {
        let (x, y) = ((i % 320) as i32, (i / 320) as i32);
        let sun = (x - 200).pow(2) + (y - 130).pow(2) < 70 * 70;
        let glint = y > 200 && y / 12 % 2 == 0 && (x - 200).abs() < 290 - y;
        p[..3].copy_from_slice(if y < 180 && sun || glint {
            &[90, 166, 242]
        } else if y >= 180 {
            &[115, 110, 44]
        } else {
            &[59, 52, 18]
        });
    }
    art
}
#[cfg(test)]
#[test]
#[ignore]
fn duet_render() {
    unsafe {
        let size = std::env::var("KIP_SIZE").map_or(220, |v| v.parse().unwrap());
        SIZE.store(size, Relaxed);
        let island = ISLAND.swap(true, Relaxed);
        let art = sample_art();
        let previous = std::mem::replace(
            &mut *MEDIA.lock().unwrap(),
            Media {
                key: "k / a".into(),
                bg: glow::Backdrop::sample(&art),
                art,
                time_ms: 85_000,
                dur: 203,
                ..Default::default()
            },
        );
        ART_VERSION.fetch_add(1, Relaxed);
        lyrics::sample("k / a", 84_000, "Işıklar suya iner");
        lyrics::SHUFFLE.store(0, Relaxed);
        lyrics::REPEAT.store(1, Relaxed);
        for (b, v) in audio::BARS.iter().zip([30, 70, 100, 55, 85, 25]) {
            b.store(v, Relaxed);
        }
        let screen = GetDC(nil());
        let dc = CreateCompatibleDC(screen);
        let w = canvas();
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader.biSize = 40;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -228;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = nil();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, nil(), 0);
        assert!(!bmp.is_null());
        let old = SelectObject(dc, bmp);
        let long = "Çok Uzun Bir Şarkı Adı Böyle Görünür";
        for (name, title, view, step, over, notice, wave) in [
            ("rest", "Son Vapur", 0, 0, false, -1, true),
            ("long", long, 0, 0, false, -1, true),
            ("lyric", "Son Vapur", 1, 0, false, -1, true),
            ("cover", "Son Vapur", 2, 0, false, -1, true),
            ("volume", "Son Vapur", 0, 0, false, 64, true),
            ("notice", "Son Vapur", 0, 0, false, -3, true),
            ("mid", "Son Vapur", 0, 500, true, -1, true),
            ("open", "Son Vapur", 0, STEPS, false, -1, true),
            ("hover", long, 0, STEPS, true, -1, true),
            ("openlyric", "Son Vapur", 1, STEPS, true, -1, true),
            ("openvolume", "Son Vapur", 0, STEPS, true, 64, true),
            ("nowave", long, 0, 0, false, -1, false),
            ("nowavecover", "Son Vapur", 2, 0, false, -1, false),
            ("nowaveopen", long, 0, STEPS, false, -1, false),
        ] {
            *NOW.lock().unwrap() = Some((title.into(), "Deniz Ay".into(), true));
            VIEW.store(view, Relaxed);
            STEP.store(step, Relaxed);
            OVER.store(over, Relaxed);
            audio::NOTICE.store(notice, Relaxed);
            audio::LIVE.store(wave, Relaxed);
            draw(nil(), dc);
            GdiFlush();
            let bytes = std::slice::from_raw_parts(bits as *const u8, (w * 228 * 4) as usize);
            if let Ok(dir) = std::env::var("KIP_PREVIEW") {
                std::fs::write(format!("{dir}/island{size}-{name}.bgra"), bytes).unwrap();
            }
            assert!(bytes.iter().filter(|x| **x > 170).count() > 100, "{name}");
        }
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(nil(), screen);
        *NOW.lock().unwrap() = None;
        *MEDIA.lock().unwrap() = previous;
        ISLAND.store(island, Relaxed);
        VIEW.store(0, Relaxed);
        STEP.store(0, Relaxed);
        OVER.store(false, Relaxed);
        audio::NOTICE.store(-1, Relaxed);
        audio::LIVE.store(true, Relaxed);
    }
}
#[test]
fn open_targets() {
    let over = OVER.swap(true, Relaxed);
    let island = ISLAND.swap(true, Relaxed);
    let step = STEP.swap(STEPS, Relaxed);
    let old = std::mem::replace(&mut MEDIA.lock().unwrap().dur, 100);
    for size in [220, 280, 340, 400] {
        SIZE.store(size, Relaxed);
        let point = |x: i32, y: i32| ((y << 16) | x) as isize;
        for i in [5, 8, spotify::BUTTON] {
            assert_eq!(hit(point(xpos(i), z(TOP_Y))), i);
        }
        for i in [1, 2, 3, 6, 7] {
            assert_eq!(hit(point(xpos(i), z(ROW_Y))), i);
        }
        assert_eq!(hit(point(z(TEXT_X) + 40, z(SEEK_Y))), 4);
        assert_eq!(seek(point(z(TEXT_X), z(SEEK_Y))), 0);
        assert_eq!(seek(point((z(TEXT_X) + right() + 1) / 2, z(SEEK_Y))), 50);
        assert_eq!(seek(point(right(), z(SEEK_Y))), 99);
    }
    OVER.store(false, Relaxed);
    assert_eq!(hit(((z(TOP_Y) << 16) | xpos(5)) as isize), 0);
    STEP.store(0, Relaxed);
    assert_eq!(hit(((z(ROW_Y) << 16) | xpos(2)) as isize), 0);
    MEDIA.lock().unwrap().dur = old;
    STEP.store(step, Relaxed);
    ISLAND.store(island, Relaxed);
    OVER.store(over, Relaxed);
}
#[test]
fn icons_ignore_what_is_behind_them() {
    unsafe {
        let screen = GetDC(nil());
        let icon = |behind: bool| {
            let mut f = Surface::create(screen, 60).unwrap();
            PatBlt(f.dc, 0, 0, 60, 228, BLACKNESS);
            if behind {
                shape(f.dc, 28, 20, 3, 20, 3, WHITE);
            }
            f.icon(30, 30, 18, 8, WHITE, false);
            GdiFlush();
            std::slice::from_raw_parts(f.bits as *const u8, 60 * 228 * 4)
                .chunks(4)
                .enumerate()
                .filter(|(i, _)| (21..39).contains(&(i % 60)) && (21..39).contains(&(i / 60)))
                .map(|(_, p)| p[0])
                .collect::<Vec<_>>()
        };
        let clean = icon(false);
        assert!(clean.iter().any(|v| *v > 100));
        assert!(icon(true) == clean);
        ReleaseDC(nil(), screen);
    }
}
#[test]
fn island_follows_the_size_setting() {
    let old = SIZE.load(Relaxed);
    let mut last = (0, 0);
    for n in [220, 280, 340, 400] {
        SIZE.store(n, Relaxed);
        let (rest, open) = (rest_size(Rest::Title), dims(1., rest_size(Rest::Title)));
        assert!(rest.1 >= 44 && rest.1 > last.0 && open.1 > last.1 && open.1 <= 228);
        assert_eq!(rest_size(Rest::Game).1, 30);
        last = (rest.1, open.1);
    }
    SIZE.store(old, Relaxed);
}
#[test]
fn hidden_wave_leaves_no_gap() {
    let old = audio::LIVE.swap(true, Relaxed);
    let with = rest_size(Rest::Cover);
    audio::LIVE.store(false, Relaxed);
    let without = rest_size(Rest::Cover);
    assert!(without.0 == without.1 && without.0 < with.0);
    audio::LIVE.store(old, Relaxed);
}
#[test]
fn shuffle_and_repeat_surround_playback() {
    assert!([6, 1, 2, 3, 7].windows(2).all(|w| xpos(w[0]) < xpos(w[1])));
    for n in [220, 280, 340, 400] {
        let x = |i| button(n, i).0;
        assert!([6, 1, 2, 3, 7, 8].windows(2).all(|w| x(w[0]) < x(w[1])));
    }
}
#[test]
#[ignore]
fn frame_bench() {
    unsafe {
        let old_size = SIZE.swap(400, Relaxed);
        let old_art = ART.swap(true, Relaxed);
        let prev = NOW.lock().unwrap().replace((
            "A long track title for scrolling".into(),
            "Artist, Guest".into(),
            true,
        ));
        let art = std::mem::replace(
            &mut MEDIA.lock().unwrap().art,
            (0..320 * 320 * 4).map(|i| (i % 251) as u8).collect(),
        );
        let dc = GetDC(nil());
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, canvas(), 228);
        let old = SelectObject(mem, bmp);
        for mode in 0..3 {
            let mut samples = vec![];
            for i in 0i32..420 {
                STEP.store(
                    match mode {
                        0 => 0,
                        1 => STEPS,
                        _ => ((i % 32) - 16).abs() * STEPS / 16,
                    },
                    Relaxed,
                );
                let start = std::time::Instant::now();
                draw(nil(), mem);
                GdiFlush();
                if i >= 20 {
                    samples.push(start.elapsed().as_micros());
                }
            }
            samples.sort();
            println!(
                "render mode={mode} median={}us p95={}us p99={}us max={}us",
                samples[200], samples[380], samples[396], samples[399]
            );
        }
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
        ReleaseDC(nil(), dc);
        SIZE.store(old_size, Relaxed);
        STEP.store(0, Relaxed);
        ART.store(old_art, Relaxed);
        *NOW.lock().unwrap() = prev;
        MEDIA.lock().unwrap().art = art;
    }
}

#[test]
#[ignore]
fn layered_hover_cycles() {
    unsafe {
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE,
            wide("STATIC").as_ptr(),
            nil(),
            WS_POPUP,
            -30000,
            -30000,
            canvas(),
            228,
            nil(),
            nil(),
            GetModuleHandleW(nil()),
            nil(),
        );
        assert!(!h.is_null());
        let was = ISLAND.swap(true, Relaxed);
        let over = OVER.swap(true, Relaxed);
        let low = LOW.swap(false, Relaxed);
        let dc = GetDC(h);
        STEP.store(0, Relaxed);
        TARGET.store(0, Relaxed);
        let mut frames = 0;
        let mut worst = 0;
        for cycle in 0..12 {
            let small = cycle % 2 == 1;
            let start = std::time::Instant::now();
            transition(h, small);
            let mut last = STEP.load(Relaxed);
            while MOTION.lock().unwrap().is_some() {
                let mut msg = zeroed();
                if PeekMessageW(&mut msg, h, WM_TIMER, WM_TIMER, PM_REMOVE) != 0 && msg.wParam == 23
                {
                    tick(h);
                    let next = STEP.load(Relaxed);
                    assert!(if small { next <= last } else { next >= last });
                    last = next;
                    draw(h, dc);
                    frames += 1;
                } else {
                    std::thread::sleep(Duration::from_millis(1));
                }
                assert!(start.elapsed().as_secs() < 3);
            }
            assert_eq!(STEP.load(Relaxed), if small { 0 } else { STEPS });
            worst = worst.max(start.elapsed().as_millis());
        }
        // The resting island must also reach its new size when the content changes.
        TARGET.store(0, Relaxed);
        STEP.store(0, Relaxed);
        for (view, size) in [(2, rest_size(Rest::Cover)), (0, rest_size(Rest::Title))] {
            VIEW.store(view, Relaxed);
            draw(h, dc);
            assert!(morphing());
            let start = std::time::Instant::now();
            while morphing() {
                let mut msg = zeroed();
                if PeekMessageW(&mut msg, h, WM_TIMER, WM_TIMER, PM_REMOVE) != 0 && msg.wParam == 23
                {
                    tick(h);
                    draw(h, dc);
                } else {
                    std::thread::sleep(Duration::from_millis(1));
                }
                assert!(start.elapsed().as_secs() < 3);
            }
            assert_eq!(settle(size, true), (size.0, size.1, 1.));
        }
        println!("Layered window: 12 transitions, {frames} frames, slowest {worst} ms");
        ReleaseDC(h, dc);
        DestroyWindow(h);
        ISLAND.store(was, Relaxed);
        LOW.store(low, Relaxed);
        OVER.store(over, Relaxed);
        MINI.store(false, Relaxed);
    }
}
