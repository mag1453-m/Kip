# Development

## Windows build

Use a Windows x64 machine with Git, Rustup and a MinGW-w64 linker. The build script generates the icon resource locally. Cargo.lock pins the dependency versions.

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu
cargo +stable-x86_64-pc-windows-gnu build --locked --release
cargo +stable-x86_64-pc-windows-gnu test --locked --release -- --test-threads=1
```

The output is `target\release\Kip.exe`. Running it starts the normal per-user setup or offers to replace a different installed build. A private signing key is unnecessary for compiling or running Kip.

For integration tests, use an interactive Windows desktop. These tests exercise Win32 windows, audio sessions and display affinity. They share process state, so use one test thread.

```powershell
cargo +stable-x86_64-pc-windows-gnu test --locked --release -- --include-ignored --skip network --test-threads=1
```

The optional `network_release` test downloads the latest official release and checks it against the package version. Run it only against the currently published version. The other network test queries LRCLIB.

## Source map

| Files in src | Responsibility |
| --- | --- |
| main.rs, spotify.rs, web.rs | Windows message loop, media sessions and browser detection |
| island.rs, visuals.rs, glow.rs, side.rs | Animation, drawing and panel layout |
| audio.rs, lyrics.rs | Audio controls and synchronized lyrics |
| settings.rs, prefs.rs, profiles.rs, display.rs, shortcuts.rs | Settings, game profiles and hotkeys |
| install.rs, wizard.rs, updates.rs | Installation and update checks |

## Releases

A release contains Kip.exe, a ZIP of the same executable and Kip.release. The metadata file starts with a 384-byte RSA signature. The signed message contains the 32-byte SHA-256 digest of the EXE followed by the ASCII version. Windows CNG verifies the signature with the public key in `src/release.pub`. The signature covers the update metadata. It is separate from Windows Authenticode.

The maintainer can package a trusted local build with `./release.ps1 -BinaryPath ./target/release/Kip.exe` in PowerShell 7. The optional `-Publish` flag creates a GitHub release. It uses an existing local Windows CNG signing key and Git Credential Manager. Never commit private keys, personal credentials or user settings.

Forks should change the release source, publisher identity and key before distributing builds. Update the public key and matching test fixture together. Otherwise the updater trusts upstream Kip releases. The workflow in this repository only builds and tests.

## License

Copyright (C) 2026 Kip contributors

Kip is free software. You can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version.

Kip is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY, without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the [GNU General Public License](../LICENSE) for more details.
