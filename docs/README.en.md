# Kip

[Türkçe](../README.md) · [Download for Windows x64](https://github.com/mag1453-m/Kip/releases/latest/download/Kip.exe) · [Report a bug](https://github.com/mag1453-m/Kip/issues)

Kip is a native Rust mini player for controlling Spotify while you play a game or use another app. Spotify handles playback. Kip uses Windows media controls.

![Dynamic Island settings](island-en.png)

## Getting started

Run Kip.exe on Windows 10 or 11 x64, choose your startup preferences and play a track. Hover over Dynamic Island to expand it. The close button hides Kip in the system tray. Left-click the tray icon to restore it or right-click for settings and exit.

To remove Kip, open Windows Settings → Apps → Installed apps, find Kip and choose Uninstall. You can keep or delete your settings.

Choose a monitor, configure global shortcuts, customize the cover and opacity, or create game profiles. Click a timed lyric to seek to its start. Streamer mode depends on the capture software, so check your preview before going live.

## Data and updates

- Web detection matches accessible browser window and tab information against Windows media sessions locally. Browser support varies. Use the web player for volume.
- Opening lyrics sends track and artist information to LRCLIB. Lookups continue on track changes while lyrics remain open.
- Preferences and game profiles are stored under `%LOCALAPPDATA%\Kip`.
- Automatic updates check GitHub Releases after startup and every six hours. Kip verifies the signed release metadata and executable digest before installing a newer build at the next launch. Disable automatic checks under Settings → Updates.

See [development and signing](DEVELOPMENT.md) for build instructions. Kip is independent of Spotify.

## License

Kip is licensed under the [GNU GPL version 3 or later](../LICENSE). Bundled fonts use the [SIL Open Font License 1.1](../src/OFL.txt). See [third-party notices](../THIRD-PARTY-NOTICES.txt).
