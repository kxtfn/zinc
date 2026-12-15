use super::*;
use std::sync::OnceLock;
use windows::Win32::{
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Input::KeyboardAndMouse::*, Shell::*},
};
static STATE: OnceLock<State> = OnceLock::new();
static RESTART: OnceLock<u32> = OnceLock::new();
static ICON: OnceLock<isize> = OnceLock::new();
static OSD: OnceLock<isize> = OnceLock::new();
const CALLBACK: u32 = WM_APP + 1;
pub fn icon() -> egui::IconData {
    let mut rgba = vec![];
    for y in 0i32..32 {
        for x in 0i32..32 {
            let bar = [(6, 5), (12, 10), (18, 7), (24, 12)]
                .iter()
                .any(|&(a, b)| (x - a).abs() <= 1 && (y - 16).abs() < b);
            rgba.extend(if bar {
                [255, 255, 255, 255]
            } else if (x - 16).abs().max(10).pow(2) + (y - 16).abs().max(10).pow(2) > 390 {
                [0, 0, 0, 0]
            } else {
                [63, 82, 218, 255]
            });
        }
    }
    egui::IconData {
        rgba,
        width: 32,
        height: 32,
    }
}
fn notify(h: HWND, op: NOTIFY_ICON_MESSAGE) -> bool {
    unsafe {
        let mut n = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: h,
            uID: 1,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            uCallbackMessage: CALLBACK,
            hIcon: HICON(*ICON.get().unwrap_or(&0) as _),
            ..Default::default()
        };
        let s = STATE.get().unwrap().lock().unwrap();
        let m = s
            .snap
            .master
            .as_ref()
            .map(|x| {
                if x.mute {
                    "Без звука".into()
                } else {
                    format!("{}%", x.level)
                }
            })
            .unwrap_or_default();
        let text = format!(
            "Zinc  •  {}  {}\nЛКМ: {}  •  Средняя: {}",
            s.snap.name(),
            m,
            if s.settings.swap {
                "смена выхода"
            } else {
                "панель"
            },
            if s.settings.swap {
                "панель"
            } else {
                "смена выхода"
            }
        );
        drop(s);
        for (dst, b) in n.szTip.iter_mut().take(126).zip(text.encode_utf16()) {
            *dst = b
        }
        Shell_NotifyIconW(op, &n).as_bool()
    }
}
fn position(h: HWND, osd: bool) {
    unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        let mut r = RECT::default();
        if GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut info).as_bool()
            && GetWindowRect(h, &mut r).is_ok()
        {
            let w = info.rcWork;
            let x = (w.right - (r.right - r.left) - 14).max(w.left);
            let y = if osd {
                w.top + 22
            } else {
                (w.bottom - (r.bottom - r.top) - 14).max(w.top)
            };
            let _ = SetWindowPos(
                h,
                None,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
}
pub fn show(state: &State, yes: bool) {
    unsafe {
        let mut s = state.lock().unwrap();
        s.visible = yes;
        let h = HWND(s.hwnd as _);
        s.ctx.request_repaint();
        if yes {
            s.send(Command::Refresh)
        }
        drop(s);
        if h.0.is_null() {
            return;
        }
        if yes {
            position(h, false);
            let _ = ShowWindow(h, SW_RESTORE);
            let _ = SetForegroundWindow(h);
        } else {
            let _ = ShowWindow(h, SW_HIDE);
        }
    }
}
fn menu(h: HWND, state: &State) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let snap = state.lock().unwrap().snap.clone();
        let _ = AppendMenuW(menu, MF_STRING, 1, w!("Открыть Zinc"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        for (i, d) in snap.devices.iter().enumerate() {
            let _ = AppendMenuW(
                menu,
                if d.id == snap.output {
                    MF_CHECKED
                } else {
                    MF_STRING
                },
                i + 10,
                &HSTRING::from(d.name.replace('&', "&&")),
            );
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, 2, w!("Предыдущий выход"));
        let _ = AppendMenuW(menu, MF_STRING, 3, w!("Включить / выключить звук"));
        let _ = AppendMenuW(menu, MF_STRING, 4, w!("Выйти из Zinc"));
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(h);
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            None,
            h,
            None,
        )
        .0;
        let _ = DestroyMenu(menu);
        let _ = PostMessageW(Some(h), WM_NULL, WPARAM(0), LPARAM(0));
        match id {
            1 => show(state, true),
            2 => state.lock().unwrap().toggle(),
            3 => volume(state, 0),
            4 => {
                show(state, true);
                let mut s = state.lock().unwrap();
                s.events.push(Event::Quit);
                s.ctx.request_repaint()
            }
            n if n >= 10 => {
                if let Some(d) = snap.devices.get(n as usize - 10) {
                    state.lock().unwrap().switch(d.id.clone(), false)
                }
            }
            _ => (),
        }
    }
}
fn volume(state: &State, dir: i32) {
    let s = state.lock().unwrap();
    if let Some(m) = &s.snap.master {
        let v = (m.level as i32 + dir * s.settings.step as i32).clamp(0, 100) as u8;
        s.send(Command::Write(
            s.snap.output.clone(),
            vec![(
                String::new(),
                (dir != 0).then_some(v),
                (dir == 0).then_some(!m.mute),
            )],
        ));
    }
}
fn keys(h: HWND, state: &State) {
    unsafe {
        let mut s = state.lock().unwrap();
        s.hotkeys.clear();
        for (i, k) in [
            b'Z',
            b'X',
            b'M',
            VK_UP.0 as u8,
            VK_DOWN.0 as u8,
            VK_LEFT.0 as u8,
            VK_RIGHT.0 as u8,
        ]
        .iter()
        .enumerate()
        {
            let _ = UnregisterHotKey(Some(h), i as i32 + 1);
            if s.settings.hotkeys
                && RegisterHotKey(
                    Some(h),
                    i as i32 + 1,
                    MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                    *k as u32,
                )
                .is_err()
            {
                s.hotkeys
                    .push_str(["Z ", "X ", "M ", "↑ ", "↓ ", "← ", "→ "][i]);
            }
        }
    }
}
unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let state = STATE.get().unwrap();
        if Some(&msg) == RESTART.get() {
            notify(h, NIM_ADD);
            return LRESULT(0);
        }
        match msg {
            CALLBACK => {
                let swap = state.lock().unwrap().settings.swap;
                match lp.0 as u32 {
                    WM_LBUTTONUP | WM_MBUTTONUP => {
                        if (lp.0 as u32 == WM_MBUTTONUP) ^ swap {
                            state.lock().unwrap().toggle()
                        } else {
                            let v = state.lock().unwrap().visible;
                            show(state, !v)
                        }
                    }
                    WM_RBUTTONUP => menu(h, state),
                    _ => (),
                }
            }
            WM_HOTKEY => match wp.0 {
                1 => {
                    let v = state.lock().unwrap().visible;
                    show(state, !v)
                }
                2 => state.lock().unwrap().toggle(),
                3 => volume(state, 0),
                4 => volume(state, 1),
                5 => volume(state, -1),
                6 | 7 => {
                    let mut pid = 0;
                    GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
                    if pid != 0 {
                        let s = state.lock().unwrap();
                        let step = s.settings.step as i32;
                        s.send(Command::Focus(pid, if wp.0 == 6 { -step } else { step }));
                    }
                }
                _ => (),
            },
            WM_TIMER if wp.0 == 2 => {
                if let Some(&v) = OSD.get() {
                    let _ = ShowWindow(HWND(v as _), SW_HIDE);
                }
                let _ = KillTimer(Some(h), 2);
            }
            WM_TIMER => {
                let ready = notify(h, NIM_MODIFY) || notify(h, NIM_ADD);
                let mut s = state.lock().unwrap();
                s.has_icon = ready;
                if !ready && !s.visible {
                    drop(s);
                    show(state, true)
                }
            }
            WM_CLOSE => {
                notify(h, NIM_DELETE);
                let _ = DestroyWindow(h);
            }
            WM_DESTROY => PostQuitMessage(0),
            m if m == WM_APP + 2 => show(state, true),
            m if m == WM_APP + 3 => keys(h, state),
            m if m == WM_APP + 4 => {
                if let Some(&v) = OSD.get() {
                    let popup = HWND(v as _);
                    let s = state.lock().unwrap();
                    let text = if wp.0 == 0 {
                        format!("Zinc    •    {}", s.snap.name())
                    } else {
                        "Zinc    •    Проверьте устройство".into()
                    };
                    drop(s);
                    let _ = SetWindowTextW(popup, &HSTRING::from(text));
                    position(popup, true);
                    let _ = ShowWindow(popup, SW_SHOWNOACTIVATE);
                    SetTimer(Some(h), 2, 1400, None);
                }
            }
            _ => return DefWindowProcW(h, msg, wp, lp),
        }
        LRESULT(0)
    }
}
pub fn post(h: isize, n: u32) {
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as _)), n, WPARAM(0), LPARAM(0));
        }
    }
}
pub fn run(state: State) {
    unsafe {
        let _ = STATE.set(state.clone());
        let Ok(module) = GetModuleHandleW(PCWSTR::null()) else {
            return;
        };
        let instance = HINSTANCE(module.0);
        let wc = WNDCLASSW {
            lpszClassName: w!("ZincTrayWindowV2"),
            hInstance: instance,
            lpfnWndProc: Some(proc),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return;
        }
        let Ok(h) = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            wc.lpszClassName,
            w!("Zinc tray"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        ) else {
            return;
        };
        let _ = RESTART.set(RegisterWindowMessageW(w!("TaskbarCreated")));
        let mut pixels = icon().rgba;
        for p in pixels.as_chunks_mut::<4>().0 {
            p.swap(0, 2)
        }
        let Ok(ic) = CreateIcon(
            Some(instance),
            32,
            32,
            1,
            32,
            [0; 128].as_ptr(),
            pixels.as_ptr(),
        ) else {
            return;
        };
        let _ = ICON.set(ic.0 as isize);
        let icon_ready = notify(h, NIM_ADD);
        state.lock().unwrap().has_icon = icon_ready;
        if let Ok(p) = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            w!("STATIC"),
            w!("Zinc"),
            WS_POPUP | WS_BORDER | WINDOW_STYLE(0x201),
            0,
            0,
            380,
            46,
            None,
            None,
            Some(instance),
            None,
        ) {
            let _ = OSD.set(p.0 as isize);
        }
        state.lock().unwrap().tray = h.0 as isize;
        keys(h, &state);
        SetTimer(Some(h), 1, 1800, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = DestroyIcon(ic);
    }
}
