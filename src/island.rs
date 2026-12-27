use super::*;
use prefs::{ISLAND, LOW, MINI};
pub static POP: AtomicBool = AtomicBool::new(true);
pub static ALLOW_LYRICS: AtomicBool = AtomicBool::new(true);
pub static PIN: AtomicBool = AtomicBool::new(false);
pub fn lyrics_visible() -> bool {
    ISLAND.load(Relaxed) && ALLOW_LYRICS.load(Relaxed) && PIN.load(Relaxed)
}
pub unsafe fn lyrics_toggle(h: HWND) {
    if !ALLOW_LYRICS.load(Relaxed) {
        return;
    }
    if !PIN.fetch_xor(true, Relaxed) {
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
fn width() -> i32 {
    356 + (SIZE.load(Relaxed) - 220) * 2 / 5
}
fn compact() -> i32 {
    if profiles::game_side() != 0 {
        return 220;
    }
    252 + (SIZE.load(Relaxed) - 220) / 6
}
pub fn progress() -> f32 {
    let x = STEP.load(Relaxed) as f32 / STEPS as f32;
    x
}
#[cfg(test)]
fn ease(x: f32) -> f32 {
    1. - (1. - x).powi(3)
}
fn dims(t: f32) -> (i32, i32, i32) {
    let width = compact() + ((width() - compact()) as f32 * t).round() as i32;
    let height = if lyrics_visible() { 78 } else { 48 } + (136. * t).round() as i32;
    (width, height, 48 + (24. * t).round() as i32)
}
fn canvas() -> i32 {
    width() + 16
}
unsafe fn place(h: HWND) {
    let a = prefs::area(h);
    let w = canvas();
    let (left, top) = profiles::island_position(a, w, profiles::game_side(), compact());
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
    if next == goal {
        KillTimer(h, 23);
        *MOTION.lock().unwrap() = None;
        MINI.store(next == 0, Relaxed);
        heartbeat(h);
    }
    if prev != next {
        InvalidateRect(h, nil(), 0);
    }
}
fn xpos(i: i32) -> i32 {
    let mid = canvas() / 2;
    match i {
        1 => mid - 70,
        2 => mid,
        3 => mid + 70,
        6 => 44,
        7 => canvas() - 44,

        5 => canvas() - 32,
        _ => 0,
    }
}
fn wave(t: f32) -> (i32, i32) {
    let start = (canvas() - compact()) / 2 + compact() - 39;
    (
        start + ((canvas() - 52 - start) as f32 * t).round() as i32,
        24 + (30. * t).round() as i32,
    )
}
pub fn hit(l: isize) -> i32 {
    let (bx, by) = wave(progress());
    if OVER.load(Relaxed)
        && (l as i16 as i32 - (bx - 21)).abs() <= 14
        && ((l >> 16) as i16 as i32 - by).abs() <= 14
    {
        return spotify::BUTTON;
    }
    if lyrics_visible() {
        let (w, height, _) = dims(progress());
        let x = l as i16 as i32;
        let y = (l >> 16) as i16 as i32;
        let left = (canvas() - w) / 2 + 22;
        if (height - 30..height - 9).contains(&y)
            && (left..canvas() - left).contains(&x)
            && lyrics::island_clickable()
        {
            return 12;
        }
    }
    if STEP.load(Relaxed) < STEPS * 3 / 8 {
        return 0;
    }
    let x = l as i16 as i32;
    let y = (l >> 16) as i16 as i32;
    if y < 37
        && (x - (canvas() - 65)).abs() < 14
        && OVER.load(Relaxed)
        && ALLOW_LYRICS.load(Relaxed)
    {
        return 8;
    }
    if y < 40 && x > canvas() - 52 {
        return 5;
    }

    if (y - 101).abs() <= 12 && x >= 54 && x <= canvas() - 54 && MEDIA.lock().unwrap().dur > 0 {
        return 4;
    }
    if (y - 144).abs() <= 23 {
        for i in [1, 2, 3, 6, 7] {
            if (x - xpos(i)).abs() <= 23 {
                return i;
            }
        }
    }
    0
}
pub fn seek(l: isize) -> i32 {
    let len = canvas() - 132;
    let x = (l as i16 as i32 - 66).clamp(0, len);
    let d = MEDIA.lock().unwrap().dur;
    (x as i64 * d / len as i64).min((d - 1).max(0)) as i32
}
fn dim(color: u32, k: f32) -> u32 {
    let f = |x: u32| ((x & 255) as f32 * k).round() as u32;
    f(color) | (f(color >> 8) << 8) | (f(color >> 16) << 16)
}
unsafe fn line(dc: HDC, text: &str, x: i32, y: i32, w: i32, size: i32, bold: bool) {
    if (profiles::game_side() != 0 || LOW.load(Relaxed)) && progress() == 0. {
        label(
            dc,
            text,
            x,
            y,
            w,
            size,
            bold,
            if bold { WHITE } else { 0xc6c3c1 },
            false,
        );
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
        IntersectClipRect(dc, x, y, x + w, y + size + 7);
        SetTextColor(dc, if bold { WHITE } else { 0xc6c3c1 });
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
        let small = offset(compact() - 100);
        let large = offset(canvas() - 193);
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
            album: vec![None; 27],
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
    let (cw, ch, d) = dims(t);
    let x = (w - cw) / 2;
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
        let lerp = |a: i32, b: i32| a + ((b - a) as f32 * t).round() as i32;
        let left = (w - compact()) / 2;
        let ax = lerp(left + 9, 29);
        let ay = lerp(7, 20);
        let size = 34 + (26. * t).round() as i32;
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
            let slot = &mut f.album[(size - 34) as usize];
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
        let (bx, by) = wave(t);
        let show_logo = OVER.load(Relaxed);
        if show_logo {
            spotify::logo(dc, bx - 21, by, hot == spotify::BUTTON);
        }
        for i in 0..6 {
            let level = if active && !web::active() && audio::LIVE.load(Relaxed) {
                audio::BARS[i as usize].load(Relaxed) as f32 / 100.
            } else {
                0.
            };
            let bar = 4 + (level * 23.).round() as i32;
            shape(
                dc,
                bx + i * 5,
                by - bar / 2,
                3,
                bar,
                3,
                dim(accent, 0.8 + level * 0.2),
            );
        }
        let tx = lerp(left + 51, 103);
        let tw = bx - tx - if show_logo { 38 } else { 10 };
        let ty = 6 + (20. * t).round() as i32;
        line(dc, title, tx, ty, tw, 15, true);
        let notice = audio::notice();
        line(
            dc,
            notice.as_deref().unwrap_or(artist),
            tx,
            lerp(24, 49),
            tw,
            13,
            false,
        );
        if lyrics_visible() {
            lyrics::island_line(
                dc,
                &m.key,
                m.playhead_ms(),
                x + 22,
                ch - 30,
                cw - 44,
                accent,
            );
        }
        let a = smooth(((t - 0.58) / 0.42).clamp(0., 1.));
        if a > 0. {
            let dy = ((1. - a) * 10.) as i32;
            if OVER.load(Relaxed) {
                if ALLOW_LYRICS.load(Relaxed) {
                    let color = if lyrics_visible() {
                        accent
                    } else if hot == 8 {
                        WHITE
                    } else {
                        0xb0b0b0
                    };
                    f.icon(w - 65, 22, 18, 8, dim(color, a), lyrics_visible());
                }
                f.icon(
                    xpos(5),
                    22,
                    if hot == 5 { 18 } else { 16 },
                    5,
                    dim(0xb0b0b0, a),
                    false,
                );
            }
            let drag = DRAG.load(Relaxed);
            let pos = if drag >= 0 {
                drag as i64
            } else {
                m.playhead_ms() / 1000
            };
            let time = |n: i64| format!("{}:{:02}", n / 60, n % 60);
            let y = 101 + dy;
            let len = w - 132;
            let dx = if m.dur > 0 {
                ((if drag >= 0 {
                    pos * 1000
                } else {
                    m.playhead_ms()
                }) * len as i64
                    / (m.dur * 1000))
                    .clamp(0, len as i64) as i32
            } else {
                0
            };
            label(
                dc,
                &time(pos),
                20,
                y - 9,
                42,
                13,
                true,
                dim(0xb9b7b5, a),
                true,
            );
            label(
                dc,
                &format!("−{}", time((m.dur - pos).max(0))),
                w - 65,
                y - 9,
                52,
                13,
                true,
                dim(0xb9b7b5, a),
                true,
            );
            shape(dc, 66, y - 2, len, 5, 5, dim(0x373737, a));
            if dx > 0 {
                shape(
                    dc,
                    66,
                    y - 2,
                    dx,
                    5,
                    5,
                    dim(
                        if hot == 4 || drag >= 0 {
                            accent
                        } else {
                            0xededed
                        },
                        a,
                    ),
                )
            }
            if hot == 4 || drag >= 0 {
                shape(dc, 60 + dx, y - 6, 12, 12, 12, dim(WHITE, a));
            }
            for i in [1, 2, 3, 6, 7] {
                let cx = xpos(i);
                let cy = 144 + dy;
                let state = match i {
                    6 => lyrics::SHUFFLE.load(Relaxed),
                    7 => lyrics::REPEAT.load(Relaxed),

                    _ => 0,
                };
                let c = if state < 0 {
                    0x515151
                } else if state > 0 {
                    accent
                } else if i < 4 || hot == i {
                    WHITE
                } else {
                    0xaaa9a8
                };
                let sz = match i {
                    2 => 42,
                    1 | 3 => 26,
                    _ => 22,
                } + if i == hot { 3 } else { 0 };
                f.icon(
                    cx,
                    cy,
                    sz,
                    i,
                    dim(c, a),
                    if i == 2 { active } else { state == 1 },
                );
                if state > 0 {
                    shape(dc, cx - 2, cy + 15, 4, 4, 4, dim(accent, a));
                }
            }
        }
        drop(m);
        drop(guard);
        GdiFlush();
        let pixels = std::slice::from_raw_parts_mut(bits as *mut [u8; 4], (w * 228) as usize);
        round_edges(pixels, w, ax, ay, size, size, 6. + 5.5 * t, false);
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
    let mut prev = dims(0.);
    for step in 1..=STEPS {
        let t = ease(step as f32 / STEPS as f32);
        let next = dims(t);
        assert!(t <= 1. && next.0 >= prev.0 && next.1 >= prev.1 && next.2 >= prev.2);
        prev = next;
    }
    assert_eq!(prev, dims(1.));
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
        assert!(compact() < width());
        assert!(dims(1.).0 < canvas());
        assert_eq!(dims(0.).1, 48);
        assert_eq!(dims(1.).1, 184);
    }
}

#[cfg(test)]
#[test]
#[ignore]
fn duet_render() {
    unsafe {
        SIZE.store(220, Relaxed);
        *NOW.lock().unwrap() = Some(("SURF".into(), "Murda, Motive".into(), true));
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
        for step in [0, 16] {
            STEP.store(step * STEPS / 16, Relaxed);
            draw(nil(), dc);
            GdiFlush();
            let bytes = std::slice::from_raw_parts(bits as *const u8, (w * 228 * 4) as usize);
            if let Ok(dir) = std::env::var("KIP_PREVIEW") {
                std::fs::write(format!("{dir}/duet{step}.bgra"), bytes).unwrap();
            }
            assert!(bytes.iter().filter(|x| **x > 170).count() > 100);
        }
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(nil(), screen);
        *NOW.lock().unwrap() = None;
        STEP.store(0, Relaxed);
    }
}

#[test]
#[ignore]
fn spotify_target() {
    STEP.store(STEPS, Relaxed);
    for size in [220, 280, 340, 400] {
        SIZE.store(size, Relaxed);
        for step in 0..=STEPS {
            STEP.store(step, Relaxed);
            let (bx, by) = wave(progress());
            let point = ((by << 16) + bx - 21) as isize;
            OVER.store(false, Relaxed);
            assert_ne!(hit(point), spotify::BUTTON);
            OVER.store(true, Relaxed);
            assert_eq!(hit(point), spotify::BUTTON);
            OVER.store(false, Relaxed);
        }
        for i in [1, 2, 3, 6, 7] {
            assert_eq!(hit(((144 << 16) + xpos(i)) as isize), i);
        }
    }
    STEP.store(0, Relaxed);
}

#[test]
fn island_toggle() {
    let prev = ISLAND.swap(true, Relaxed);
    let over = OVER.swap(true, Relaxed);
    let step = STEP.swap(STEPS, Relaxed);
    assert!(!lyrics_visible());
    assert_eq!(hit(((22 << 16) + canvas() - 65) as isize), 8);
    PIN.store(true, Relaxed);
    assert_eq!(dims(0.).1, 78);
    assert_eq!(dims(1.).1, 214);
    PIN.store(false, Relaxed);
    STEP.store(step, Relaxed);
    OVER.store(over, Relaxed);
    ISLAND.store(prev, Relaxed);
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
        println!("Layered window: 12 transitions, {frames} frames, slowest {worst} ms");
        ReleaseDC(h, dc);
        DestroyWindow(h);
        ISLAND.store(was, Relaxed);
        LOW.store(low, Relaxed);
        OVER.store(over, Relaxed);
        MINI.store(false, Relaxed);
    }
}
