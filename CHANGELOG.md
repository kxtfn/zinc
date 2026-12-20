# Changelog

## 0.5.5 — 2026-12-20

- Connect Zinc automatically when installing Equalizer APO or opt in to connect an existing installation. Confirm playback devices in Device Selector if prompted.
- Back up config.txt, add one managed Include and sync the active output profile without manual export.
- Remove the managed block on uninstall while keeping other filters and Equalizer APO.

## 0.5.4 — 2026-12-20

- Optionally install Equalizer APO from the Zinc setup wizard on Windows x64. The option is off by default and skipped for silent installs.
- Setup downloads the official 1.4.2 x64 installer and checks its SHA-256 before requesting administrator approval. Cancelling APO setup leaves Zinc installed.
- Select your playback device in the APO wizard. Export the profile in Zinc, enable automatic updates and add the exported file as an Include in Equalizer APO.

## 0.5.3 — 2026-12-20

- Scroll over the Zinc tray icon to adjust output volume without opening the mixer. Hold Shift for 1% steps.
- Click the wheel to switch outputs. Left-click opens the mixer at the bottom right.
- Turn tray scrolling off in Settings. The volume step is shared with the sliders.

## 0.5.2 — 2026-12-20

- Open Zinc at the bottom right of the tray monitor on the first click after sign-in and on subsequent clicks.
- Keep the mixer above the taskbar as its height changes. Move it manually to release the corner until the next tray opening.
- Refresh the README with the new themes, tray controls and shortcuts.

## 0.5.1 — 2026-12-20

- Update Graphite Light and Dark with neutral panels, text and chart colors based on the [Argus 0.9.1 palette](https://github.com/Ray-lea/Argus/blob/v0.9.1/resources/theme.json).
- Use the Windows accent for the selected tab and match the native title bar to the mixer on supported Windows versions.
- Move app search to the toolbar and add a shaded peak graph. Hover over each navigation icon for its label.

## 0.5.0 — 2026-12-20

- Fit more applications in the mixer with a single navigation bar, compact controls and denser rows.
- See an eight-second output peak graph alongside active and muted session counts.
- Press Ctrl + F to find an application by name or PID. Press Esc in the search field to clear it.
- Switch playback and recording devices from a compact list. The mixer still offers one-click output switching.

## 0.4.0 — 2026-12-16

- Start Zinc in the system tray at Windows sign-in. Setup enables this by default. Click the tray icon to open the mixer.
- Switch between English and Russian in Settings without restarting. English is the default, including on upgrade.
- Show only active shortcuts. If Ctrl + Alt + M is taken, Zinc tries Ctrl + Alt + F9 to toggle mute.
- Для русского интерфейса откройте Settings → Language → Русский. Перед обновлением выйдите из Zinc через меню значка в трее.

## 0.3.1 — 2026-12-15

- Load Windows application icons on a background thread, including sessions identified by NT device paths.
- Place each volume slider, percentage and mute control on one compact row. Fit the window to visible groups.
- Draw a theme-aware output notification with a volume meter and preview button.

## 0.3.0 — 2026-12-15

- Adopted the Graphite and Instrument palettes from Iridium and Radon, with light and dark variants.
- Added the Zn 30 cell mark to the application, tray, executable and setup wizard.
- Added a compact panel, session counters, Segoe UI text and Consolas numbers.
- Added a per-user Inno Setup 6 installer, portable packaging and SHA-256 checksums.

## 0.2.0

- Added the native Windows mixer, session groups, direct output selection, microphone selection and tray controls.
- Added scenes, EQ presets, local preview and optional Equalizer APO export.

## 0.1.0

- Added the Core Audio console prototype and proportional volume scaling.
