use super::*;
use std::time::{Duration, Instant};
use windows::{
    core::Interface,
    Win32::{
        Media::Audio::{Endpoints::IAudioMeterInformation, *},
        System::Com::*,
    },
};
pub static DUCK: AtomicBool = AtomicBool::new(false);
pub static LIVE: AtomicBool = AtomicBool::new(true);
pub static WHEEL: AtomicBool = AtomicBool::new(true);
pub static BARS: [AtomicI32; 6] = [const { AtomicI32::new(0) }; 6];
pub static NOTICE: AtomicI32 = AtomicI32::new(-1);
static TX_AUDIO: OnceLock<mpsc::Sender<i32>> = OnceLock::new();
static THREAD: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);
pub fn start(h: HWND) {
    let (tx, rx) = mpsc::channel();
    let _ = TX_AUDIO.set(tx);
    let hwnd = h as usize;
    *THREAD.lock().unwrap() = Some(std::thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() {
            run(hwnd as HWND, rx);
            CoUninitialize();
        }
    }));
}
pub fn stop() {
    if let Some(tx) = TX_AUDIO.get() {
        let _ = tx.send(0);
    }
    if let Some(j) = THREAD.lock().unwrap().take() {
        let _ = j.join();
    }
}
pub fn adjust(delta: i32) {
    if web::active() {
        NOTICE.store(-3, Relaxed);
        unsafe {
            PostMessageW(prefs::player(), WM_APP + 73, 0, 0);
        }
        return;
    }
    if delta != 0 {
        if let Some(tx) = TX_AUDIO.get() {
            let _ = tx.send(delta);
        }
    }
}
pub fn level() -> Option<i32> {
    Some(NOTICE.load(Relaxed)).filter(|v| *v >= 0)
}
pub fn notice() -> Option<String> {
    match NOTICE.load(Relaxed) {
        -1 => None,
        -3 => Some(lang::pick("Use browser volume", "Tarayıcıdan ayarla").into()),
        -2 => Some(lang::pick("No Spotify audio", "Spotify sesi yok").into()),
        v => Some(format!("Spotify  {v}%")),
    }
}
pub fn process(pid: u32) -> String {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 1024];
        let mut n = 1024;
        let ok = QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut n);
        CloseHandle(p);
        if ok == 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..n as usize]).to_lowercase()
    }
}
struct Music {
    volume: ISimpleAudioVolume,
    meter: IAudioMeterInformation,
    base: f32,
    last: f32,
}
impl Music {
    unsafe fn apply(&mut self, gain: f32, delta: i32) -> Option<i32> {
        let actual = self.volume.GetMasterVolume().ok()?;
        if (actual - self.last).abs() > 0.001 {
            self.base = actual;
        }
        self.base = (self.base + delta as f32 / 100.).clamp(0., 1.);
        let next = self.base * gain;
        if (actual - next).abs() > 0.0001 {
            self.volume.SetMasterVolume(next, std::ptr::null()).ok()?;
        }
        self.last = next;
        Some((self.base * 100.).round() as i32)
    }
}
impl Drop for Music {
    fn drop(&mut self) {
        unsafe {
            if self.last != self.base {
                self.apply(1., 0);
            }
        }
    }
}
#[derive(Default)]
struct Sessions {
    music: Vec<Music>,
    voice: Vec<IAudioMeterInformation>,
}
unsafe fn scan(duck: bool) -> windows::core::Result<Sessions> {
    let mut out = Sessions::default();
    let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let list = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
    for i in 0..list.GetCount()? {
        let Ok(dev) = list.Item(i) else { continue };
        let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            continue;
        };
        let Ok(sessions) = mgr.GetSessionEnumerator() else {
            continue;
        };
        for j in 0..sessions.GetCount().unwrap_or(0) {
            let Ok(s) = sessions
                .GetSession(j)
                .and_then(|s| s.cast::<IAudioSessionControl2>())
            else {
                continue;
            };
            if s.GetState().ok() == Some(AudioSessionStateExpired) {
                continue;
            }
            let Ok(pid) = s.GetProcessId() else { continue };
            let path = process(pid);
            let name = path.rsplit('\\').next().unwrap_or("");
            if name == "spotify.exe" {
                if let (Ok(volume), Ok(meter)) = (
                    s.cast::<ISimpleAudioVolume>(),
                    s.cast::<IAudioMeterInformation>(),
                ) {
                    if let Ok(base) = volume.GetMasterVolume() {
                        out.music.push(Music {
                            base,
                            last: base,
                            volume,
                            meter,
                        });
                    }
                }
            } else if duck && matches!(name, "discord.exe" | "discordptb.exe" | "discordcanary.exe")
            {
                if let Ok(meter) = s.cast() {
                    out.voice.push(meter)
                }
            }
        }
    }
    Ok(out)
}
fn gain_step(gain: f32, speaking: bool, dt: f32) -> f32 {
    let (goal, speed) = if speaking { (0.32, 5.) } else { (1., 1.6) };
    gain + (goal - gain).clamp(-dt * speed, dt * speed)
}
unsafe fn run(h: HWND, rx: mpsc::Receiver<i32>) {
    let mut sessions = Sessions::default();
    let mut last = Instant::now();
    let mut scan_at = last;
    let mut hold = last;
    let mut voice = false;
    let mut gain = 1.0f32;
    let mut peaks = [0f32; 6];
    let mut count = 0;
    loop {
        let live = !web::active()
            && LIVE.load(Relaxed)
            && prefs::ISLAND.load(Relaxed)
            && IsWindowVisible(h) != 0;
        let duck = !web::active() && DUCK.load(Relaxed);
        let ms = if live && !prefs::LOW.load(Relaxed) {
            36
        } else if duck || gain < 1. || live {
            80
        } else {
            240
        };
        let delta = match rx.recv_timeout(Duration::from_millis(ms)) {
            Ok(0) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(d) if !web::active() => d,
            _ => 0,
        };
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32().min(0.12);
        last = now;
        if gain == 1.
            && (duck != voice || now >= scan_at || (delta != 0 && sessions.music.is_empty()))
            && (live || duck || delta != 0)
        {
            sessions = scan(duck).unwrap_or_default();
            voice = duck;
            scan_at = now
                + Duration::from_secs(if duck || sessions.music.is_empty() {
                    2
                } else {
                    6
                });
        }
        if duck
            && sessions
                .voice
                .iter()
                .any(|s| s.GetPeakValue().unwrap_or(0.) > 0.012)
        {
            count += 1;
            if count >= 2 {
                hold = now + Duration::from_millis(650)
            }
        } else {
            count = 0;
        }
        let before = gain;
        gain = gain_step(gain, duck && now < hold, dt);
        let mut shown = -2;
        let mut peak = 0f32;
        for s in &mut sessions.music {
            if live {
                peak = peak.max(s.meter.GetPeakValue().unwrap_or(0.));
            }
            if delta != 0 || before != gain || gain < 1. {
                if let Some(v) = s.apply(gain, delta) {
                    shown = v;
                }
            }
        }
        if delta != 0 {
            NOTICE.store(shown, Relaxed);
            PostMessageW(h, WM_APP + 73, 0, 0);
        }
        if live {
            peaks.rotate_left(1);
            peaks[5] = peak.sqrt().clamp(0., 1.);
            for (bar, p) in BARS.iter().zip(peaks) {
                bar.store((p * 100.).round() as i32, Relaxed);
            }
        }
    }
}
#[test]
fn ramp() {
    let mut gain = 1.;
    for _ in 0..10 {
        gain = gain_step(gain, true, 0.05);
    }
    assert!((gain - 0.32).abs() < 0.001);
    for _ in 0..20 {
        gain = gain_step(gain, false, 0.05);
    }
    assert_eq!(gain, 1.);
}
#[cfg(test)]
#[test]
#[ignore]
fn check_sessions() {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).unwrap();
        {
            let s = scan(true).unwrap();
            for music in &s.music {
                let mut max = 0f32;
                for _ in 0..20 {
                    max = max.max(music.meter.GetPeakValue().unwrap());
                    std::thread::sleep(Duration::from_millis(25));
                }
                println!(
                    "Spotify meter peak {max}, volume {}",
                    music.volume.GetMasterVolume().unwrap()
                );
            }
            println!(
                "Spotify sessions {} Discord sessions {}",
                s.music.len(),
                s.voice.len()
            );
        }
        CoUninitialize();
    }
}
