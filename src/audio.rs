//! COM objects live exclusively on the audio thread.
use crate::{Command, Event, Shared};
use std::{
    collections::HashMap,
    ptr::null,
    sync::{Arc, Mutex, mpsc::Receiver},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Foundation::*,
        Media::Audio::{Endpoints::*, *},
        System::{
            Com::{StructuredStorage::*, *},
            Threading::*,
        },
    },
    core::*,
};

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
}
#[derive(Clone, Default, Debug)]
pub struct Row {
    pub id: String,
    pub key: String,
    pub name: String,
    pub pid: u32,
    pub level: u8,
    pub mute: bool,
    pub peak: f32,
    pub active: bool,
}
#[derive(Clone, Default)]
pub struct Snapshot {
    pub devices: Vec<Device>,
    pub inputs: Vec<Device>,
    pub output: String,
    pub input: String,
    pub comm: String,
    pub rows: Vec<Row>,
    pub master: Option<Row>,
    pub error: String,
}
impl Snapshot {
    pub fn name(&self) -> &str {
        self.devices
            .iter()
            .find(|d| d.id == self.output)
            .map_or(tr!("No output", "Нет выхода"), |d| &d.name)
    }
    pub fn next(&self, last: &str, fav: &[String]) -> Option<String> {
        let alt = |v: &&String| **v != self.output && self.devices.iter().any(|d| d.id == **v);
        std::iter::once(last.to_string())
            .chain(fav.iter().cloned())
            .chain(self.devices.iter().map(|d| d.id.clone()))
            .find(|v| alt(&v))
    }
}
fn owned(p: PWSTR) -> String {
    unsafe {
        if p.is_null() {
            return String::new();
        }
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0.cast()));
        s
    }
}
fn device_id(d: &IMMDevice) -> Result<String> {
    unsafe { Ok(owned(d.GetId()?)) }
}
fn current(e: &IMMDeviceEnumerator, flow: EDataFlow, role: ERole) -> Result<String> {
    unsafe { device_id(&e.GetDefaultAudioEndpoint(flow, role)?) }
}
fn devices(e: &IMMDeviceEnumerator, flow: EDataFlow) -> Result<Vec<Device>> {
    unsafe {
        let list = e.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        let mut out = vec![];
        for i in 0..list.GetCount()? {
            let Ok(d) = list.Item(i) else { continue };
            let Ok(id) = device_id(&d) else { continue };
            let name = (|| -> Result<String> {
                let mut prop = d
                    .OpenPropertyStore(STGM_READ)?
                    .GetValue(&PKEY_Device_FriendlyName)?;
                let s = PropVariantToStringAlloc(&prop);
                let _ = PropVariantClear(&mut prop);
                Ok(owned(s?))
            })()
            .unwrap_or_else(|_| id.clone());
            out.push(Device { id, name });
        }
        out.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
        let mut counts = HashMap::new();
        for d in &mut out {
            let n = counts.entry(d.name.clone()).or_insert(0);
            *n += 1;
            if *n > 1 {
                d.name.push_str(&format!(" ({n})"))
            }
        }
        Ok(out)
    }
}
fn identity(pid: u32, id: &str) -> (String, String) {
    unsafe {
        if pid == 0 {
            return (
                "system".into(),
                tr!("Windows sounds", "Звуки Windows").into(),
            );
        }
        let mut buf = [0u16; 32768];
        let mut len = buf.len() as u32;
        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let res = QueryFullProcessImageNameW(
                h,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            );
            let _ = CloseHandle(h);
            if res.is_ok() {
                let path = String::from_utf16_lossy(&buf[..len as usize]);
                let name = std::path::Path::new(&path)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                return (path.to_lowercase(), name);
            }
        }
        use windows::Win32::System::Diagnostics::ToolHelp::*;
        if let Ok(h) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut item = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut ok = Process32FirstW(h, &mut item);
            while ok.is_ok() {
                if item.th32ProcessID == pid {
                    let n = String::from_utf16_lossy(
                        &item.szExeFile
                            [..item.szExeFile.iter().position(|v| *v == 0).unwrap_or(260)],
                    );
                    let _ = CloseHandle(h);
                    return (id.into(), n.trim_end_matches(".exe").to_owned());
                }
                ok = Process32NextW(h, &mut item);
            }
            let _ = CloseHandle(h);
        }
        (id.into(), tr_fmt!("Process {pid}", "Процесс {pid}"))
    }
}
// Optional, undocumented Windows interface. Only the endpoint setter is called.
// IUnknown + 10 policy methods precede SetDefaultEndpoint in this specific IID.
#[repr(C)]
pub struct PolicyVtbl {
    base: IUnknown_Vtbl,
    unused: [usize; 10],
    set: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, ERole) -> HRESULT,
}
windows_core::imp::define_interface!(Policy, PolicyVtbl, 0xf8679f50_850a_41cf_9c72_430f290290c8);
fn policy() -> Result<Policy> {
    unsafe {
        CoCreateInstance(
            &GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9),
            None,
            CLSCTX_ALL,
        )
    }
}
fn switch(
    e: &IMMDeviceEnumerator,
    id: &str,
    flow: EDataFlow,
    comm: bool,
) -> std::result::Result<(), String> {
    let p = policy().map_err(|_| {
        tr!(
            "Direct switching is unavailable. Open Windows sound settings.",
            "Windows не поддерживает прямой выбор. Откройте настройки звука."
        )
    })?;
    let list = devices(e, flow).map_err(|x| x.to_string())?;
    if !list.iter().any(|x| x.id == id) {
        return Err(tr!("Device disconnected", "Устройство отключено").into());
    }
    let mut roles = vec![eConsole, eMultimedia];
    if comm {
        roles.push(eCommunications)
    }
    let before: Vec<_> = roles
        .iter()
        .map(|r| current(e, flow, *r).unwrap_or_default())
        .collect();
    let set = |s: &str, r| unsafe {
        (p.vtable().set)(p.as_raw(), PCWSTR(HSTRING::from(s).as_ptr()), r).ok()
    };
    for (&r, old) in roles.iter().zip(&before) {
        if old != id && set(id, r).is_err() {
            break;
        }
    }
    for wait in [0, 150, 350, 1000] {
        std::thread::sleep(Duration::from_millis(wait));
        if roles
            .iter()
            .all(|r| current(e, flow, *r).is_ok_and(|s| s == id))
        {
            return Ok(());
        }
    }
    for (&r, old) in roles.iter().zip(&before) {
        if !old.is_empty() && old != id && current(e, flow, r).is_ok_and(|s| s == id) {
            let _ = set(old, r);
        }
    }
    Err(tr!(
        "Windows did not confirm the change. Check your sound settings.",
        "Windows не подтвердила смену. Проверьте выходы в настройках звука."
    )
    .into())
}
struct Session {
    row: Row,
    vol: ISimpleAudioVolume,
    control: IAudioSessionControl,
    meter: Option<IAudioMeterInformation>,
}
#[derive(Default)]
struct Engine {
    sessions: HashMap<String, Session>,
    master: Option<IAudioEndpointVolume>,
    meter: Option<IAudioMeterInformation>,
    snap: Snapshot,
}
fn pct(x: f32) -> u8 {
    (x.clamp(0., 1.) * 100.).round() as u8
}
fn peak(m: &Option<IAudioMeterInformation>) -> f32 {
    unsafe { m.as_ref().and_then(|v| v.GetPeakValue().ok()).unwrap_or(0.) }
}
impl Engine {
    fn refresh(&mut self, e: &IMMDeviceEnumerator) -> Result<()> {
        unsafe {
            self.snap.devices = devices(e, eRender)?;
            self.snap.inputs = devices(e, eCapture).unwrap_or_default();
            self.snap.input = current(e, eCapture, eMultimedia).unwrap_or_default();
            self.snap.comm = current(e, eRender, eCommunications).unwrap_or_default();
            let d = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let output = device_id(&d)?;
            if self.snap.output != output || self.master.is_none() {
                self.sessions.clear();
                self.snap.output = output;
                self.master = d.Activate(CLSCTX_ALL, None).ok();
                self.meter = d.Activate(CLSCTX_ALL, None).ok()
            }
            let manager: IAudioSessionManager2 = d.Activate(CLSCTX_ALL, None)?;
            let list = manager.GetSessionEnumerator()?;
            let mut fresh = HashMap::new();
            for i in 0..list.GetCount()? {
                let Ok(c) = list.GetSession(i) else { continue };
                let Ok(c2) = c.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                let Ok(p) = c2.GetSessionInstanceIdentifier() else {
                    continue;
                };
                let id = owned(p);
                if id.is_empty() || c.GetState().ok() == Some(AudioSessionStateExpired) {
                    continue;
                }
                if let Some(s) = self.sessions.remove(&id) {
                    fresh.insert(id, s);
                    continue;
                }
                let Ok(vol) = c.cast::<ISimpleAudioVolume>() else {
                    continue;
                };
                let pid = c2.GetProcessId().unwrap_or(u32::MAX);
                let (mut key, name) = identity(pid, &id);
                if key == id
                    && let Some(path) = crate::icons::path_for(&id)
                {
                    key = path.to_lowercase();
                }
                fresh.insert(
                    id.clone(),
                    Session {
                        row: Row {
                            id,
                            key,
                            name,
                            pid,
                            ..Default::default()
                        },
                        vol,
                        meter: c.cast().ok(),
                        control: c,
                    },
                );
            }
            self.sessions = fresh;
            self.snap.error.clear();
            Ok(())
        }
    }
    fn read(&mut self, visible: bool) {
        unsafe {
            self.snap.master = self.master.as_ref().and_then(|v| {
                Some(Row {
                    id: String::new(),
                    name: self.snap.name().into(),
                    level: pct(v.GetMasterVolumeLevelScalar().ok()?),
                    mute: v.GetMute().ok()?.as_bool(),
                    peak: if visible { peak(&self.meter) } else { 0. },
                    ..Default::default()
                })
            });
            self.snap.rows.clear();
            if visible {
                for s in self.sessions.values_mut() {
                    let (Ok(l), Ok(m)) = (s.vol.GetMasterVolume(), s.vol.GetMute()) else {
                        continue;
                    };
                    s.row.level = pct(l);
                    s.row.mute = m.as_bool();
                    s.row.peak = peak(&s.meter);
                    s.row.active = s.control.GetState().ok() == Some(AudioSessionStateActive);
                    self.snap.rows.push(s.row.clone())
                }
                self.snap
                    .rows
                    .sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
            }
        }
    }
    fn set(&self, id: &str, v: Option<u8>, mute: Option<bool>) -> Result<()> {
        unsafe {
            if id.is_empty() {
                let m = self.master.as_ref().ok_or_else(|| Error::from(E_FAIL))?;
                if let Some(x) = v {
                    m.SetMasterVolumeLevelScalar(x.min(100) as f32 / 100., null())?
                }
                if let Some(x) = mute {
                    m.SetMute(x, null())?
                }
            } else {
                let s = self.sessions.get(id).ok_or_else(|| Error::from(E_FAIL))?;
                if let Some(x) = v {
                    s.vol.SetMasterVolume(x.min(100) as f32 / 100., null())?
                }
                if let Some(x) = mute {
                    s.vol.SetMute(x, null())?
                }
            }
            Ok(())
        }
    }
}
pub fn default_output() -> Result<String> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let result =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .and_then(|e| current(&e, eRender, eMultimedia));
        CoUninitialize();
        result
    }
}
pub fn probe() -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let r = (|| {
        let e: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
        let mut a = Engine::default();
        a.refresh(&e)?;
        a.read(true);
        println!(
            "outputs {} inputs {} sessions {} master {} policy {}",
            a.snap.devices.len(),
            a.snap.inputs.len(),
            a.snap.rows.len(),
            a.snap.master.is_some(),
            policy().is_ok()
        );
        Ok(())
    })();
    unsafe { CoUninitialize() };
    r
}
pub fn worker(shared: Arc<Mutex<Shared>>, rx: Receiver<Command>) {
    if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
        shared.lock().unwrap().snap.error = tr!("COM error", "Ошибка COM").into();
        return;
    }
    let mut a = Engine::default();
    let mut e: Option<IMMDeviceEnumerator> = None;
    let mut refresh = Instant::now();
    let mut pending = None;
    let mut exported = None;
    let mut retries = 0;
    type PendingProfile = (crate::eq::Profile, String, Option<std::path::PathBuf>);
    let mut scheduled: Option<(PendingProfile, Instant)> = None;
    loop {
        let (visible, comm) = {
            let s = shared.lock().unwrap();
            (s.visible, s.settings.comm)
        };
        let mut event = None;
        let mut wheel_feedback = false;
        if let Some(cmd) = pending.take() {
            match cmd {
                Command::Stop => break,
                Command::Refresh => refresh = Instant::now(),
                Command::Switch(id, input) => {
                    if let Some(en) = &e {
                        let res = switch(en, &id, if input { eCapture } else { eRender }, comm);
                        event = Some(match res {
                            Ok(()) => Event::Switched(id, input),
                            Err(msg) => Event::Message(msg),
                        });
                    } else {
                        event = Some(Event::Message(
                            tr!("Audio service unavailable", "Нет аудиослужбы").into(),
                        ))
                    }
                    refresh = Instant::now()
                }
                Command::Focus(pid, delta) => {
                    let (key, _) = identity(pid, "");
                    let rows: Vec<_> = a
                        .sessions
                        .values()
                        .filter(|s| s.row.pid == pid || (!key.is_empty() && s.row.key == key))
                        .filter_map(|s| unsafe {
                            s.vol.GetMasterVolume().ok().map(|v| (&s.row.id, pct(v)))
                        })
                        .collect();
                    if let Some(max) = rows.iter().map(|r| r.1).max() {
                        let values = zinc::scale(
                            &rows.iter().map(|r| r.1).collect::<Vec<_>>(),
                            (max as i32 + delta).clamp(0, 100) as u8,
                        );
                        for ((id, _), v) in rows.into_iter().zip(values) {
                            if a.set(id, Some(v), None).is_err() {
                                event = Some(Event::Message(
                                    tr!(
                                        "Could not change the volume",
                                        "Ошибка изменения громкости"
                                    )
                                    .into(),
                                ));
                            }
                        }
                    } else {
                        event = Some(Event::Message(
                            tr!(
                                "No audio session for the active window",
                                "Нет звуковой сессии у активного окна"
                            )
                            .into(),
                        ))
                    }
                }
                Command::Wheel(output, delta) => {
                    if output == a.snap.output
                        && let Some(endpoint) = &a.master
                        && let Ok(level) = unsafe { endpoint.GetMasterVolumeLevelScalar() }
                    {
                        let target = (pct(level) as i32 + delta).clamp(0, 100) as u8;
                        wheel_feedback = a.set("", Some(target), None).is_ok();
                    }
                }
                Command::Write(output, items) => {
                    if output == a.snap.output {
                        let n = items
                            .iter()
                            .filter(|(id, v, m)| a.set(id, *v, *m).is_err())
                            .count();
                        if n > 0 {
                            event = Some(Event::Message(tr_fmt!(
                                "Channels skipped: {n}",
                                "Не удалось изменить каналов: {n}"
                            )))
                        }
                    } else {
                        event = Some(Event::Message(
                            tr!("The output changed", "Выход изменился").into(),
                        ))
                    }
                }
            }
        }
        if Instant::now() >= refresh {
            if e.is_none() {
                e = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok() }
            }
            let res = e
                .as_ref()
                .ok_or_else(|| Error::from(E_FAIL))
                .and_then(|en| a.refresh(en));
            if res.is_err() {
                a.snap.output.clear();
                a.master = None;
                a.sessions.clear();
                a.snap.error = tr!(
                    "Waiting for an audio output…",
                    "Нет активного выхода. Ожидание подключения…"
                )
                .into();
                e = None
            }
            refresh = Instant::now() + Duration::from_millis(if visible { 700 } else { 2000 });
        }
        a.read(visible);
        {
            let mut s = shared.lock().unwrap();
            if !s.snap.output.is_empty()
                && s.snap.output != a.snap.output
                && !a.snap.output.is_empty()
            {
                s.last = s.snap.output.clone()
            }
            s.snap = a.snap.clone();
            if wheel_feedback {
                crate::tray::post(s.tray, windows::Win32::UI::WindowsAndMessaging::WM_APP + 4);
            }
            if s.settings.auto_eq && !s.snap.output.is_empty() {
                let p = s
                    .settings
                    .profiles
                    .get(&s.snap.output)
                    .cloned()
                    .unwrap_or_default();
                let p = (p, s.snap.output.clone(), s.settings.apo_dir.clone());
                if exported.as_ref() == Some(&p) {
                    scheduled = None
                } else if scheduled.as_ref().is_none_or(|(prev, _)| *prev != p) {
                    retries = 0;
                    scheduled = Some((p, Instant::now()))
                }
            } else {
                scheduled = None;
                exported = None;
            }
            if let Some(ev) = event {
                if matches!(ev, Event::Switched(_, false)) {
                    crate::tray::post(s.tray, windows::Win32::UI::WindowsAndMessaging::WM_APP + 4);
                }
                if matches!(ev, Event::Switched(..) | Event::Message(_)) {
                    s.pending = None;
                }
                s.events.push(ev);
                s.ctx.request_repaint()
            }
        }
        if scheduled
            .as_ref()
            .is_some_and(|(_, time)| time.elapsed() > Duration::from_millis(240))
        {
            let (p, _) = scheduled.take().unwrap();
            let result = match &p.2 {
                Some(root) => crate::apo::sync(root, &p.1, &p.0),
                None => p.0.export().map(|_| ()),
            };
            if result.is_err() && retries < 2 {
                retries += 1;
                scheduled = Some((p, Instant::now() + Duration::from_secs(1)));
            } else {
                if result.is_err() {
                    let mut s = shared.lock().unwrap();
                    s.events.push(Event::Message(
                        tr!(
                            "Could not update Zinc-EQ.txt",
                            "Не удалось обновить Zinc-EQ.txt"
                        )
                        .into(),
                    ));
                    s.ctx.request_repaint();
                }
                exported = Some(p);
            }
        }
        match rx.recv_timeout(Duration::from_millis(if visible {
            45
        } else if scheduled.is_some() {
            250
        } else {
            1500
        })) {
            Ok(cmd) => pending = Some(cmd),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            _ => (),
        }
    }
    drop(a);
    drop(e);
    unsafe { CoUninitialize() }
}

#[test]
fn previous_then_favorites() {
    let mut s = Snapshot {
        output: "A".into(),
        devices: ["A", "B", "C"]
            .into_iter()
            .map(|n| Device {
                id: n.into(),
                name: "Same name".into(),
            })
            .collect(),
        ..Default::default()
    };
    assert_eq!(s.next("B", &["C".into()]).as_deref(), Some("B"));
    assert_eq!(s.next("unplugged", &["C".into()]).as_deref(), Some("C"));
    assert_eq!(s.next("A", &[]).as_deref(), Some("B"));
    s.devices.truncate(1);
    assert_eq!(s.next("B", &[]), None);
}
#[test]
fn clamp_audio_values() {
    assert_eq!(pct(-0.2), 0);
    assert_eq!(pct(0.536), 54);
    assert_eq!(pct(1.1), 100);
}
