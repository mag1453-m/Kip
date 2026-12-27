use super::*;
use windows::core::VARIANT;
use windows::Win32::{
    System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
    UI::Accessibility::*,
};
static SENDER: OnceLock<mpsc::Sender<(String, String)>> = OnceLock::new();
static CACHE: Mutex<Option<(String, String, String)>> = Mutex::new(None);
unsafe extern "system" fn find(h: HWND, param: LPARAM) -> BOOL {
    if GetWindowTextLengthW(h) == 0 {
        return 1;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if p.is_null() {
        return 1;
    }
    let mut path = [0u16; 1024];
    let mut len = 1024;
    let ok = QueryFullProcessImageNameW(p, 0, path.as_mut_ptr(), &mut len) != 0;
    CloseHandle(p);
    if ok
        && String::from_utf16_lossy(&path[..len as usize])
            .to_ascii_lowercase()
            .ends_with("\\spotify.exe")
    {
        (*(param as *mut Vec<HWND>)).push(h);
    }
    1
}
fn extract(name: &str, title: &str, lead: &str) -> Option<String> {
    let names = if let Some(v) = name.strip_prefix(title).and_then(|s| s.strip_prefix(" • ")) {
        v
    } else if let Some(v) = name
        .strip_prefix("Şu anda çalan: ")
        .and_then(|s| s.strip_suffix(title))
        .and_then(|s| s.strip_suffix(" tarafından "))
    {
        v
    } else if let Some(v) = name
        .strip_prefix("Now playing: ")
        .and_then(|s| s.strip_prefix(title))
        .and_then(|s| s.strip_prefix(" by "))
    {
        v
    } else {
        return None;
    };
    let names = names.trim();
    if names == lead
        || names
            .split([',', ';'])
            .any(|a| a.trim().eq_ignore_ascii_case(lead))
        || names.starts_with(&format!("{lead} & "))
    {
        Some(names.into())
    } else {
        None
    }
}
unsafe fn lookup(
    ui: &IUIAutomation,
    title: &str,
    lead: &str,
) -> windows::core::Result<Option<String>> {
    let doc = ui.CreatePropertyCondition(
        UIA_ControlTypePropertyId,
        &VARIANT::from(UIA_DocumentControlTypeId.0),
    )?;
    let mut windows: Vec<HWND> = Vec::new();
    EnumWindows(Some(find), &mut windows as *mut _ as isize);
    for h in windows {
        let Ok(root) = ui.ElementFromHandle(windows::Win32::Foundation::HWND(h)) else {
            continue;
        };
        let Ok(web) = root.FindFirst(TreeScope_Descendants, &doc) else {
            continue;
        };
        if let Ok(name) = web.CurrentName() {
            if let Some(a) = extract(&name.to_string(), title, lead) {
                if a != lead {
                    return Ok(Some(a));
                }
            }
        }
        let group = ui.CreatePropertyCondition(
            UIA_ControlTypePropertyId,
            &VARIANT::from(UIA_GroupControlTypeId.0),
        )?;
        if let Ok(groups) = web.FindAll(TreeScope_Descendants, &group) {
            for i in 0..groups.Length()?.min(80) {
                if let Ok(name) = groups.GetElement(i).and_then(|g| g.CurrentName()) {
                    if let Some(a) = extract(&name.to_string(), title, lead) {
                        if a != lead {
                            return Ok(Some(a));
                        }
                    }
                }
            }
        }
    }
    Ok(None)
}
pub fn get(title: &str, lead: &str) -> String {
    if title.is_empty() || lead.is_empty() {
        return String::new();
    }
    let tx = SENDER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(String, String)>();
        std::thread::spawn(move || {
            unsafe {
                let _ = windows::Win32::System::WinRT::RoInitialize(
                    windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
                );
            }
            let mut ui: Option<IUIAutomation> = None;
            let mut pending = None;
            'next: while let Some((t, a)) = pending.take().or_else(|| rx.recv().ok()) {
                // Most tracks have one artist. Stop walking Spotify's UI tree after a while.
                for wait in [0, 350, 950, 2400, 5000, 10000, 10000] {
                    if wait > 0 {
                        if let Ok(track) = rx.recv_timeout(Duration::from_millis(wait)) {
                            pending = Some(track);
                            continue 'next;
                        }
                    }
                    if !CACHE
                        .lock()
                        .unwrap()
                        .as_ref()
                        .is_some_and(|v| v.0 == t && v.1 == a)
                    {
                        break;
                    }
                    if ui.is_none() {
                        ui = unsafe {
                            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()
                        };
                    }
                    let Some(client) = ui.as_ref() else { continue };
                    let info = unsafe { lookup(client, &t, &a) };
                    if info.is_err() {
                        ui = None;
                        continue;
                    }
                    if let Ok(Some(result)) = info {
                        let mut c = CACHE.lock().unwrap();
                        if let Some(v) = c.as_mut() {
                            if v.0 == t && v.1 == a {
                                v.2 = result;
                                if let Some(tx) = CREDITS_REFRESH.get() {
                                    let _ = tx.try_send(1);
                                }
                            }
                        }
                        break;
                    }
                }
            }
        });
        tx
    });
    let mut c = CACHE.lock().unwrap();
    if let Some((t, a, s)) = c.as_ref() {
        if title == t && lead == a {
            return s.clone();
        }
    }
    *c = Some((title.into(), lead.into(), String::new()));
    let _ = tx.send((title.into(), lead.into()));
    String::new()
}
#[test]
fn duet() {
    assert_eq!(
        extract("WAVES • Motive, Murda", "WAVES", "Motive").as_deref(),
        Some("Motive, Murda")
    );
    assert_eq!(
        extract("Song • A, B, C", "Song", "A").as_deref(),
        Some("A, B, C")
    );
    assert_eq!(extract("Song • Different, Guest", "Song", "A"), None);
    assert_eq!(extract("Song • A, B", "Song", "A").as_deref(), Some("A, B"));
    assert_eq!(
        extract("Şu anda çalan: A, B tarafından Song", "Song", "A").as_deref(),
        Some("A, B")
    );
    assert_eq!(
        extract("SURF • Murda, Motive", "SURF", "Murda").as_deref(),
        Some("Murda, Motive")
    );
    assert_eq!(extract("Other • A, B", "Song", "A"), None);
}
