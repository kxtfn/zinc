<div align="center">

<img src="docs/logo.png" width="82" alt="Zinc · Zn 30">

# Zinc

**A compact volume mixer for the Windows tray.**

Switch outputs in one click. Adjust an app without leaving the keyboard.

[![Download](https://img.shields.io/badge/Download-Zinc%200.5.2-0969da?style=flat-square&logo=github)](https://github.com/kxtfn/zinc/releases/download/v0.5.2/Zinc-Setup-0.5.2-x64.exe)
![Windows](https://img.shields.io/badge/Windows-10%20%C2%B7%2011%20x64-444?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-2024-B7410E?style=flat-square&logo=rust&logoColor=white)
[![Windows build](https://github.com/kxtfn/zinc/actions/workflows/windows.yml/badge.svg)](https://github.com/kxtfn/zinc/actions/workflows/windows.yml)

[**Installer**](https://github.com/kxtfn/zinc/releases/download/v0.5.2/Zinc-Setup-0.5.2-x64.exe) · [Portable ZIP](https://github.com/kxtfn/zinc/releases/download/v0.5.2/Zinc-0.5.2-x64.zip) · [All releases](https://github.com/kxtfn/zinc/releases) · [По-русски](docs/guide.ru.md)

<img src="docs/mixer.png" alt="Light mixer showing output selection, search and app volume" width="52%"> <img src="docs/mixer-dark.png" alt="Dark mixer in Russian at minimum width" width="43%">

<sub>Graphite Light and Dark · Sample sessions</sub>

</div>

## From the tray

**Left-click** the Zinc icon to open the mixer at the bottom right of that monitor, inside the desktop work area. The panel grows upward when more apps appear. Drag it elsewhere if you like. The next tray click to reopen it brings it back to the corner.

**Middle-click** to switch back to the previous output. **Right-click** to select a device, toggle mute or quit. Swap the left and middle buttons in Settings.

## Inside the mixer

- **Mixer** — see the last eight seconds of output activity, find apps by name or PID, and pin, hide or expand grouped sessions. Moving a group slider preserves relative levels.
- **Outputs** — switch speakers, headphones or microphones. Mark favorites and choose whether to switch the communications device too.
- **[Equalizer](docs/equalizer.png)** — preview six presets or your own ten-band curve with a demo or WAV. System-wide processing requires [Equalizer APO](https://sourceforge.net/projects/equalizerapo/) with `Zinc-EQ.txt` included.
- **Settings** — save scenes, choose a palette or switch between English and Russian. Click the gear icon for **Language → Русский**.

## Shortcuts

| Keys | Action |
| --- | --- |
| Ctrl + Alt + Z | Show or hide Zinc |
| Ctrl + Alt + X | Switch output |
| Ctrl + Alt + M | Toggle master mute. Zinc tries Ctrl + Alt + F9 if M is taken |
| Ctrl + Alt + ↑ / ↓ | Adjust output volume |
| Ctrl + Alt + ← / → | Adjust the foreground app |
| Ctrl + F | Search the mixer |
| Shift + mouse wheel | Adjust a slider in 1% steps |

## Install

Exit Zinc from the tray before upgrading. Setup installs for your account and starts Zinc in the tray at sign-in by default. For portable use, extract the ZIP and keep `Zinc.portable` beside `Zinc.exe`.

The packages are unsigned. [SHA-256 checksums](https://github.com/kxtfn/zinc/releases/download/v0.5.2/SHA256SUMS.txt) are available for both. Apps with explicit routing may stay on their original output.

<details>
<summary>Build from source</summary>

Use stable Rust for Windows x64 MSVC, the Windows SDK and Inno Setup 6 for packaging.

```powershell
cargo test --locked --release
cargo build --locked --release
.\installer\build.ps1
```

</details>

Graphite draws on the [Argus 0.9.1 palette](https://github.com/Ray-lea/Argus/blob/v0.9.1/resources/theme.json) with solid surfaces and a Windows accent.

[Changelog](CHANGELOG.md) · [Report a bug](https://github.com/kxtfn/zinc/issues/new?template=bug_report.md) · [Radon](https://github.com/kxtfn/radon) · [Iridium](https://github.com/kxtfn/iridium)
