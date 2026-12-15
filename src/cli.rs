use std::{
    io::{self, Write},
    ptr::null,
};
use windows::{
    Win32::{Media::Audio::*, System::Com::*},
    core::Interface,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub fn start() -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
    }
    let result = run();
    unsafe { CoUninitialize() };
    result
}
fn run() -> Result<()> {
    let interactive = std::env::args().nth(1).as_deref() == Some("--mix");
    // Keep the original COM handles alive so an index can never retarget another app.
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let list = manager.GetSessionEnumerator()?;
        let mut rows = Vec::new();
        for i in 0..list.GetCount()? {
            let row = (|| -> Result<_> {
                let s = list.GetSession(i)?;
                let pid = s.cast::<IAudioSessionControl2>()?.GetProcessId()?;
                let vol = s.cast::<ISimpleAudioVolume>()?;
                Ok((pid, vol))
            })();
            match row {
                Ok(r) => rows.push(r),
                Err(e) => eprintln!("Skipped: {e}"),
            }
        }
        loop {
            println!("Default multimedia output | {} sessions", rows.len());
            for (i, (pid, v)) in rows.iter().enumerate() {
                match (v.GetMasterVolume(), v.GetMute()) {
                    (Ok(x), Ok(m)) => println!(
                        "{i}: PID {pid}  {:.0}%  {}",
                        100. * x,
                        if m.as_bool() { "muted" } else { "" }
                    ),
                    _ => println!("{i}: unavailable"),
                }
            }
            if !interactive {
                break;
            }
            print!("Session IDs and level (0,1 60), mute (0 m), unmute (0 u), Enter to exit > ");
            io::stdout().flush()?;
            let mut line = String::new();
            io::stdin().read_line(&mut line)?;
            if line.trim().is_empty() {
                break;
            }
            let parts: Vec<_> = line.split_whitespace().collect();
            if parts.len() != 2 {
                continue;
            }
            let mut selected = vec![];
            for id in parts[0].split(',') {
                let index = id.parse::<usize>()?;
                let v = &rows.get(index).ok_or("Unknown ID")?.1;
                selected.push(v)
            }
            let levels = selected
                .iter()
                .map(|v| v.GetMasterVolume().map(|x| (100. * x).round() as u8))
                .collect::<windows::core::Result<Vec<_>>>()?;
            match parts[1] {
                "m" | "u" => {
                    for v in selected {
                        v.SetMute(parts[1] == "m", null())?
                    }
                }
                value => {
                    let target = value.parse::<u8>()?;
                    if target > 100 {
                        continue;
                    }
                    for (v, x) in selected.iter().zip(zinc::scale(&levels, target)) {
                        v.SetMasterVolume(x as f32 / 100., null())?
                    }
                }
            }
        }
    }
    Ok(())
}
