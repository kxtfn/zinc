#![windows_subsystem = "windows"]

use std::sync::atomic::{AtomicBool, Ordering};
static RUSSIAN: AtomicBool = AtomicBool::new(false);
macro_rules! tr {
    ($en:literal,$ru:literal $(,)?) => {
        if crate::RUSSIAN.load(std::sync::atomic::Ordering::Relaxed) {
            $ru
        } else {
            $en
        }
    };
}
macro_rules! tr_fmt {
    ($en:literal,$ru:literal $(,$arg:expr)* $(,)?) => {
        if crate::RUSSIAN.load(std::sync::atomic::Ordering::Relaxed) { format!($ru $(,$arg)*) } else { format!($en $(,$arg)*) }
    };
}
mod apo;
mod audio;
mod cli;
mod eq;
mod icons;
mod logo;
mod osd;
mod theme;
mod tray;
mod ui;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex, mpsc::Sender},
};
use windows::{
    Win32::{Foundation::*, UI::WindowsAndMessaging::*},
    core::*,
};
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
struct Scene {
    name: String,
    output: String,
    input: String,
    levels: BTreeMap<String, (u8, bool)>,
    eq: eq::Profile,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
struct Settings {
    russian: bool,
    comm: bool,
    auto_eq: bool,
    apo_dir: Option<PathBuf>,
    swap: bool,
    disable_tray_wheel: bool,
    dark: bool,
    instrument: bool,
    step: u8,
    favorites: Vec<String>,
    pinned: Vec<String>,
    hidden: Vec<String>,
    profiles: BTreeMap<String, eq::Profile>,
    scenes: Vec<Scene>,
    last: String,
    include_input: bool,
    hotkeys: bool,
}
fn dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(base) = exe.parent()
        && (base.join("Zinc.portable").exists() || std::env::var_os("ZINC_UI_TEST").is_some())
    {
        return base.join("ZincData");
    }
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into())).join("Zinc")
}
impl Settings {
    fn load() -> Self {
        let path = dir().join("settings.json");
        let mut s: Self = std::fs::read(&path)
            .ok()
            .and_then(|b| {
                serde_json::from_slice(&b)
                    .map_err(|_| std::fs::copy(&path, path.with_extension("invalid")))
                    .ok()
            })
            .unwrap_or(Self {
                hotkeys: true,
                ..Default::default()
            });
        if !(1..=10).contains(&s.step) {
            s.step = 2
        }
        s
    }
    fn save(&self) -> std::io::Result<()> {
        let root = dir();
        std::fs::create_dir_all(&root)?;
        let tmp = root.join("settings.tmp");
        let dest = root.join("settings.json");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        if dest.exists() {
            let _ = std::fs::copy(&dest, root.join("settings.bak"));
        }
        std::fs::rename(tmp, dest)
    }
}
type Writes = Vec<(String, Option<u8>, Option<bool>)>;
enum Command {
    Switch(String, bool),
    Write(String, Writes),
    Focus(u32, i32),
    Wheel(String, i32),
    Refresh,
    Stop,
}
enum Event {
    Message(String),
    Switched(String, bool),
    Quit,
}
struct Shared {
    settings: Settings,
    last: String,
    ctx: egui::Context,
    snap: audio::Snapshot,
    tx: Sender<Command>,
    visible: bool,
    hwnd: isize,
    tray_area: Option<RECT>,
    events: Vec<Event>,
    tray: isize,
    has_icon: bool,
    hotkeys: [bool; 7],
    mute_fallback: bool,
    wake: Option<Sender<()>>,
    pending: Option<(String, bool)>,
}
impl Shared {
    fn send(&self, c: Command) {
        let _ = self.tx.send(c);
    }
    fn switch(&mut self, id: String, input: bool) {
        if self
            .pending
            .as_ref()
            .is_some_and(|(target, mic)| *target == id && *mic == input)
        {
            return;
        }
        self.pending = Some((id.clone(), input));
        self.send(Command::Switch(id, input))
    }
    fn toggle(&mut self) {
        if let Some(id) = self.snap.next(&self.last, &self.settings.favorites) {
            self.switch(id, false)
        } else {
            self.events.push(Event::Message(
                tr!("No other output available", "Нет второго выхода").into(),
            ))
        }
        self.ctx.request_repaint()
    }
}
type State = Arc<Mutex<Shared>>;
fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    if matches!(
        arg.as_str(),
        "--link-apo" | "--link-new-apo" | "--unlink-apo"
    ) {
        if apo::configure(&arg).is_err() {
            std::process::exit(1);
        }
        return;
    }
    if arg == "--probe" || arg == "--mix" || arg == "--list" {
        unsafe {
            let _ = AttachConsole(u32::MAX);
        }
        if arg == "--probe" {
            if let Err(e) = audio::probe() {
                eprintln!("{e}");
                std::process::exit(1)
            }
        } else if let Err(e) = cli::start() {
            eprintln!("{e}")
        }
        return;
    }
    unsafe {
        if arg != "--d3d"
            && std::env::var_os("ZINC_UI_TEST").is_none()
            && let Ok(h) = FindWindowW(w!("ZincTrayWindowV2"), PCWSTR::null())
        {
            if arg != "--tray" {
                let _ = PostMessageW(Some(h), WM_APP + 2, WPARAM(0), LPARAM(0));
            }
            return;
        }
    }
    let (state, audio) = ui::App::start(arg == "--tray");
    let d3d = arg == "--d3d";
    let mut opts = eframe::NativeOptions {
        renderer: if d3d {
            eframe::Renderer::Wgpu
        } else {
            eframe::Renderer::Glow
        },
        viewport: egui::ViewportBuilder::default()
            .with_title("Zinc")
            .with_inner_size([488., 387.])
            .with_min_inner_size([404., 250.])
            .with_icon(tray::icon()),
        ..Default::default()
    };
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut opts.wgpu_options.wgpu_setup {
        setup.instance_descriptor.backends = wgpu::Backends::DX12;
        setup.power_preference = wgpu::PowerPreference::LowPower;
        setup.native_adapter_selector = Some(Arc::new(|adapters, _| {
            adapters
                .iter()
                .find(|a| a.get_info().device_type != wgpu::DeviceType::Cpu)
                .or_else(|| adapters.first())
                .cloned()
                .ok_or(tr!("Direct3D unavailable", "Нет Direct3D").into())
        }));
    }
    if let Err(err) = eframe::run_native(
        "Zinc",
        opts,
        Box::new(|cc| Ok(Box::new(ui::App::new(cc, state, audio)))),
    ) {
        if !d3d
            && let Ok(exe) = std::env::current_exe()
            && std::process::Command::new(exe).arg("--d3d").spawn().is_ok()
        {
            return;
        }
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(err.to_string()),
                w!("Zinc"),
                MB_ICONERROR,
            );
        }
    }
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn AttachConsole(id: u32) -> i32;
}

#[test]
fn legacy_settings_default_to_english_and_remember_russian() {
    let mut settings: Settings = serde_json::from_str(r#"{"dark":true,"step":4}"#).unwrap();
    assert!(!settings.russian);
    settings.russian = true;
    let restored: Settings =
        serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
    assert!(restored.russian && restored.dark);
    assert_eq!(restored.step, 4);
}
