use super::*;
use lang::pick;
use std::{ffi::c_void, fs, process::Command};
use windows_sys::Win32::{Networking::WinHttp::*, Security::Cryptography::*};
pub static ENABLED: AtomicBool = AtomicBool::new(true);
static STATE: AtomicI32 = AtomicI32::new(0);
const VERSION: &str = env!("CARGO_PKG_VERSION");
const BASE: &str = "/mag1453-m/Kip-Releases/releases";
const MAX: usize = 16 * 1024 * 1024;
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
fn fetch(path: &str, limit: usize) -> Result<Vec<u8>, ()> {
    unsafe {
        let s = Handle(WinHttpOpen(
            wide("Kip updater").as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            nil(),
            nil(),
            0,
        ));
        if s.0.is_null() {
            return Err(());
        }
        WinHttpSetTimeouts(s.0, 3500, 4000, 5000, 8000);
        let c = Handle(WinHttpConnect(s.0, wide("github.com").as_ptr(), 443, 0));
        if c.0.is_null() {
            return Err(());
        }
        let r = Handle(WinHttpOpenRequest(
            c.0,
            wide("GET").as_ptr(),
            wide(path).as_ptr(),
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
        while body.len() < limit + 1 {
            let mut count = 0;
            if WinHttpReadData(r.0, buf.as_mut_ptr().cast(), 8192, &mut count) == 0 {
                return Err(());
            }
            if count == 0 {
                return if body.len() <= limit {
                    Ok(body)
                } else {
                    Err(())
                };
            }
            body.extend_from_slice(&buf[..count as usize]);
        }
        Err(())
    }
}

fn digest(data: &[u8]) -> Option<[u8; 32]> {
    unsafe {
        let mut alg = nil();
        let mut hash = [0; 32];
        if BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_SHA256_ALGORITHM, nil(), 0) != 0 {
            return None;
        }
        let ok = BCryptHash(
            alg,
            nil(),
            0,
            data.as_ptr(),
            data.len() as u32,
            hash.as_mut_ptr(),
            32,
        ) == 0;
        BCryptCloseAlgorithmProvider(alg, 0);
        ok.then_some(hash)
    }
}
fn verify(message: &[u8], signature: &[u8]) -> bool {
    let Some(hash) = digest(message) else {
        return false;
    };
    let blob = include_bytes!("release.pub");
    unsafe {
        let mut alg = nil();
        let mut key = nil();
        if BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_RSA_ALGORITHM, nil(), 0) != 0 {
            return false;
        }
        let mut ok = false;
        if BCryptImportKeyPair(
            alg,
            nil(),
            BCRYPT_RSAPUBLIC_BLOB,
            &mut key,
            blob.as_ptr(),
            blob.len() as u32,
            0,
        ) == 0
        {
            let pad = BCRYPT_PKCS1_PADDING_INFO {
                pszAlgId: BCRYPT_SHA256_ALGORITHM,
            };
            ok = BCryptVerifySignature(
                key,
                (&pad as *const BCRYPT_PKCS1_PADDING_INFO).cast(),
                hash.as_ptr(),
                32,
                signature.as_ptr(),
                signature.len() as u32,
                BCRYPT_PAD_PKCS1,
            ) == 0;
            BCryptDestroyKey(key);
        }
        BCryptCloseAlgorithmProvider(alg, 0);
        ok
    }
}
fn version(v: &str) -> Option<[u32; 3]> {
    let mut parts = v.split('.');
    let mut nums = [0; 3];
    for n in &mut nums {
        *n = parts.next()?.parse().ok()?;
    }
    parts.next().is_none().then_some(nums)
}
fn manifest(data: &[u8]) -> Option<(&str, &[u8])> {
    if !(421..=480).contains(&data.len()) {
        return None;
    }
    let (sig, msg) = data.split_at(384);
    if !verify(msg, sig) {
        return None;
    }
    let (hash, text) = msg.split_at(32);
    let v = std::str::from_utf8(text).ok()?;
    version(v)?;
    Some((v, hash))
}
fn path() -> std::path::PathBuf {
    install::data().join("Kip.pending")
}
fn unpack(data: &[u8]) -> Option<&[u8]> {
    unpack_for(data, VERSION)
}
fn unpack_for<'a>(data: &'a [u8], current: &str) -> Option<&'a [u8]> {
    let n = u16::from_le_bytes(data.get(..2)?.try_into().ok()?) as usize;
    let (v, hash) = manifest(data.get(2..n + 2)?)?;
    let exe = data.get(n + 2..)?;
    if version(v)? > version(current)?
        && exe.starts_with(b"MZ")
        && exe.len() <= MAX
        && digest(exe)? == hash
    {
        Some(exe)
    } else {
        None
    }
}
fn check(manual: bool) -> Result<i32, ()> {
    let info = fetch(&format!("{BASE}/latest/download/Kip.release"), 512)?;
    let (v, _) = manifest(&info).ok_or(())?;
    if version(v) <= version(VERSION) {
        return Ok(2);
    }
    let exe = fetch(&format!("{BASE}/download/v{v}/Kip.exe"), MAX)?;
    let mut data = (info.len() as u16).to_le_bytes().to_vec();
    data.extend(info);
    data.extend(exe);
    unpack(&data).ok_or(())?;
    if !manual && !ENABLED.load(Relaxed) {
        return Ok(0);
    }
    let tmp = path().with_extension("part");
    fs::write(&tmp, data)
        .and_then(|_| fs::rename(tmp, path()))
        .map_err(|_| ())?;
    Ok(3)
}
pub fn run(manual: bool) {
    if STATE
        .try_update(Relaxed, Relaxed, |v| (!matches!(v, 1 | 3)).then_some(1))
        .is_err()
    {
        return;
    }
    std::thread::spawn(move || {
        let state = check(manual).unwrap_or(4);
        STATE.store(state, Relaxed);
        unsafe {
            let h = FindWindowW(wide("KipSettings").as_ptr(), nil());
            if !h.is_null() {
                PostMessageW(h, WM_APP + 85, 0, 0);
            }
        }
    });
}
pub fn schedule() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(8));
        loop {
            if ENABLED.load(Relaxed) {
                run(false);
            }
            std::thread::sleep(Duration::from_secs(6 * 3600));
        }
    });
}
pub fn status() -> &'static str {
    match STATE.load(Relaxed) {
        1 => pick("Checking for updates…", "Güncellemeler denetleniyor…"),
        2 => pick("Kip is up to date", "Kip güncel"),
        3 => pick("Installs at next launch", "Sonraki açılışta kurulacak"),
        4 => pick("Check failed", "Güncelleme kontrolü başarısız"),
        _ => pick("Check for a new version", "Yeni sürümü kontrol et"),
    }
}
fn pending() -> Option<Vec<u8>> {
    let p = path();
    if fs::metadata(&p).ok()?.len() > MAX as u64 + 512 {
        return None;
    }
    let data = fs::read(p).ok()?;
    unpack(&data)?;
    Some(data)
}
pub fn before_start() -> bool {
    let Some(me) = std::env::current_exe().ok() else {
        return false;
    };
    let exe = install::target();
    let helper = exe.with_file_name("Kip-maintenance.exe");
    let arg = std::env::args().nth(1).unwrap_or_default();
    if me == helper && arg == "--finish" {
        let mut app = Command::new(&exe);
        app.env("KIP_AFTER_UPDATE", "1");
        if let Some(flag) = std::env::args()
            .nth(2)
            .filter(|s| s == "--watch" || s == "--login")
        {
            app.arg(flag);
        }
        if let Some(data) = pending() {
            let tmp = exe.with_extension("update");
            if fs::write(&tmp, unpack(&data).unwrap()).is_ok() {
                for _ in 0..50 {
                    if fs::rename(&tmp, &exe).is_ok() {
                        let _ = fs::remove_file(path());
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
        if let Err(e) = app.spawn() {
            install::problem(nil(), e);
        }
        return true;
    }
    if std::env::var_os("KIP_AFTER_UPDATE").is_some() {
        std::env::remove_var("KIP_AFTER_UPDATE");
        return false;
    }
    if me != exe
        || !matches!(arg.as_str(), "" | "--watch" | "--login")
        || unsafe { !FindWindowW(wide("KipSpotifyControlWindow").as_ptr(), nil()).is_null() }
    {
        return false;
    }
    let _ = fs::remove_file(&helper);
    if path().is_file() {
        if pending().is_none() {
            let _ = fs::remove_file(path());
            return false;
        }
        if fs::copy(&exe, &helper).is_ok() {
            return Command::new(helper)
                .arg("--finish")
                .arg(arg)
                .spawn()
                .is_ok();
        }
    }
    false
}
#[test]
fn signature_and_version() {
    let sig = include_bytes!("test.sig");
    assert!(verify(b"Kip release verification test", sig));
    assert!(!verify(b"modified", sig));
    assert!(version("0.14.0") > version("0.9.0"));
    assert!(version("1.2.3.4").is_none());
    assert!(unpack(&[0; 510]).is_none());
}
#[test]
#[ignore]
fn network_release() {
    let info = fetch(&format!("{BASE}/latest/download/Kip.release"), 512).unwrap();
    let (v, hash) = manifest(&info).unwrap();
    assert_eq!(v, VERSION);
    let mut exe = fetch(&format!("{BASE}/download/v{v}/Kip.exe"), MAX).unwrap();
    assert_eq!(digest(&exe).unwrap(), hash);
    let mut pack = (info.len() as u16).to_le_bytes().to_vec();
    pack.extend_from_slice(&info);
    pack.extend_from_slice(&exe);
    assert_eq!(unpack_for(&pack, "0.13.1").unwrap().len(), exe.len());
    assert!(unpack(&pack).is_none());
    *pack.last_mut().unwrap() ^= 1;
    assert!(unpack_for(&pack, "0.13.1").is_none());
    exe[0] ^= 1;
    assert_ne!(digest(&exe).unwrap(), hash);
}
