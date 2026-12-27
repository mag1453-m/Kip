use super::*;
use lang::pick;
use prefs::{ALPHA, ISLAND};
use windows_sys::Win32::UI::Controls::Dialogs::*;
#[derive(Clone, PartialEq, Debug)]
struct Profile {
    path: String,
    size: i32,
    alpha: i32,
    anchor: i32,
}
static LIST: Mutex<Vec<Profile>> = Mutex::new(Vec::new());
static SEL: AtomicI32 = AtomicI32::new(0);
static ACTIVE: AtomicI32 = AtomicI32::new(-1);
static BASE: Mutex<Option<(i32, i32, i32, i32)>> = Mutex::new(None);
pub fn base() -> (i32, i32) {
    BASE.lock()
        .unwrap()
        .map(|v| (v.0, v.1))
        .unwrap_or((SIZE.load(Relaxed), ALPHA.load(Relaxed)))
}
fn file() -> std::path::PathBuf {
    config().with_file_name("Kip-games.json")
}
fn parse(s: &str) -> Vec<Profile> {
    let rows: Vec<(String, i32, i32, i32)> = serde_json::from_str(s).unwrap_or_default();
    rows.into_iter()
        .filter(|(p, n, a, k)| {
            p.ends_with(".exe")
                && matches!(n, 220 | 280 | 340 | 400)
                && (10..=100).contains(a)
                && (0..5).contains(k)
        })
        .map(|(path, size, alpha, anchor)| Profile {
            path,
            size,
            alpha,
            anchor,
        })
        .collect()
}
pub fn load() {
    *LIST.lock().unwrap() = parse(&std::fs::read_to_string(file()).unwrap_or_default());
}
pub fn anchor() -> Option<i32> {
    LIST.lock()
        .unwrap()
        .get(ACTIVE.load(Relaxed) as usize)
        .map(|p| p.anchor)
}
pub fn active() -> bool {
    ACTIVE.load(Relaxed) >= 0
}
pub fn position(r: RECT, w: i32, h: i32, k: i32) -> (i32, i32) {
    let x = match k {
        1 | 3 => r.left + 10,
        2 | 4 => r.right - w - 10,
        _ => (r.left + r.right - w) / 2,
    };
    (x, if k > 2 { r.bottom - h - 10 } else { r.top + 8 })
}
pub static CS_MODE: AtomicI32 = AtomicI32::new(1);
static GAME_SIDE: AtomicI32 = AtomicI32::new(0);
pub fn game_side() -> i32 {
    GAME_SIDE.load(Relaxed)
}
fn cs_side(path: &str, mode: i32, island: bool, custom: bool) -> i32 {
    if island
        && !custom
        && path
            .rsplit(['\\', '/'])
            .next()
            .is_some_and(|s| s.eq_ignore_ascii_case("cs2.exe"))
    {
        mode
    } else {
        0
    }
}
pub fn island_position(a: RECT, canvas: i32, side: i32, compact: i32) -> (i32, i32) {
    if side == 0 {
        return position(a, canvas, 228, anchor().unwrap_or(0));
    }
    let center = (a.left + a.right) / 2;
    let gap = (a.bottom - a.top) * 27 / 100 + 14;
    let direction = if side == 1 { 1 } else { -1 };
    let desired = center + direction * (gap + compact / 2) - canvas / 2;
    let left = desired.clamp(a.left + 4, (a.right - canvas - 4).max(a.left + 4));
    let clear = (left + canvas / 2 - center).abs() - compact / 2 >= gap;
    (
        left,
        a.top
            + if clear {
                8
            } else {
                ((a.bottom - a.top) / 10).max(62)
            },
    )
}
#[test]
fn cs_layout() {
    assert_eq!(cs_side(r"C:\Games\cs2.exe", 1, true, false), 1);
    assert_eq!(cs_side("CS2.EXE", 2, true, false), 2);
    assert_eq!(cs_side("notcs2.exe", 1, true, false), 0);
    assert_eq!(cs_side("cs2.exe", 1, false, false), 0);
    assert_eq!(cs_side("cs2.exe", 1, true, true), 0);
    for (w, h) in [(1920, 1080), (1280, 960), (1024, 768), (2560, 1440)] {
        let r = RECT {
            left: -w,
            top: 0,
            right: 0,
            bottom: h,
        };
        for side in [1, 2] {
            let (x, y) = island_position(r, 372, side, 220);
            assert!(x >= -w && x + 372 <= 0);
            assert_eq!(x + 186 > -w / 2, side == 1);
            assert!(y >= 62 || (x + 186 + w / 2).abs() >= h * 27 / 100 + 110);
        }
    }
}
pub unsafe fn tick(h: HWND) {
    let fg = GetForegroundWindow();
    if fg == h || fg.is_null() || DRAG.load(Relaxed) >= 0 {
        return;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(fg, &mut pid);
    static LAST_FG: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
    let changed = LAST_FG.swap(fg as isize, Relaxed) != fg as isize;
    let island = ISLAND.load(Relaxed);
    if changed
        && island
        && IsWindowVisible(h) != 0
        && !spotify::hidden()
        && pid != std::process::id()
    {
        SetWindowPos(
            h,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE,
        );
        InvalidateRect(h, nil(), 0);
    }
    let mode = CS_MODE.load(Relaxed);
    if (!island || mode == 0) && game_side() == 0 && LIST.lock().unwrap().is_empty() && !active() {
        return;
    }
    static LAST_PROCESS: Mutex<(u32, String)> = Mutex::new((0, String::new()));
    let path = {
        let mut cached = LAST_PROCESS.lock().unwrap();
        if changed || pid != cached.0 || cached.1.is_empty() {
            *cached = (pid, audio::process(pid));
        }
        cached.1.clone()
    };
    let next = LIST
        .lock()
        .unwrap()
        .iter()
        .position(|p| p.path == path)
        .map_or(-1, |i| i as i32);
    let side = cs_side(&path, mode, island, next >= 0);
    let previous = GAME_SIDE.swap(side, Relaxed);
    if next == ACTIVE.load(Relaxed) && previous != side {
        prefs::update(h);
    } else {
        apply(h, next);
    }
}
pub unsafe fn apply(h: HWND, i: i32) {
    if ACTIVE.swap(i, Relaxed) == i {
        return;
    }
    let mut r = zeroed();
    GetWindowRect(h, &mut r);
    let p = LIST.lock().unwrap().get(i as usize).cloned();
    let (n, a, x, y) = if let Some(p) = p {
        BASE.lock().unwrap().get_or_insert((
            SIZE.load(Relaxed),
            ALPHA.load(Relaxed),
            r.left,
            r.top,
        ));
        let (x, y) = position(prefs::area(h), p.size, p.size, p.anchor);
        (p.size, p.alpha, x, y)
    } else {
        let Some(b) = BASE.lock().unwrap().take() else {
            return;
        };
        b
    };
    SIZE.store(n, Relaxed);
    ALPHA.store(a, Relaxed);
    if !ISLAND.load(Relaxed) {
        SetWindowPos(h, HWND_TOPMOST, x, y, n, n, SWP_NOACTIVATE);
    }
    prefs::update(h);
}
unsafe fn choose(h: HWND) -> Option<String> {
    let mut buf = [0u16; 4096];
    let filter = wide("Windows (*.exe)\0*.exe\0");
    let mut q: OPENFILENAMEW = zeroed();
    q.lStructSize = std::mem::size_of_val(&q) as u32;
    q.hwndOwner = h;
    q.lpstrFilter = filter.as_ptr();
    q.lpstrFile = buf.as_mut_ptr();
    q.nMaxFile = 4096;
    q.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST;
    if GetOpenFileNameW(&mut q) == 0 {
        return None;
    }
    let path = String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0)?]).to_lowercase();
    path.ends_with(".exe").then_some(path)
}
pub unsafe fn edit(h: HWND, id: i32) {
    let path = if id == 70 {
        let Some(p) = choose(h) else { return };
        Some(p)
    } else {
        None
    };
    apply(prefs::player(), -1);
    let mut list = LIST.lock().unwrap();
    let i = SEL.load(Relaxed) as usize;
    if let Some(path) = path {
        let idx = list.iter().position(|p| p.path == path).unwrap_or_else(|| {
            list.push(Profile {
                path,
                size: SIZE.load(Relaxed),
                alpha: ALPHA.load(Relaxed),
                anchor: 0,
            });
            list.len() - 1
        });
        SEL.store(idx as i32, Relaxed);
    } else if i < list.len() {
        let len = list.len();
        match id {
            71 => SEL.store(((i + len - 1) % len) as i32, Relaxed),
            72 => SEL.store(((i + 1) % len) as i32, Relaxed),
            73 => {
                list[i].size = match list[i].size {
                    220 => 280,
                    280 => 340,
                    340 => 400,
                    _ => 220,
                }
            }
            74 => {
                list[i].alpha = if list[i].alpha >= 100 {
                    10
                } else {
                    (list[i].alpha + 10).min(100)
                }
            }
            75 => list[i].anchor = (list[i].anchor + 1) % 5,
            76 => {
                list.remove(i);
                SEL.store(i.min(list.len().saturating_sub(1)) as i32, Relaxed);
            }
            _ => return,
        }
    }
    let rows: Vec<_> = list
        .iter()
        .map(|p| (&p.path, p.size, p.alpha, p.anchor))
        .collect();
    if let Ok(data) = serde_json::to_string_pretty(&rows) {
        let _ = install::replace_file(&file(), data.as_bytes(), 2);
    }
}
pub fn info() -> Option<[String; 5]> {
    let list = LIST.lock().unwrap();
    let i = SEL.load(Relaxed) as usize;
    let p = list.get(i)?;
    let name = p.path.rsplit('\\').next()?;
    let pos = [
        pick("Top center", "Üst orta"),
        pick("Top left", "Sol üst"),
        pick("Top right", "Sağ üst"),
        pick("Bottom left", "Sol alt"),
        pick("Bottom right", "Sağ alt"),
    ];
    Some([
        format!("{} / {}    {}", i + 1, list.len(), name),
        p.path.clone(),
        format!("{} px", p.size),
        format!("{}%", p.alpha),
        pos[p.anchor as usize].into(),
    ])
}
#[test]
fn profile_rules() {
    assert_eq!(
        parse(r#"[["a.exe",220,70,4],["b.exe",999,100,0]]"#).len(),
        1
    );
    let r = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    assert_eq!(position(r, 220, 220, 4), (1690, 850));
}
