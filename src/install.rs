use super::*;
use lang::pick;
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};
use windows::{
    core::{Interface, PCWSTR},
    Win32::{
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
            COINIT_APARTMENTTHREADED,
        },
        UI::Shell::{IShellLinkW, ShellLink},
    },
};
use windows_sys::Win32::System::{Diagnostics::ToolHelp::*, RemoteDesktop::ProcessIdToSessionId};
pub static LOGIN: AtomicBool = AtomicBool::new(false);
pub fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
        .join("Programs")
        .join("Kip")
}
pub fn target() -> PathBuf {
    home().join("Kip.exe")
}
pub fn data() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("Kip")
}
fn shell_dir(id: u32) -> io::Result<PathBuf> {
    let mut buf = [0u16; 260];
    if unsafe { SHGetFolderPathW(nil(), id as i32, nil(), 0, buf.as_mut_ptr()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(PathBuf::from(String::from_utf16_lossy(
        &buf[..buf.iter().position(|v| *v == 0).unwrap_or(260)],
    )))
}
fn make_link(path: &Path, exe: &Path, args: &str) -> io::Result<()> {
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let result = (|| -> windows::core::Result<()> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(PCWSTR(wide(&exe.to_string_lossy()).as_ptr()))?;
            link.SetWorkingDirectory(PCWSTR(
                wide(&exe.parent().unwrap().to_string_lossy()).as_ptr(),
            ))?;
            link.SetArguments(PCWSTR(wide(args).as_ptr()))?;
            let file: IPersistFile = link.cast()?;
            file.Save(PCWSTR(wide(&path.to_string_lossy()).as_ptr()), true)
        })();
        if init.is_ok() {
            CoUninitialize()
        }
        result.map_err(io::Error::other)
    }
}
pub fn startup_arg(spotify: bool, login: bool) -> Option<&'static str> {
    if spotify {
        Some("--watch")
    } else if login {
        Some("--login")
    } else {
        None
    }
}
fn set_link(at: &Path, exe: &Path, mode: Option<&str>) -> io::Result<()> {
    match mode {
        Some(arg) => make_link(at, exe, arg),
        None if at.exists() => fs::remove_file(at),
        None => Ok(()),
    }
}
pub fn startup() -> io::Result<()> {
    let dir = shell_dir(CSIDL_STARTUP)?;
    fs::create_dir_all(&dir)?;
    set_link(
        &dir.join("Kip Player.lnk"),
        &target(),
        startup_arg(prefs::START.load(Relaxed), LOGIN.load(Relaxed)),
    )
}
pub fn problem(h: HWND, e: impl std::fmt::Display) {
    unsafe {
        MessageBoxW(
            h,
            wide(&format!(
                "{}\n\n{e}",
                pick(
                    "Could not save the changes.",
                    "Değişiklikler kaydedilemedi."
                )
            ))
            .as_ptr(),
            wide("Kip").as_ptr(),
            MB_ICONERROR | MB_OK,
        );
    }
}
pub fn install_at(
    source: &Path,
    exe: &Path,
    ini: &Path,
    menu: &Path,
    login: &Path,
) -> io::Result<()> {
    fs::create_dir_all(exe.parent().unwrap())?;
    fs::create_dir_all(menu.parent().unwrap())?;
    if prefs::START.load(Relaxed) || LOGIN.load(Relaxed) {
        fs::create_dir_all(login.parent().unwrap())?;
    }
    fs::create_dir_all(ini.parent().unwrap())?;
    if source != exe {
        replace_binary(source, exe)?;
    }
    make_link(menu, exe, "")?;
    set_link(
        login,
        exe,
        startup_arg(prefs::START.load(Relaxed), LOGIN.load(Relaxed)),
    )?;
    fs::write(ini, config_text())?;
    Ok(())
}
pub fn commit() -> io::Result<()> {
    let source = std::env::current_exe()?;
    let exe = target();
    install_at(
        &source,
        &exe,
        &config(),
        &shell_dir(CSIDL_PROGRAMS)?.join("Kip.lnk"),
        &shell_dir(CSIDL_STARTUP)?.join("Kip Player.lnk"),
    )?;
    if source != exe {
        Command::new(exe).spawn()?;
    }
    Ok(())
}
fn spotify_running() -> Option<bool> {
    unsafe {
        let mut sid = 0;
        if ProcessIdToSessionId(GetCurrentProcessId(), &mut sid) == 0 {
            return None;
        }
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut e: PROCESSENTRY32W = zeroed();
        e.dwSize = std::mem::size_of_val(&e) as u32;
        let mut more = Process32FirstW(snap, &mut e);
        let mut found = false;
        while more != 0 {
            if e.szExeFile[11] == 0
                && e.szExeFile[..11]
                    .iter()
                    .zip(b"spotify.exe")
                    .all(|(a, b)| *a <= 127 && (*a as u8).to_ascii_lowercase() == *b)
            {
                let mut other = 0;
                if ProcessIdToSessionId(e.th32ProcessID, &mut other) != 0 && other == sid {
                    found = true;
                    break;
                }
            }
            more = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
        Some(found)
    }
}
pub fn monitor(h: HWND) {
    static SEEN: AtomicBool = AtomicBool::new(false);
    static MISSED: AtomicI32 = AtomicI32::new(0);
    match if web::present() {
        Some(true)
    } else {
        spotify_running()
    } {
        Some(true) => {
            SEEN.store(true, Relaxed);
            MISSED.store(0, Relaxed);
        }
        Some(false) if SEEN.load(Relaxed) && MISSED.fetch_add(1, Relaxed) >= 2 => {
            SEEN.store(false, Relaxed);
            if prefs::EXIT.load(Relaxed) {
                unsafe {
                    PostMessageW(h, WM_APP + 60, 0, 0);
                }
            }
        }
        _ => (),
    }
}
pub fn wait_again() {
    if prefs::START.load(Relaxed) {
        let _ = Command::new(target()).arg("--watch").spawn();
    }
}
pub fn wait_spotify() -> bool {
    // Wait in the same binary until Spotify opens. A manual launch takes over.
    let name = wide("KipSpotifyControlWindow");
    std::thread::sleep(Duration::from_millis(350));
    loop {
        if unsafe { !FindWindowW(name.as_ptr(), nil()).is_null() } {
            return false;
        }
        if spotify_running() == Some(true) || web::opened() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}
pub fn load(s: &str) {
    prefs::load(s);
    let mut lines = s.lines();
    if let Some(n @ (220 | 280 | 340 | 400)) = lines.next().and_then(|s| s.parse().ok()) {
        SIZE.store(n, Relaxed);
    }
    ART.store(lines.next() != Some("false"), Relaxed);
    EXPAND.store(lines.next() != Some("false"), Relaxed);
}
// Stage into a newly created sibling. Never truncate an existing staging path.
pub fn replace_file(dst: &Path, bytes: &[u8], retries: u32) -> io::Result<()> {
    use std::io::Write;
    use std::os::windows::fs::OpenOptionsExt;
    let temp = dst.with_extension(format!(
        "{}.{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut out = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .share_mode(0)
        .open(&temp)?;
    let written = out.write_all(bytes).and_then(|_| out.sync_all());
    drop(out);
    let result = written.and_then(|_| {
        for i in 0..=retries {
            match fs::rename(&temp, dst) {
                Err(e) if i < retries && matches!(e.raw_os_error(), Some(5 | 32)) => {
                    std::thread::sleep(Duration::from_millis(100))
                }
                other => return other,
            }
        }
        unreachable!()
    });
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}
pub fn replace_binary(source: &Path, exe: &Path) -> io::Result<()> {
    replace_file(exe, &fs::read(source)?, 0)
}
// A "--watch" process keeps Kip.exe locked but has no tray icon to exit from.
// Windows allows renaming a running image, so move it aside first.
fn replace_waiting(source: &Path, exe: &Path) -> io::Result<()> {
    match replace_binary(source, exe) {
        Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) => {
            let old = exe.with_extension("old");
            let _ = fs::remove_file(&old);
            fs::rename(exe, &old)?;
            replace_binary(source, exe).inspect_err(|_| {
                let _ = fs::rename(&old, exe);
            })
        }
        other => other,
    }
}
fn replace_installed(source: &Path, exe: &Path) -> io::Result<()> {
    // With the player open the new build would only bring the old one forward.
    if unsafe { FindWindowW(wide("KipSpotifyControlWindow").as_ptr(), nil()) }.is_null() {
        replace_waiting(source, exe)
    } else {
        replace_binary(source, exe)
    }
}
#[test]
fn replaces_a_running_binary() {
    let dir = std::env::temp_dir().join(format!("Kip-running-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("Kip.exe");
    let source = dir.join("incoming");
    let ping = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/ping.exe");
    fs::copy(ping, &exe).unwrap();
    fs::write(&source, b"new").unwrap();
    let mut child = Command::new(&exe)
        .args(["-n", "30", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let result = replace_waiting(&source, &exe);
    let found = fs::read(&exe).unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    fs::remove_dir_all(dir).unwrap();
    result.unwrap();
    assert_eq!(found, b"new");
}
#[test]
fn replace_only_binary() {
    let dir = std::env::temp_dir().join(format!("Kip-replace-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let old = dir.join("Kip.exe");
    let source = dir.join("incoming");
    let cfg = dir.join("Kip.ini");
    fs::write(&old, b"old").unwrap();
    fs::write(&cfg, b"settings").unwrap();
    fs::write(&source, b"new").unwrap();
    replace_binary(&source, &old).unwrap();
    assert_eq!(fs::read(&old).unwrap(), b"new");
    assert_eq!(fs::read(&cfg).unwrap(), b"settings");
    for file in [old, source, cfg] {
        fs::remove_file(file).unwrap();
    }
    fs::remove_dir(dir).unwrap();
}
// The installed build records its version so an older download never offers to replace it.
fn newer_installed(ini: &str, current: &str) -> bool {
    ini.lines()
        .find_map(|l| l.strip_prefix("version="))
        .and_then(updates::version)
        .is_some_and(|v| Some(v) > updates::version(current))
}
#[test]
fn older_copy_does_not_replace_newer_install() {
    assert!(newer_installed("280\ntrue\ntrue\nversion=0.15.0", "0.14.0"));
    assert!(newer_installed("version=0.14.10", "0.14.9"));
    assert!(!newer_installed("version=0.14.0", "0.14.0"));
    assert!(!newer_installed("version=0.13.0", "0.14.0"));
    assert!(!newer_installed("280\ntrue\ntrue", "0.14.0"));
    assert!(!newer_installed("version=abc", "0.14.0"));
}
pub unsafe fn ready() -> bool {
    let exe = target();
    let Ok(me) = std::env::current_exe() else {
        return false;
    };
    let arg = std::env::args_os().nth(1).unwrap_or_default();
    if let Ok(s) = fs::read_to_string(config()) {
        if exe.is_file() && me != exe {
            load(&s);
            if arg.is_empty()
                && !newer_installed(&s, env!("CARGO_PKG_VERSION"))
                && fs::read(&me).ok() != fs::read(&exe).ok()
            {
                let title = wide(concat!("Kip ", env!("CARGO_PKG_VERSION")));
                let question = wide(pick(
                    "Replace the installed Kip with this version? Your settings will be preserved.",
                    "Kurulu Kip bu sürümle değiştirilsin mi? Ayarların korunacak.",
                ));
                match MessageBoxW(
                    nil(),
                    question.as_ptr(),
                    title.as_ptr(),
                    MB_YESNOCANCEL | MB_ICONQUESTION,
                ) {
                    IDYES => loop {
                        match replace_installed(&me, &exe) {
                            Ok(()) => break,
                            Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) => {
                                let msg=wide(pick("Exit Kip from the system tray, then choose Retry.","Saatin yanındaki Kip simgesine sağ tıklayıp Çıkış’ı seç. Ardından Yeniden Dene’ye bas."));
                                if MessageBoxW(
                                    nil(),
                                    msg.as_ptr(),
                                    title.as_ptr(),
                                    MB_RETRYCANCEL | MB_ICONWARNING,
                                ) != IDRETRY
                                {
                                    return false;
                                }
                            }
                            Err(e) => {
                                problem(nil(), e);
                                return false;
                            }
                        }
                    },
                    IDNO => (),
                    _ => return false,
                }
            }
            if let Err(e) = Command::new(exe).spawn() {
                problem(nil(), e);
            }
            return false;
        }
        load(&s);
        if me == exe {
            if arg == "--setup" {
                if !settings::wizard::show() {
                    load(&s);
                }
                return true;
            }
            if arg == "--watch" {
                return prefs::START.load(Relaxed)
                    && std::thread::spawn(|| {
                        unsafe {
                            let _ = windows::Win32::System::WinRT::RoInitialize(
                                windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
                            );
                        }
                        wait_spotify()
                    })
                    .join()
                    .unwrap_or(false);
            }
            if arg == "--login" {
                return LOGIN.load(Relaxed);
            }
            return true;
        }
    } else {
        lang::TR.store(true, Relaxed);
        prefs::ISLAND.store(true, Relaxed);
        SIZE.store(220, Relaxed);
        prefs::START.store(false, Relaxed);
        prefs::EXIT.store(false, Relaxed);
    }
    if arg == "--watch" || arg == "--login" {
        return false;
    }
    settings::wizard::show() && me == exe
}
#[test]
fn modes() {
    assert_eq!(startup_arg(false, false), None);
    assert_eq!(startup_arg(false, true), Some("--login"));
    assert_eq!(startup_arg(true, false), Some("--watch"));
}
#[test]
#[ignore]
fn sandbox_install() {
    let base = std::env::temp_dir().join(format!(
        "Kip-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let me = std::env::current_exe().unwrap();
    let exe = base.join("Program Files/Kip.exe");
    let ini = base.join("Veri/Kip.ini");
    let menu = base.join("Kip.lnk");
    let login = base.join("Başlangıç.lnk");
    install_at(&me, &exe, &ini, &menu, &login).unwrap();
    assert_eq!(
        fs::metadata(&me).unwrap().len(),
        fs::metadata(&exe).unwrap().len()
    );
    assert!(fs::read_to_string(&ini).unwrap().contains("duck=false"));
    assert!(menu.is_file());
    set_link(&login, &exe, Some("--watch")).unwrap();
    assert!(login.is_file());
    set_link(&login, &exe, Some("--login")).unwrap();
    set_link(&login, &exe, None).unwrap();
    assert!(!login.exists());
    fs::remove_dir_all(&base).unwrap();
}
