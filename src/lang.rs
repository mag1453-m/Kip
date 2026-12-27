use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
pub static TR: AtomicBool = AtomicBool::new(false);
pub fn pick<'a>(en: &'a str, tr: &'a str) -> &'a str {
    if TR.load(Relaxed) {
        tr
    } else {
        en
    }
}
pub fn metadata<'a>(title: &'a str, artist: &'a str, empty: bool) -> (&'a str, &'a str) {
    if !empty || !TR.load(Relaxed) {
        return (title, artist);
    }
    match title {
        "Open Spotify" => ("Spotify’ı aç", "Başlamak için bir şarkı çal"),
        "Connecting" => ("Bağlanıyor…", "Windows medya denetimleri"),
        _ => (title, artist),
    }
}
#[test]
fn switch() {
    TR.store(true, Relaxed);
    assert_eq!(pick("Player", "Oynatıcı"), "Oynatıcı");
    assert_eq!(
        metadata("Connecting", "Test", false),
        ("Connecting", "Test")
    );
    TR.store(false, Relaxed);
    assert_eq!(pick("Player", "Oynatıcı"), "Player");
}
