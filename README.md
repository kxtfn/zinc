<div align="center">

<img src="docs/logo.png" width="96" alt="Zinc · Zn 30">

# Zinc

**A native Windows mixer for switching outputs and balancing apps.**

One click on an output. One middle-click in the tray to switch back.

![Version](https://img.shields.io/badge/version-0.3.1-204EAD?style=flat-square)
![Status](https://img.shields.io/badge/status-preview-D97706?style=flat-square)
![Windows](https://img.shields.io/badge/Windows-10%20%C2%B7%2011%20x64-0078D4?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-2024-B7410E?style=flat-square&logo=rust&logoColor=white)
![egui](https://img.shields.io/badge/UI-egui%200.38-5A6B7D?style=flat-square)
![No telemetry](https://img.shields.io/badge/telemetry-none-2E7D32?style=flat-square)

**[Windows builds](https://github.com/kxtfn/zinc/actions/workflows/windows.yml)** &nbsp;·&nbsp; [Install](#install) &nbsp;·&nbsp; [Shortcuts](#shortcuts) &nbsp;·&nbsp; [Build](#build) &nbsp;·&nbsp; [Changelog](CHANGELOG.md) &nbsp;·&nbsp; [По-русски](docs/guide.ru.md)

<img src="docs/mixer.png" alt="Zinc mixer with grouped sessions and three output shortcuts" width="46%"> <img src="docs/equalizer.png" alt="Ten-band EQ and the Games preset" width="46%">

<sub>Graphite Light · Russian interface · Sample sessions</sub>

</div>

---

Zinc is the audio companion to [Radon](https://github.com/kxtfn/radon) and [Iridium](https://github.com/kxtfn/iridium). All three use the periodic-table cell mark, compact controls, Segoe UI and Consolas, and the Graphite and Instrument palettes.

## What you get

| Area | Controls |
| --- | --- |
| Output | Click a device to switch. Star preferred devices and jump back to the last available output from the tray. |
| Calls | Choose the microphone separately. Changing the communications role is opt-in. |
| Mixer | Control the endpoint, apps and individual sessions. Pin frequent apps or hide idle ones. |
| Scenes | Recall an output, optional input, app levels, group mute and an EQ profile. Undo within ten seconds. |
| Equalizer | Ten bands, six presets, WAV preview and optional Equalizer APO configuration export. |
| Appearance | Graphite or Instrument, light or dark, with an always-on-top option. |

**Compact controls.** Each row includes the Windows app icon, level, meter and mute button. A small notification shows the selected output and volume without taking focus.

<img src="docs/output.png" width="300" alt="Light output notification"> <img src="docs/output-dark.png" width="300" alt="Dark output notification">

**Two streams, one slider.** Set an app with sessions at 80% and 20% to 60%. Zinc sets the sessions to 60% and 15%. Expand the app to change them independently or use the menu to level them.

## Install

Open a successful [Windows workflow run](https://github.com/kxtfn/zinc/actions/workflows/windows.yml) and download the **Zinc-Windows-x64** artifact while it is available. Extract the artifact and choose one package.

- **Installer** — run `Zinc-Setup-0.3.1-x64.exe`. The current-user installation includes a Start menu shortcut, an optional desktop shortcut and an uninstaller. Exit Zinc from its tray menu before upgrading.
- **Portable** — extract `Zinc-0.3.1-x64.zip` and keep `Zinc.portable` beside `Zinc.exe`. Settings live in the adjacent `ZincData` folder. Installed builds use `%LOCALAPPDATA%\Zinc`.

The preview is unsigned. Compare the package hash from `Get-FileHash` with `SHA256SUMS.txt`. There is no background service or driver bundled with Zinc.

## Shortcuts

| Input | Action |
| --- | --- |
| Left / middle / right tray click | Panel / previous output / menu |
| Ctrl + Alt + Z | Show or hide the panel |
| Ctrl + Alt + X | Switch output |
| Ctrl + Alt + M | Toggle master mute |
| Ctrl + Alt + ↑ / ↓ | Adjust the output |
| Ctrl + Alt + ← / → | Adjust the foreground app when its audio session can be identified |
| Wheel over a slider | Adjustable step, hold Shift for 1% |

Swap left and middle click in Settings. Shortcut conflicts are reported there. To exit completely, choose **Выйти из Zinc**.

## Equalizer

Choose Flat, Bass, Speech, Games, Night or Music and play a demo or the first 15 seconds of a 16-bit PCM WAV. Restart playback to hear new settings. Each output remembers its profile.

**System-wide EQ requires [Equalizer APO](https://sourceforge.net/projects/equalizerapo/).** Export the file, add an Include for `Zinc-EQ.txt` in the APO editor, then enable automatic export in Zinc if desired. All endpoints using the same Include share the currently exported curve. Zinc never edits your main APO configuration.

## Build

Use stable Rust for Windows x64 MSVC, the Windows SDK and optionally Inno Setup 6.

```powershell
cargo fmt --all -- --check
cargo clippy --locked --release --all-targets -- -D warnings
cargo test --locked --release
cargo build --locked --release
.\target\release\zinc.exe
```

Run `.\installer\build.ps1` to produce the installer, portable ZIP and checksums in `dist`. Use `.\installer\build.ps1 -SmokeTest` to verify extraction in a temporary build directory without creating shortcuts or uninstall entries.

| Module | Responsibility |
| --- | --- |
| [audio.rs](src/audio.rs) | Core Audio enumeration, device roles, volume and meter readings |
| [tray.rs](src/tray.rs) | Tray icon, popup menu, global shortcuts and switch notifications |
| [eq.rs](src/eq.rs) | Biquads, presets, preview player and APO export |
| [ui.rs](src/ui.rs) · [theme.rs](src/theme.rs) | Panel, scenes, layout and theme tokens |
| [logo.rs](src/logo.rs) · [build.rs](build.rs) | Zn cell artwork, application icon and version resources |

## Preview limitations

Direct default-device switching relies on an undocumented Windows interface. Zinc reads back the selected roles and attempts to restore the previous devices on failure. Apps with explicit routing or exclusive streams can remain on the old output. Hardware combinations still need testing. See the [verification checklist](docs/verification.md).

[Report a bug](https://github.com/kxtfn/zinc/issues/new?template=bug_report.md) · [Radon](https://github.com/kxtfn/radon) · [Iridium](https://github.com/kxtfn/iridium)
