use super::*;
use std::sync::atomic::AtomicUsize;
use windows::core::VARIANT;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionMediaProperties as Properties,
};
use windows::Win32::{
    System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
    UI::Accessibility::*,
};
pub static ENABLED: AtomicBool = AtomicBool::new(true);
static WINDOW: AtomicUsize = AtomicUsize::new(0);
static VISIBLE_TAB: AtomicUsize = AtomicUsize::new(0);
static SOURCE: Mutex<Option<Target>> = Mutex::new(None);
#[derive(Clone)]
pub struct Target {
    pub session: Session,
    id: String,
    title: String,
    artist: String,
    hwnd: usize,
}
pub fn current() -> Option<Target> {
    SOURCE.lock().unwrap().clone()
}
pub fn active() -> bool {
    WINDOW.load(Relaxed) != 0
}
pub fn handle() -> HWND {
    WINDOW.load(Relaxed) as HWND
}
pub fn front(h: HWND) -> bool {
    !h.is_null() && VISIBLE_TAB.load(Relaxed) == h as usize
}
pub fn disconnected() {
    VISIBLE_TAB.store(0, Relaxed);
    bind(None);
}
pub fn present() -> bool {
    ENABLED.load(Relaxed) && (active() || VISIBLE_TAB.load(Relaxed) != 0)
}
pub fn bind(target: Option<Target>) {
    WINDOW.store(target.as_ref().map_or(0, |t| t.hwnd), Relaxed);
    *SOURCE.lock().unwrap() = target;
}
fn desktop(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    matches!(id.as_str(), "spotify" | "spotify.exe" | "spotify.spotify")
        || id.starts_with("spotifyab.spotifymusic_")
        || id.ends_with("\\spotify.exe")
}
fn origin(url: &str) -> bool {
    let u = url.trim().to_ascii_lowercase();
    let u = u.strip_prefix("https://").unwrap_or(&u);
    u.split(['/', '?', '#']).next() == Some("open.spotify.com")
}
fn matches_song(caption: &str, title: &str, artist: &str) -> bool {
    if title.trim().is_empty() || artist.trim().is_empty() {
        return false;
    }
    let caption = caption.to_lowercase();
    let lead = artist
        .split([',', ';'])
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    !lead.is_empty() && caption.contains(&title.to_lowercase()) && caption.contains(&lead)
}
fn family(s: &str) -> Option<&'static str> {
    let s = s.to_lowercase();
    for (name, list) in [
        ("edge", &["msedge", "microsoftedge", "microsoft.edge"][..]),
        ("brave", &["brave"][..]),
        ("opera", &["opera"][..]),
        ("vivaldi", &["vivaldi"][..]),
        ("firefox", &["firefox", "308046b0af4a39cb"][..]),
        ("chrome", &["chrome", "chromium"][..]),
        ("zen", &["zen.exe", "zenbrowser"][..]),
        ("yandex", &["yandex"][..]),
    ] {
        if list.iter().any(|n| s.contains(n)) {
            return Some(name);
        }
    }
    None
}
fn compatible(id: &str, process: &str) -> bool {
    match (family(id), family(process)) {
        (Some(a), Some(b)) => a == b,
        (None, _) if id.to_ascii_lowercase().ends_with(".exe") => id
            .rsplit('\\')
            .next()
            .is_some_and(|v| v.eq_ignore_ascii_case(process)),
        _ => true,
    }
}
struct Browser {
    hwnd: usize,
    exe: String,
    caption: String,
}
unsafe extern "system" fn collect(h: HWND, p: LPARAM) -> BOOL {
    if IsWindowVisible(h) == 0 {
        return 1;
    }
    let mut cls = [0u16; 90];
    let n = GetClassNameW(h, cls.as_mut_ptr(), 90);
    let class = String::from_utf16_lossy(&cls[..n as usize]);
    if !matches!(
        class.as_str(),
        "Chrome_WidgetWin_1"
            | "MozillaWindowClass"
            | "OperaWindowClass"
            | "Chrome_WidgetWin_0"
            | "ApplicationFrameWindow"
    ) {
        return 1;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    let path = audio::process(pid);
    let exe = path.rsplit('\\').next().unwrap_or("");
    if exe.is_empty()
        || matches!(
            exe,
            "spotify.exe"
                | "discord.exe"
                | "code.exe"
                | "codex.exe"
                | "slack.exe"
                | "teams.exe"
                | "ms-teams.exe"
        )
    {
        return 1;
    }
    let mut name = [0u16; 768];
    let n = GetWindowTextW(h, name.as_mut_ptr(), 768);
    if n > 0 {
        (*(p as *mut Vec<Browser>)).push(Browser {
            hwnd: h as usize,
            exe: exe.into(),
            caption: String::from_utf16_lossy(&name[..n as usize]),
        });
    }
    1
}
fn browsers() -> Vec<Browser> {
    let mut windows = Vec::<Browser>::new();
    unsafe {
        EnumWindows(Some(collect), &mut windows as *mut _ as isize);
    }
    windows
}
thread_local! {
 static UI:Option<IUIAutomation>=unsafe{CoCreateInstance(&CUIAutomation,None,CLSCTX_INPROC_SERVER).ok()};
}
unsafe fn by_type(
    ui: &IUIAutomation,
    ty: UIA_CONTROLTYPE_ID,
) -> windows::core::Result<IUIAutomationCondition> {
    ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(ty.0))
}
unsafe fn spotify_page(
    ui: &IUIAutomation,
    b: &Browser,
) -> windows::core::Result<Option<IUIAutomationElement>> {
    let root = ui.ElementFromHandle(windows::Win32::Foundation::HWND(b.hwnd as HWND))?;
    let doc = root.FindFirst(
        TreeScope_Descendants,
        &by_type(ui, UIA_DocumentControlTypeId)?,
    )?;
    let url = doc
        .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
        .and_then(|v| v.CurrentValue())
        .or_else(|_| {
            doc.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
                UIA_LegacyIAccessiblePatternId,
            )?
            .CurrentValue()
        })?;
    if origin(&url.to_string()) {
        Ok(Some(doc))
    } else {
        Ok(None)
    }
}
fn page(b: &Browser) -> Option<IUIAutomationElement> {
    UI.with(|ui| unsafe { spotify_page(ui.as_ref()?, b).ok().flatten() })
}
fn playing_in_page(doc: &IUIAutomationElement, title: &str, artist: &str) -> bool {
    if unsafe { doc.CurrentName() }.is_ok_and(|n| matches_song(&n.to_string(), title, artist)) {
        return true;
    }
    UI.with(|ui| unsafe {
        let Some(ui) = ui else { return false };
        let Ok(cond) = by_type(ui, UIA_GroupControlTypeId) else {
            return false;
        };
        let Ok(groups) = doc.FindAll(TreeScope_Descendants, &cond) else {
            return false;
        };
        (0..groups.Length().unwrap_or(0).min(100)).any(|i| {
            groups
                .GetElement(i)
                .and_then(|g| g.CurrentName())
                .is_ok_and(|n| matches_song(&n.to_string(), title, artist))
        })
    })
}
fn tab(b: &Browser, title: &str, artist: &str, select: bool) -> bool {
    UI.with(|ui| unsafe {
        let Some(ui) = ui else { return false };
        let Ok(root) = ui.ElementFromHandle(windows::Win32::Foundation::HWND(b.hwnd as HWND))
        else {
            return false;
        };
        let Ok(cond) = by_type(ui, UIA_TabItemControlTypeId) else {
            return false;
        };
        let Ok(tabs) = root.FindAll(TreeScope_Descendants, &cond) else {
            return false;
        };
        for i in 0..tabs.Length().unwrap_or(0).min(120) {
            let Ok(item) = tabs.GetElement(i) else {
                continue;
            };
            let Ok(n) = item.CurrentName() else { continue };
            let caption = n.to_string();
            if !matches_song(&caption, title, artist)
                || !(caption.contains(" • ") || caption.to_lowercase().contains("spotify"))
            {
                continue;
            }
            if select {
                let Ok(pat) = item.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(
                    UIA_SelectionItemPatternId,
                ) else {
                    return false;
                };
                return pat.Select().is_ok();
            }
            return true;
        }
        false
    })
}
pub fn focus() -> bool {
    if current().is_none() && present() {
        let h = VISIBLE_TAB.load(Relaxed) as HWND;
        unsafe {
            if IsWindow(h) != 0 {
                if IsIconic(h) != 0 {
                    ShowWindowAsync(h, SW_RESTORE);
                }
                SetForegroundWindow(h);
                return true;
            }
        }
    }
    let Some(t) = current().filter(|t| t.hwnd != 0) else {
        return false;
    };
    let Some(b) = browsers().into_iter().find(|b| b.hwnd == t.hwnd) else {
        return false;
    };
    unsafe {
        let h = b.hwnd as HWND;
        if IsIconic(h) != 0 {
            ShowWindowAsync(h, SW_RESTORE);
        }
        SetForegroundWindow(h);
    }
    if !front(b.hwnd as HWND) {
        std::thread::spawn(move || {
            unsafe {
                let _ = windows::Win32::System::WinRT::RoInitialize(
                    windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
                );
            };
            tab(&b, &t.title, &t.artist, true);
        });
    }
    true
}
fn candidate(b: &Browser) -> bool {
    b.caption.to_lowercase().contains("spotify") || b.caption.contains(" • ")
}
pub fn opened() -> bool {
    ENABLED.load(Relaxed) && browsers().iter().any(|b| candidate(b) && page(b).is_some())
}
fn rank(playing: bool, is_current: bool, previous: bool, desktop: bool) -> u8 {
    8 * playing as u8 + 4 * is_current as u8 + 2 * previous as u8 + desktop as u8
}
impl Target {
    pub fn matches_track(&self, key: &str) -> bool {
        format!("{} / {}", self.title, self.artist) == key
    }
    pub fn still_same(&self) -> bool {
        self.session
            .TryGetMediaPropertiesAsync()
            .and_then(|op| op.get())
            .is_ok_and(|p| {
                p.Title().is_ok_and(|v| v.to_string() == self.title)
                    && p.Artist().is_ok_and(|v| v.to_string() == self.artist)
            })
    }
    pub fn web(&self) -> bool {
        self.hwnd != 0
    }
    pub fn valid(&self) -> bool {
        if !self.web() {
            return desktop(&self.id);
        }
        if !ENABLED.load(Relaxed) || !unsafe { IsWindow(self.hwnd as HWND) != 0 } {
            return false;
        }
        let Ok(p) = self
            .session
            .TryGetMediaPropertiesAsync()
            .and_then(|op| op.get())
        else {
            return false;
        };
        self.session
            .SourceAppUserModelId()
            .is_ok_and(|id| id.to_string() == self.id)
            && p.Title().is_ok_and(|v| v.to_string() == self.title)
            && p.Artist().is_ok_and(|v| v.to_string() == self.artist)
    }
}
pub fn choose(manager: &Manager) -> windows::core::Result<Option<(Target, Properties)>> {
    let list = manager.GetSessions()?;
    let primary = manager
        .GetCurrentSession()
        .and_then(|s| s.SourceAppUserModelId())
        .unwrap_or_default()
        .to_string();
    let before = current();
    let enabled = ENABLED.load(Relaxed);
    let windows = if enabled { browsers() } else { vec![] };
    let mut visible = 0;
    let mut best = None;
    let mut score = 0;
    for i in 0..list.Size()? {
        let Ok(session) = list.GetAt(i) else { continue };
        let Ok(source) = session.SourceAppUserModelId() else {
            continue;
        };
        let id = source.to_string();
        let native = desktop(&id);
        if !native && windows.is_empty() {
            continue;
        }
        let Ok(p) = session.TryGetMediaPropertiesAsync().and_then(|op| op.get()) else {
            continue;
        };
        let title = p.Title().unwrap_or_default().to_string();
        let artist = p.Artist().unwrap_or_default().to_string();
        let playing = session
            .GetPlaybackInfo()
            .and_then(|i| i.PlaybackStatus())
            .is_ok_and(|v| v == Status::Playing);
        let mut hwnd = 0;
        if !native {
            if title.is_empty() || artist.is_empty() {
                continue;
            }
            for b in &windows {
                if !compatible(&id, &b.exe) {
                    continue;
                }
                let same = before
                    .as_ref()
                    .is_some_and(|old| old.hwnd == b.hwnd && old.id == id);
                let song = matches_song(&b.caption, &title, &artist);
                if song || candidate(b) {
                    if let Some(doc) = page(b) {
                        visible = b.hwnd;
                        if song
                            || playing_in_page(&doc, &title, &artist)
                            || (!playing
                                && same
                                && before
                                    .as_ref()
                                    .is_some_and(|t| t.title == title && t.artist == artist))
                        {
                            hwnd = b.hwnd;
                            break;
                        }
                    }
                }
                // Keep a previously verified browser only while its Spotify tab matches.
                if same && tab(b, &title, &artist, false) {
                    hwnd = b.hwnd;
                    break;
                }
            }
            if hwnd == 0 {
                continue;
            }
        }
        let n = rank(
            playing,
            id == primary,
            before.as_ref().is_some_and(|v| v.id == id),
            native,
        );
        if best.is_none() || n > score {
            score = n;
            best = Some((
                Target {
                    session,
                    id,
                    title,
                    artist,
                    hwnd,
                },
                p,
            ));
        }
    }
    if visible == 0 && best.is_none() {
        if let Some(b) = windows.iter().find(|b| candidate(b) && page(b).is_some()) {
            visible = b.hwnd;
        }
    }
    VISIBLE_TAB.store(visible, Relaxed);
    Ok(best)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore]
    fn media_probe() {
        unsafe {
            let _ = windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
            );
        }
        println!("Spotify page verified={}", opened());
        let m = Manager::RequestAsync().unwrap().get().unwrap();
        if let Some((t, _)) = choose(&m).unwrap() {
            println!("Media probe: web={} valid={}", t.web(), t.valid());
            assert!(t.valid());
        } else {
            println!("No Spotify session");
        }
    }
    #[test]
    fn hosts() {
        assert!(origin("https://open.spotify.com/intl-tr/track/1"));
        assert!(!origin("https://open.spotify.com.example.org/"));
        assert!(!origin("https://example.org/open.spotify.com"));
        assert!(!origin("https://open.spotify.com@youtube.com"));
        assert!(!desktop("NotSpotify.exe"));
        assert!(desktop("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"));
    }
    #[test]
    fn routing() {
        assert!(rank(true, false, false, false) > rank(false, true, true, true));
        assert!(rank(true, true, false, false) > rank(true, false, true, true));
        assert!(!compatible("chrome.exe", "firefox.exe"));
        assert!(!compatible("vlc.exe", "chrome.exe"));
        assert!(compatible("brave.exe", "brave.exe"));
        assert!(matches_song(
            "Test • Example, Duet - Opera",
            "Test",
            "Example"
        ));
        assert!(!matches_song("Video - YouTube", "Test", "Example"));
    }
}
