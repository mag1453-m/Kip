use super::*;
use std::ffi::c_void;
use windows_sys::Win32::Networking::WinHttp::*;
pub static OPEN: AtomicBool = AtomicBool::new(false);
pub static OFFSET: AtomicI32 = AtomicI32::new(0);
pub static SHUFFLE: AtomicI32 = AtomicI32::new(-1);
pub static REPEAT: AtomicI32 = AtomicI32::new(-1);

type Lines = Vec<(i64, String)>;
#[derive(Default)]
enum ResultState {
    #[default]
    Idle,
    Loading,
    Missing,
    Error,
    Found(Lines),
}
struct Motion {
    from: f32,
    to: i32,
    start: std::time::Instant,
    ms: f32,
}
impl Motion {
    fn at(&self, now: std::time::Instant) -> f32 {
        let t = (now.saturating_duration_since(self.start).as_secs_f32() * 1000. / self.ms)
            .clamp(0., 1.);
        self.from + (self.to as f32 - self.from) * smooth(t)
    }
}
#[derive(Default)]
struct Page {
    island_ms: Option<i64>,
    key: String,
    status: ResultState,
    scroll: i32,
    limit: i32,
    rows: Vec<(Vec<u16>, i32, i32)>,
    layout: (i32, i32),
    offset: Option<Motion>,
    asked: i64,
}
static PAGE: Mutex<Page> = Mutex::new(Page {
    island_ms: None,
    key: String::new(),
    status: ResultState::Idle,
    scroll: -1,
    limit: 0,
    rows: Vec::new(),
    layout: (0, 0),
    offset: None,
    asked: 0,
});
pub fn width() -> i32 {
    OFFSET.load(Relaxed)
}
pub fn missing() -> bool {
    matches!(PAGE.lock().unwrap().status, ResultState::Missing)
}
struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}
fn escape(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
// "Song (feat. X) - 2011 Remaster" is usually listed as "Song".
fn simplify(title: &str) -> &str {
    let end = [" - ", " (", " ["]
        .iter()
        .filter_map(|s| title.find(s))
        .min()
        .unwrap_or(title.len());
    let short = title[..end].trim();
    if short.is_empty() {
        title
    } else {
        short
    }
}
#[test]
fn search_title_drops_release_details() {
    assert_eq!(simplify("Heroes - 2017 Remaster"), "Heroes");
    assert_eq!(simplify("Umbrella (feat. JAY-Z)"), "Umbrella");
    assert_eq!(simplify("Song [Live] - Radio Edit"), "Song");
    assert_eq!(simplify("Anti-Hero"), "Anti-Hero");
    assert_eq!(
        simplify("(I Can't Get No) Satisfaction"),
        "(I Can't Get No) Satisfaction"
    );
    assert_eq!(simplify("Plain"), "Plain");
}
// The duration of a new track can arrive after its title, so a search made with
// the previous length may reject every match.
fn stale(status: &ResultState, asked: i64, now: i64) -> bool {
    matches!(status, ResultState::Missing) && now > 0 && (now - asked).abs() > 2
}
fn find(title: &str, artist: &str, dur: i64) -> Result<Lines, ()> {
    let lines = parse(&request(title, artist)?, title, dur)?;
    let short = simplify(title);
    let lead = artist.split([',', ';']).next().unwrap_or(artist).trim();
    if !lines.is_empty() || dur <= 0 || lead.is_empty() || (short == title && lead == artist) {
        return Ok(lines);
    }
    parse(&request(short, lead)?, short, dur)
}
pub fn retry() {
    let mut p = PAGE.lock().unwrap();
    if matches!(p.status, ResultState::Error) {
        p.status = ResultState::Idle;
    }
}
#[test]
fn late_duration_repeats_a_missed_search() {
    assert!(stale(&ResultState::Missing, 240, 180));
    assert!(stale(&ResultState::Missing, 0, 180));
    assert!(!stale(&ResultState::Missing, 180, 181));
    assert!(!stale(&ResultState::Missing, 180, 0));
    assert!(!stale(&ResultState::Loading, 240, 180));
    assert!(!stale(&ResultState::Found(vec![]), 240, 180));
}
fn request(title: &str, artist: &str) -> Result<Vec<u8>, ()> {
    let path = format!(
        "/api/search?track_name={}&artist_name={}",
        escape(title),
        escape(artist)
    );
    unsafe {
        let s = Handle(WinHttpOpen(
            wide(concat!(
                "Kip/",
                env!("CARGO_PKG_VERSION"),
                " (https://github.com/mag1453-m/Kip)"
            ))
            .as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            nil(),
            nil(),
            0,
        ));
        if s.0.is_null() {
            return Err(());
        }
        WinHttpSetTimeouts(s.0, 3500, 4000, 5000, 8000);
        let c = Handle(WinHttpConnect(s.0, wide("lrclib.net").as_ptr(), 443, 0));
        if c.0.is_null() {
            return Err(());
        }
        let r = Handle(WinHttpOpenRequest(
            c.0,
            wide("GET").as_ptr(),
            wide(&path).as_ptr(),
            nil(),
            nil(),
            nil(),
            WINHTTP_FLAG_SECURE,
        ));
        if r.0.is_null()
            || WinHttpSendRequest(r.0, nil(), 0, nil(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(r.0, nil()) == 0
        {
            return Err(());
        }
        let mut code = 0u32;
        let mut size = 4;
        if WinHttpQueryHeaders(
            r.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            nil(),
            (&mut code as *mut u32).cast(),
            &mut size,
            nil(),
        ) == 0
            || code != 200
        {
            return Err(());
        }
        let mut body = Vec::new();
        let mut buf = [0u8; 8192];
        while body.len() < 4_000_000 {
            let mut count = 0;
            if WinHttpReadData(r.0, buf.as_mut_ptr().cast(), 8192, &mut count) == 0 {
                return Err(());
            }
            if count == 0 {
                return Ok(body);
            }
            body.extend_from_slice(&buf[..count as usize]);
        }
        Err(())
    }
}
fn parse(body: &[u8], title: &str, duration: i64) -> Result<Lines, ()> {
    let json: serde_json::Value = serde_json::from_slice(body).map_err(|_| ())?;
    let mut best = None;
    for item in json.as_array().ok_or(())? {
        let diff = (item["duration"].as_f64().unwrap_or_default() - duration as f64).abs();
        let exact = item["trackName"].as_str().unwrap_or("").to_lowercase() == title.to_lowercase();
        if duration > 0 && diff > if exact { 7. } else { 2.5 } {
            continue;
        }
        if duration <= 0 && !exact {
            continue;
        }
        let mut lines = Lines::new();
        for raw in item["syncedLyrics"]
            .as_str()
            .unwrap_or("")
            .lines()
            .take(2000)
        {
            if let Some((tag, line)) = raw.strip_prefix('[').and_then(|x| x.split_once(']')) {
                if let Some((min, sec)) = tag.split_once(':') {
                    if let (Ok(m), Ok(s)) = (min.parse::<f64>(), sec.parse::<f64>()) {
                        let ms = (60. * m + s) * 1000.;
                        if (0.0..=i32::MAX as f64 - 10.).contains(&ms)
                            && (0.0..60.).contains(&s)
                            && m >= 0.
                            && !line.trim().is_empty()
                            && line.len() <= 4096
                        {
                            lines.push((ms as i64, line.trim().to_owned()));
                        }
                    }
                }
            }
        }
        lines.sort_by_key(|l| l.0);
        let sync = !lines.is_empty();
        if !sync {
            lines = item["plainLyrics"]
                .as_str()
                .unwrap_or("")
                .lines()
                .take(2000)
                .filter(|x| x.len() <= 4096 && !x.trim().is_empty())
                .map(|x| (-1, x.to_owned()))
                .collect();
        }
        let score = diff + (if exact { 0. } else { 10. }) + (if sync { 0. } else { 4. });
        if !lines.is_empty() && best.as_ref().is_none_or(|(old, _)| score < *old) {
            best = Some((score, lines))
        }
    }
    Ok(best.map(|(_, l)| l).unwrap_or_default())
}
pub fn check(h: HWND) {
    let (key, dur) = {
        let m = MEDIA.lock().unwrap();
        (m.key.clone(), m.dur)
    };
    let mut page = PAGE.lock().unwrap();
    if page.key != key {
        *page = Page {
            key: key.clone(),
            scroll: -1,
            ..Default::default()
        };
    }
    if stale(&page.status, page.asked, dur) {
        page.status = ResultState::Idle;
    }
    if !(OPEN.load(Relaxed) || island::lyrics_visible())
        || !unsafe { IsWindowVisible(h) != 0 }
        || !matches!(page.status, ResultState::Idle)
    {
        return;
    }
    let Some((title, artist)) = key.rsplit_once(" / ") else {
        return;
    };
    if title.is_empty() || artist.is_empty() {
        return;
    }
    let (title, artist) = (title.to_string(), artist.to_string());
    page.status = ResultState::Loading;
    page.asked = dur;
    let hwnd = h as usize;
    std::thread::spawn(move || {
        let result = find(&title, &artist, dur);
        let mut p = PAGE.lock().unwrap();
        if p.key != key {
            return;
        }
        p.status = match result {
            Ok(l) if !l.is_empty() => ResultState::Found(l),
            Ok(_) => ResultState::Missing,
            Err(_) => ResultState::Error,
        };
        unsafe {
            PostMessageW(hwnd as HWND, WM_APP, 0, 0);
        }
    });
}
pub unsafe fn toggle(h: HWND) {
    if prefs::ISLAND.load(Relaxed) {
        return;
    }
    if missing() && !OPEN.load(Relaxed) {
        return;
    }
    let was = OPEN.fetch_xor(true, Relaxed);
    if !was {
        retry();
    }
    begin_panel(h);
    check(h);
}
pub fn scroll(delta: i32) {
    let mut p = PAGE.lock().unwrap();
    let base = if p.scroll < 0 {
        SCROLL.load(Relaxed)
    } else {
        p.scroll
    };
    p.scroll = (base - delta * 55).clamp(0, p.limit);
}
pub fn resume() {
    PAGE.lock().unwrap().scroll = -1;
}
pub unsafe fn panel(dst: HDC, n: i32, pos: i64, bg: Option<&glow::Backdrop>) {
    let compact = overlay();
    let w = if compact { n } else { n.clamp(260, 360) };
    if !compact && width() == 0 {
        return;
    }
    let dc = CreateCompatibleDC(dst);
    let bmp = CreateCompatibleBitmap(dst, w, n);
    let old = SelectObject(dc, bmp);
    SelectObject(dc, GetStockObject(NULL_PEN));
    SetBkMode(dc, TRANSPARENT as i32);
    let back = prefs::tone(bg, 0.2);
    shape(dc, 0, 0, w, n, 0, back);
    let mut page = PAGE.lock().unwrap();
    let p = &mut *page;
    let hover = if compact {
        HOVER.load(Relaxed)
    } else {
        side::HOT.load(Relaxed)
    };
    if matches!(hover, 9 | 10) {
        visuals::icon_at(
            dc,
            w - 19,
            19,
            if hover == 10 { 21 } else { 18 },
            5,
            WHITE,
            false,
        );
    }
    let font = CreateFontW(
        -(n / 14).clamp(17, 24),
        0,
        0,
        0,
        700,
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
    let prev = SelectObject(dc, font);
    let flags = DT_NOPREFIX | DT_WORDBREAK;
    if let ResultState::Found(lines) = &p.status {
        let sync = lines[0].0 >= 0;
        let current = lines
            .partition_point(|(t, _)| *t <= pos + 140)
            .saturating_sub(1);
        if p.layout != (w, n) || p.rows.len() != lines.len() {
            let mut total = 0;
            let mut rows = Vec::new();
            for (_, line) in lines.iter() {
                let text = wide(line);
                let mut r = RECT {
                    left: 0,
                    top: 0,
                    right: w - 32,
                    bottom: 0,
                };
                DrawTextW(dc, text.as_ptr(), -1, &mut r, flags | DT_CALCRECT);

                rows.push((text, total, r.bottom));
                total += r.bottom + 12;
            }
            p.rows = rows;
            p.layout = (w, n);
            p.offset = None;
        }
        let rows = &p.rows;
        let total = rows.last().map_or(0, |r| r.1 + r.2 + 12);
        let center = rows.get(current).map_or(0, |r| r.1 + r.2 / 2);
        let area = n - 64;
        p.limit = (total - area).max(0);
        let skip = if p.scroll < 0 {
            if sync {
                (center - area / 2).clamp(0, p.limit)
            } else {
                0
            }
        } else {
            p.scroll.min(p.limit)
        };
        let now = std::time::Instant::now();
        if p.offset.as_ref().is_none_or(|motion| motion.to != skip) {
            let from = p.offset.as_ref().map_or(skip as f32, |m| m.at(now));
            let gap = (skip as f32 - from).abs();
            p.offset = Some(Motion {
                from: if gap > n as f32 { skip as f32 } else { from },
                to: skip,
                start: now,
                ms: if p.scroll >= 0 { 210. } else { 330. },
            });
        }
        let skip = p.offset.as_ref().unwrap().at(now).round() as i32;
        SCROLL.store(skip, Relaxed);
        let saved = SaveDC(dc);
        IntersectClipRect(dc, 0, 40, w, n - 24);
        for (i, (line, start, height)) in rows.iter().enumerate() {
            let y = 40 + start - skip;
            if y + height < 40 || y >= n - 24 {
                continue;
            }
            SetTextColor(
                dc,
                if !sync || i == current {
                    WHITE
                } else {
                    settings::mix(back, WHITE, if i < current { 0.4 } else { 0.58 })
                },
            );
            let mut r = RECT {
                left: 16,
                top: y,
                right: w - 16,
                bottom: y + height,
            };
            DrawTextW(dc, line.as_ptr(), -1, &mut r, flags);
        }
        RestoreDC(dc, saved);
        if sync && p.scroll >= 0 {
            label(
                dc,
                lang::pick("Follow", "Takip et"),
                15,
                n - 22,
                90,
                12,
                true,
                0xb1f4b4,
                false,
            );
        }
    } else {
        let txt = match p.status {
            ResultState::Idle => lang::pick(
                "Play a track to see lyrics.",
                "Sözleri görmek için bir şarkı çal.",
            ),
            ResultState::Loading => lang::pick("Looking for lyrics…", "Şarkı sözleri aranıyor…"),
            ResultState::Error => lang::pick(
                "Couldn’t load lyrics. Click to retry.",
                "Sözler yüklenemedi. Tekrar denemek için tıkla.",
            ),
            _ => lang::pick(
                "Lyrics haven’t been added for this song yet.",
                "Bu şarkının sözleri henüz eklenmedi.",
            ),
        };
        SetTextColor(dc, 0xdad7d5);
        let mut r = RECT {
            left: 20,
            top: n / 2 - 18,
            right: w - 20,
            bottom: n - 24,
        };
        DrawTextW(dc, wide(txt).as_ptr(), -1, &mut r, flags | DT_CENTER);
    }

    SelectObject(dc, prev);
    DeleteObject(font);
    let shown = if compact { w } else { width() };
    let src = if RIGHT.load(Relaxed) { w - shown } else { 0 };
    BitBlt(dst, 0, 0, shown, n, dc, src, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
}
static SCROLL: AtomicI32 = AtomicI32::new(0);
fn at_row(p: &Page, x: i32, y: i32, skip: i32) -> Option<i64> {
    let (w, h) = p.layout;
    if !(16..w - 16).contains(&x) || !(40..h - 24).contains(&y) {
        return None;
    }
    let ResultState::Found(lines) = &p.status else {
        return None;
    };
    let yy = y - 40 + skip;
    let i = p.rows.partition_point(|r| r.1 <= yy).checked_sub(1)?;
    let (_, start, height) = &p.rows[i];
    let time = lines.get(i)?.0;
    (yy < start + height && time >= 0).then_some(time)
}
fn line_time(p: &Page, l: isize) -> Option<i64> {
    let shift = if !overlay() && RIGHT.load(Relaxed) {
        (p.layout.0 - width()).max(0)
    } else {
        0
    };
    at_row(
        p,
        l as i16 as i32 + shift,
        (l >> 16) as i16 as i32,
        SCROLL.load(Relaxed),
    )
}
pub fn clickable(l: isize) -> bool {
    line_time(&PAGE.lock().unwrap(), l).is_some()
}
pub fn island_clickable() -> bool {
    PAGE.lock().unwrap().island_ms.is_some()
}
pub unsafe fn jump(h: HWND, point: Option<isize>) {
    let (ms, key) = {
        let p = PAGE.lock().unwrap();
        let time = match point {
            Some(l) => line_time(&p, l),
            None => p.island_ms,
        };
        let Some(ms) = time else { return };
        (ms, p.key.clone())
    };
    let Some(target) = web::current() else { return };
    if !target.matches_track(&key) {
        return;
    }
    {
        let mut m = MEDIA.lock().unwrap();
        if key.is_empty()
            || key != m.key
            || !(0..=i32::MAX as i64 - 10).contains(&ms)
            || (m.dur > 0 && ms >= m.dur * 1000 + 1000)
        {
            return;
        }
        let Some(tx) = TX.get() else { return };
        if tx.try_send((10 + ms as i32, target)).is_err() {
            return;
        }
        m.pos = ms / 1000;
        m.time_ms = ms;
        m.stamp = None;
    }
    resume();
    InvalidateRect(h, nil(), 0);
    if !side::hwnd().is_null() {
        InvalidateRect(side::hwnd(), nil(), 0);
    }
}
#[test]
fn timed_hit() {
    let mut p = Page {
        layout: (260, 220),
        rows: vec![(vec![], 0, 22), (vec![], 32, 44)],
        status: ResultState::Found(vec![(0, "a".into()), (3257, "b".into())]),
        ..Default::default()
    };
    assert_eq!(at_row(&p, 18, 40, 0), Some(0));
    assert_eq!(at_row(&p, 18, 63, 0), None);
    assert_eq!(at_row(&p, 18, 87, 20), Some(3257));
    assert_eq!(at_row(&p, 18, 39, 40), None);
    p.status = ResultState::Found(vec![(-1, "a".into())]);
    assert_eq!(at_row(&p, 18, 40, 0), None);
}
pub unsafe fn panel_click(h: HWND, l: isize) {
    let x = l as i16 as i32 - 0;
    let w = if overlay() {
        SIZE.load(Relaxed)
    } else {
        width()
    };
    let y = (l >> 16) as i16 as i32;
    if y < 38 && x > w - 40 {
        toggle(h);
        return;
    }
    if y < 38 {
        SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
        return;
    }
    if clickable(l) {
        jump(h, Some(l));
        return;
    }
    if y >= SIZE.load(Relaxed) - 24 {
        resume();
    }
    retry();
    check(h);
    InvalidateRect(h, nil(), 0);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_match() {
        assert!(parse(b"[]", "test", 80).unwrap().is_empty());
    }
    #[test]
    fn malformed() {
        assert!(parse(b"bad", "test", 80).is_err());
    }
    #[test]
    fn timed() {
        let json=br#"[{"trackName":"demo","duration":120,"syncedLyrics":"[00:01.25] first\n[00:03.20] second"}]"#;
        assert_eq!(parse(json, "demo", 120).unwrap()[1].0, 3200);
        assert!(parse(json, "demo", 250).unwrap().is_empty());
    }
    #[test]
    fn invalid_times_are_ignored() {
        let json=br#"[{"trackName":"demo","duration":120,"syncedLyrics":"[00:NaN] bad\n[inf:00] bad\n[-1:01] bad\n[00:04] later\n[00:01.25] first"}]"#;
        let rows = parse(json, "demo", 120).unwrap();
        assert_eq!(rows, vec![(1250, "first".into()), (4000, "later".into())]);
    }
    #[test]
    fn plain() {
        let json = br#"[{"trackName":"demo","duration":120,"plainLyrics":"first\nsecond"}]"#;
        assert_eq!(parse(json, "demo", 120).unwrap().len(), 2);
    }
    #[test]
    #[ignore]
    fn network() {
        let r = request("Imagine", "John Lennon").unwrap();
        assert!(!parse(&r, "Imagine", 183).unwrap().is_empty());
        assert!(!find(
            "Imagine - Kip Test Remaster 2099",
            "John Lennon, Nobody",
            183
        )
        .unwrap()
        .is_empty());
    }
}
#[cfg(test)]
#[test]
#[ignore]
fn panel_layout() {
    unsafe {
        let n = 220;
        SIZE.store(n, Relaxed);
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            wide("STATIC").as_ptr(),
            nil(),
            WS_POPUP,
            480,
            60,
            n,
            n,
            nil(),
            nil(),
            GetModuleHandleW(nil()),
            nil(),
        );
        assert!(!h.is_null());
        let mut r: RECT = zeroed();
        GetWindowRect(h, &mut r);
        let left = r.left;
        toggle(h);
        GetWindowRect(h, &mut r);
        assert_eq!(r.left, left);
        assert_eq!(r.right - r.left, 220);
        assert_eq!(width(), 260);
        let dc = GetDC(h);
        PAGE.lock().unwrap().status = ResultState::Found(vec![
            (0, "Example line".into()),
            (5000, "Another example line".into()),
        ]);
        panel(dc, n, 2, None);
        PAGE.lock().unwrap().status = ResultState::Missing;
        panel(dc, n, 2, None);
        assert!(missing());
        assert!(OPEN.load(Relaxed));
        ReleaseDC(h, dc);
        toggle(h);
        GetWindowRect(h, &mut r);
        assert_eq!(r.right - r.left, n);
        assert_eq!(r.left, left);
        DestroyWindow(h);
    }
}
#[cfg(test)]
#[test]
#[ignore]
fn both_modes() {
    unsafe {
        let n = 220;
        SIZE.store(n, Relaxed);
        EXPAND.store(true, Relaxed);
        OPEN.store(false, Relaxed);
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            wide("STATIC").as_ptr(),
            nil(),
            WS_POPUP,
            480,
            60,
            n,
            n,
            nil(),
            nil(),
            GetModuleHandleW(nil()),
            nil(),
        );
        assert!(!h.is_null());
        *PAGE.lock().unwrap() = Page {
            scroll: -1,
            ..Page::default()
        };
        toggle(h);
        PAGE.lock().unwrap().status = ResultState::Found(
            (0..18)
                .map(|i| {
                    (
                        i * 2000,
                        [
                            "Gece yavaşça iner",
                            "Sokak lambaları",
                            "Deniz kıyısında",
                            "Şehrin son vapuru",
                            "Gün ağarırken",
                        ][i as usize % 5]
                            .into(),
                    )
                })
                .collect(),
        );
        let mut art = vec![0; 320 * 320 * 4];
        for (i, p) in art.chunks_mut(4).enumerate() {
            p[..3].copy_from_slice(if i % 320 + i / 320 < 295 {
                &[168, 68, 17]
            } else {
                &[55, 98, 240]
            });
        }
        let bg = glow::Backdrop::sample(&art).unwrap();
        let win = GetDC(h);
        let dc = CreateCompatibleDC(win);
        for expand in [true, false, true, false] {
            EXPAND.store(expand, Relaxed);
            resize(h);
            let mut r = zeroed();
            GetWindowRect(h, &mut r);
            assert_eq!(r.left, 480);
            assert_eq!(r.right - r.left, 220);
            assert_eq!(width(), if expand { 260 } else { 0 });
            assert_eq!(overlay(), !expand);
            let w = if expand { 260 } else { 220 };
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = 40;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -n;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits = nil();
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, nil(), 0);
            assert!(!bmp.is_null());
            let old = SelectObject(dc, bmp);
            panel(dc, n, 8, Some(&bg));
            assert!(clickable((45 << 16) | 22));
            assert!(!clickable((20 << 16) | 22));
            assert_eq!(line_time(&PAGE.lock().unwrap(), (45 << 16) | 22), Some(0));
            if expand {
                assert!(display::protect(side::hwnd(), true));
                assert!(display::protect(side::hwnd(), false));
            }
            GdiFlush();
            if let Ok(dir) = std::env::var("KIP_PREVIEW") {
                std::fs::write(
                    format!("{dir}/{w}.bgra"),
                    std::slice::from_raw_parts(bits as *const u8, (w * n * 4) as usize),
                )
                .unwrap();
            }
            SelectObject(dc, old);
            DeleteObject(bmp);
        }
        assert_eq!(hit((20 << 16) | 201), 10);
        assert_eq!(hit((190 << 16) | 108), 9);
        panel_click(h, (20 << 16) | 201);
        assert!(!OPEN.load(Relaxed));
        assert_eq!(width(), 0);
        DeleteDC(dc);
        ReleaseDC(h, win);
        DestroyWindow(h);
        EXPAND.store(true, Relaxed);
        *PAGE.lock().unwrap() = Page {
            scroll: -1,
            ..Page::default()
        };
    }
}

#[test]
fn motion_is_time_based() {
    let now = std::time::Instant::now();
    let m = Motion {
        from: 10.,
        to: 50,
        start: now,
        ms: 330.,
    };
    let mut previous = 10.;
    for ms in (0..=350).step_by(10) {
        let y = m.at(now + Duration::from_millis(ms));
        assert!(y >= previous && y - previous < 2.);
        previous = y;
    }
    assert_eq!(previous, 50.);
}

fn timed_line(v: &Lines, pos: i64) -> Option<(i64, &str, f32)> {
    let i = v.partition_point(|(t, _)| *t <= pos).checked_sub(1)?;
    let (start, text) = &v[i];
    if *start < 0 || text.trim().is_empty() {
        return None;
    }
    let end = v.get(i + 1).map_or(*start + 5000, |line| line.0);
    let fraction = (pos - start) as f32 / (end - start).max(1) as f32;
    Some((*start, text, ((fraction - 0.12) / 0.76).clamp(0., 1.)))
}
// The line being sung now, and how far it has progressed.
pub fn island_now(key: &str, pos: i64) -> Option<(String, f32)> {
    let mut page = PAGE.lock().unwrap();
    let now = match &page.status {
        ResultState::Found(v) if page.key == key => {
            timed_line(v, pos).map(|(t, s, k)| (t, s.to_string(), k))
        }
        _ => None,
    };
    page.island_ms = now.as_ref().map(|v| v.0);
    now.map(|v| (v.1, v.2))
}
pub fn island_note() -> &'static str {
    match &PAGE.lock().unwrap().status {
        ResultState::Found(v) if v[0].0 < 0 => lang::pick("No timed lyrics", "Zamanlı söz yok"),
        ResultState::Found(_) => lang::pick("Lyrics on", "Sözler açık"),
        ResultState::Missing => lang::pick("No lyrics yet", "Henüz söz eklenmedi"),
        ResultState::Error => lang::pick("Lyrics unavailable", "Sözler yüklenemedi"),
        _ => lang::pick("Looking for lyrics…", "Şarkı sözleri aranıyor…"),
    }
}
pub unsafe fn island_line(
    dc: HDC,
    (text, progress): (&str, f32),
    (x, y, w): (i32, i32, i32),
    font_size: i32,
    color: u32,
    center: bool,
) {
    let font = CreateFontW(
        -font_size,
        0,
        0,
        0,
        700,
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
    let saved = SaveDC(dc);
    SelectObject(dc, font);
    let s = wide(text);
    let mut size: windows_sys::Win32::Foundation::SIZE = zeroed();
    GetTextExtentPoint32W(dc, s.as_ptr(), s.len() as i32 - 1, &mut size);
    let left = if size.cx > w {
        x - ((size.cx - w) as f32 * progress).round() as i32
    } else if center {
        x + (w - size.cx) / 2
    } else {
        x
    };
    IntersectClipRect(dc, x, y, x + w, y + font_size * 3 / 2);
    SetTextColor(dc, color);
    TextOutW(dc, left, y, s.as_ptr(), s.len() as i32 - 1);
    RestoreDC(dc, saved);
    DeleteObject(font);
}
#[test]
fn timed_island_line() {
    let lines = vec![
        (1000, "first".to_string()),
        (3000, "second".to_string()),
        (4000, " ".to_string()),
    ];
    assert_eq!(timed_line(&lines, 500), None);
    assert_eq!(timed_line(&lines, 2000), Some((1000, "first", 0.5)));
    assert_eq!(timed_line(&lines, 3000), Some((3000, "second", 0.)));
    assert_eq!(timed_line(&lines, 4100), None);
    assert_eq!(timed_line(&vec![(-1, "plain".to_string())], 10), None);
}
#[cfg(test)]
pub fn sample(key: &str, ms: i64, text: &str) {
    *PAGE.lock().unwrap() = Page {
        key: key.into(),
        scroll: -1,
        status: ResultState::Found(vec![(ms, text.into()), (ms + 4000, "Son".into())]),
        ..Page::default()
    };
}
