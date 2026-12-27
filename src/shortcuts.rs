use super::*;
const DEFAULT: [u32; 5] = [3 << 16 | 37, 3 << 16 | 40, 3 << 16 | 39, 0, 0];
static BINDS: Mutex<[u32; 5]> = Mutex::new(DEFAULT);
static BUSY: AtomicI32 = AtomicI32::new(0);
pub static EDIT: AtomicI32 = AtomicI32::new(-1);
pub static ERROR: AtomicBool = AtomicBool::new(false);
pub fn load(cfg: &str) {
    for (i, v) in cfg
        .lines()
        .find_map(|s| s.strip_prefix("keys="))
        .unwrap_or("")
        .split(',')
        .take(5)
        .enumerate()
    {
        if let Ok(k) = v.parse::<u32>() {
            if k == 0 || valid(k) {
                BINDS.lock().unwrap()[i] = k;
            }
        }
    }
}
pub fn save() -> String {
    format!(
        "\nkeys={}",
        BINDS
            .lock()
            .unwrap()
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",")
    )
}
fn valid(k: u32) -> bool {
    let vk = k & 65535;
    let mods = k >> 16;
    mods <= 7
        && (1..=254).contains(&vk)
        && !matches!(vk,16..=18|27|91|92|160..=165)
        && (mods & 3 != 0 || (112..=135).contains(&vk))
}
unsafe fn register(h: HWND, i: usize, k: u32) -> bool {
    k == 0 || RegisterHotKey(h, i as i32 + 1, (k >> 16) | MOD_NOREPEAT, k & 65535) != 0
}
pub unsafe fn start(h: HWND) {
    BUSY.store(0, Relaxed);
    for (i, k) in BINDS.lock().unwrap().iter().enumerate() {
        if !register(h, i, *k) {
            BUSY.fetch_or(1 << i, Relaxed);
        }
    }
}
pub fn name(i: usize) -> String {
    if EDIT.load(Relaxed) == i as i32 {
        return lang::pick("Press keys…", "Tuşlara bas…").into();
    }
    let k = BINDS.lock().unwrap()[i];
    if k == 0 {
        return lang::pick("Unassigned", "Atanmamış").into();
    }
    let mut s = String::new();
    for (flag, name) in [(2, "Ctrl + "), (1, "Alt + "), (4, "Shift + ")] {
        if (k >> 16) & flag != 0 {
            s.push_str(name)
        }
    }
    let v = k & 65535;
    let mut buf = [0u16; 64];
    unsafe {
        let code = MapVirtualKeyW(v, MAPVK_VK_TO_VSC);
        let len = GetKeyNameTextW(
            ((code << 16) | if (33..=46).contains(&v) { 1 << 24 } else { 0 }) as i32,
            buf.as_mut_ptr(),
            64,
        );
        if len > 0 {
            s.push_str(&String::from_utf16_lossy(&buf[..len as usize]))
        } else {
            s.push_str(&format!("VK {v}"))
        }
    }
    if BUSY.load(Relaxed) & (1 << i) != 0 {
        s.push_str(" !")
    }
    s
}
pub unsafe fn key(v: u32) {
    if matches!(v,16..=18|160..=165) {
        return;
    }
    let i = EDIT.load(Relaxed) as usize;
    if i >= 5 {
        return;
    }
    if v == 27 {
        EDIT.store(-1, Relaxed);
        ERROR.store(false, Relaxed);
        return;
    }
    let mods = (GetKeyState(18) < 0) as u32
        | (((GetKeyState(17) < 0) as u32) << 1)
        | (((GetKeyState(16) < 0) as u32) << 2);
    let k = if v == 46 || v == 8 { 0 } else { mods << 16 | v };
    let mut b = BINDS.lock().unwrap();
    ERROR.store(true, Relaxed);
    if k != 0 && (!valid(k) || b.iter().enumerate().any(|(j, t)| i != j && *t == k)) {
        return;
    }
    let h = prefs::player();
    UnregisterHotKey(h, i as i32 + 1);
    if !register(h, i, k) {
        register(h, i, b[i]);
        return;
    }
    BUSY.fetch_and(!(1 << i), Relaxed);
    b[i] = k;
    drop(b);
    ERROR.store(false, Relaxed);
    EDIT.store(-1, Relaxed);
    super::save();
}
#[test]
fn safe_combos() {
    assert!(valid(DEFAULT[0]));
    assert!(!valid(65));
    assert!(valid(112));
    assert!(!valid(4 << 16 | 65));
}
