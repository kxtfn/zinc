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
pub(super) const CALLBACK: u32 = WM_APP + 1;
pub fn icon() -> egui::IconData {
    let rgba = crate::logo::rasterize(32);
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
                    tr!("Muted", "Без звука").into()
                } else {
                    format!("{}%", x.level)
                }
            })
            .unwrap_or_default();
        let text = tr_fmt!(
            "Zinc  •  {}  {}\nLeft: {}  •  Middle: {}",
            "Zinc  •  {}  {}\nЛКМ: {}  •  Средняя: {}",
            s.snap.name(),
            m,
            if s.settings.swap {
                tr!("switch output", "смена выхода")
            } else {
                tr!("mixer", "панель")
            },
            if s.settings.swap {
                tr!("mixer", "панель")
            } else {
                tr!("switch output", "смена выхода")
            }
        );
        drop(s);
        for (dst, b) in n.szTip.iter_mut().take(126).zip(text.encode_utf16()) {
            *dst = b
        }
        Shell_NotifyIconW(op, &n).as_bool()
    }
}
fn cursor_area() -> Option<RECT> {
    unsafe {
        let mut p = POINT::default();
        // If the input desktop is unavailable, (0,0) belongs to the primary monitor.
        let _ = GetCursorPos(&mut p);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut info)
            .as_bool()
            .then_some(info.rcWork)
    }
}
fn corner(area: RECT, r: RECT) -> (i32, i32) {
    (
        (area.right - r.right + r.left - 14).max(area.left),
        (area.bottom - r.bottom + r.top - 14).max(area.top),
    )
}
fn position(h: HWND, area: RECT, osd: bool) {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() {
            return;
        }
        let (x, mut y) = corner(area, r);
        if osd {
            y = area.top + 22;
        }
        if (x, y) != (r.left, r.top) {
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
/// Keep the corner fixed across automatic height changes, but release it on a manual move.
#[derive(Default)]
pub struct Anchor(Option<(RECT, RECT)>);
impl Anchor {
    pub fn update(&mut self, h: HWND, requested: Option<RECT>) {
        let area = if let Some(work) = requested {
            work
        } else if let Some((work, last)) = self.0 {
            let mut r = RECT::default();
            unsafe {
                if IsIconic(h).as_bool() || GetWindowRect(h, &mut r).is_err() {
                    return;
                }
                if IsZoomed(h).as_bool() || (r.left, r.top) != (last.left, last.top) {
                    self.0 = None;
                    return;
                }
            }
            if r == last {
                return;
            }
            work
        } else {
            return;
        };
        position(h, area, false);
        let mut r = RECT::default();
        if unsafe { GetWindowRect(h, &mut r) }.is_ok() {
            self.0 = Some((area, r));
        }
    }
}
#[test]
fn respects_work_area_on_left_monitor() {
    let area = RECT {
        left: -1920,
        top: 40,
        right: 0,
        bottom: 1040,
    };
    let mut r = RECT {
        left: 100,
        top: 100,
        right: 600,
        bottom: 500,
    };
    assert_eq!(corner(area, r), (-514, 626));
    r.bottom += 150;
    assert_eq!(corner(area, r), (-514, 476));
    r.bottom = 1500;
    assert_eq!(corner(area, r), (-514, 40));
}
pub fn show(state: &State, yes: bool) {
    unsafe {
        let area = if yes { cursor_area() } else { None };
        let mut s = state.lock().unwrap();
        s.tray_area = area;
        s.visible = yes;
        if yes && let Some(w) = s.wake.take() {
            let _ = w.send(());
        }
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
            if let Some(work) = area {
                position(h, work, false);
            }
            let _ = ShowWindow(h, SW_RESTORE);
            if let Some(work) = area {
                position(h, work, false);
            }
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
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            1,
            &HSTRING::from(tr!("Open Zinc", "Открыть Zinc")),
        );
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
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            2,
            &HSTRING::from(tr!("Previous output", "Предыдущий выход")),
        );
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            3,
            &HSTRING::from(tr!("Toggle mute", "Включить / выключить звук")),
        );
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            4,
            &HSTRING::from(tr!("Quit Zinc", "Выйти из Zinc")),
        );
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
                state.lock().unwrap().events.push(Event::Quit);
                show(state, true);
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
        s.hotkeys = [false; 7];
        s.mute_fallback = false;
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
            if s.settings.hotkeys {
                let register = |code| {
                    RegisterHotKey(
                        Some(h),
                        i as i32 + 1,
                        MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                        code,
                    )
                    .is_ok()
                };
                s.hotkeys[i] = register(*k as u32);
                if *k == b'M' && !s.hotkeys[i] && register(VK_F9.0.into()) {
                    s.hotkeys[i] = true;
                    s.mute_fallback = true;
                }
            }
        }
    }
}
// Install only during a notification area hover. Keep shell calls, audio I/O
// and locks out of the mouse callback.
const TRAY_WHEEL: u32 = WM_APP + 5;
const HOVER_TIMER: usize = 3;
#[derive(Clone, Copy)]
struct Hover {
    hook: HHOOK,
    hwnd: HWND,
    rect: RECT,
    remainder: i32,
}
thread_local! {
    // Rust 1.100 also checks the generated TLS wrapper on Windows.
    #[allow(clippy::missing_const_for_thread_local)]
    static HOVER: std::cell::Cell<Option<Hover>> = const { std::cell::Cell::new(None) };
}
fn inside(r: RECT, p: POINT) -> bool {
    (r.left..r.right).contains(&p.x) && (r.top..r.bottom).contains(&p.y)
}
fn detents(remainder: &mut i32, delta: i32) -> i32 {
    *remainder += delta;
    let n = *remainder / 120;
    *remainder %= 120;
    n
}
fn stop_hover() {
    if let Some(h) = HOVER.take() {
        unsafe {
            let _ = KillTimer(Some(h.hwnd), HOVER_TIMER);
            let _ = UnhookWindowsHookEx(h.hook);
        }
    }
}
fn icon_under_cursor(hwnd: HWND) -> Option<RECT> {
    let id = NOTIFYICONIDENTIFIER {
        cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as _,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    unsafe {
        let rect = Shell_NotifyIconGetRect(&id).ok()?;
        let mut p = POINT::default();
        GetCursorPos(&mut p).ok()?;
        inside(rect, p).then_some(rect)
    }
}
fn start_hover(hwnd: HWND) {
    if HOVER.get().is_some() {
        return;
    }
    let Some(rect) = icon_under_cursor(hwnd) else {
        return;
    };
    unsafe {
        let Ok(module) = GetModuleHandleW(PCWSTR::null()) else {
            return;
        };
        let Ok(hook) =
            SetWindowsHookExW(WH_MOUSE_LL, Some(wheel_hook), Some(HINSTANCE(module.0)), 0)
        else {
            return;
        };
        HOVER.set(Some(Hover {
            hook,
            hwnd,
            rect,
            remainder: 0,
        }));
        if SetTimer(Some(hwnd), HOVER_TIMER, 150, None) == 0 {
            stop_hover();
        }
    }
}
unsafe extern "system" fn wheel_hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if code == 0
            && wp.0 as u32 == WM_MOUSEWHEEL
            && let Some(mut hover) = HOVER.get()
        {
            let e = &*(lp.0 as *const MSLLHOOKSTRUCT);
            if inside(hover.rect, e.pt) {
                let delta = (e.mouseData >> 16) as i16 as i32;
                let n = detents(&mut hover.remainder, delta);
                HOVER.set(Some(hover));
                let fine = GetAsyncKeyState(VK_SHIFT.0 as i32) < 0;
                if n == 0
                    || PostMessageW(
                        Some(hover.hwnd),
                        TRAY_WHEEL,
                        WPARAM(fine as usize),
                        LPARAM(n as isize),
                    )
                    .is_ok()
                {
                    return LRESULT(1);
                }
            }
        }
        CallNextHookEx(None, code, wp, lp)
    }
}
#[test]
fn tray_wheel_handles_fractional_steps_and_reversal() {
    let mut remainder = 0;
    for (delta, expected) in [(30, 0), (90, 1), (-60, 0), (60, 0), (-360, -3), (240, 2)] {
        assert_eq!(detents(&mut remainder, delta), expected);
    }
}
#[test]
fn tray_hit_test_excludes_adjacent_icons() {
    let rect = RECT {
        left: -40,
        top: 50,
        right: -20,
        bottom: 70,
    };
    assert!(inside(rect, POINT { x: -40, y: 50 }));
    assert!(!inside(rect, POINT { x: -20, y: 60 }));
    assert!(!inside(rect, POINT { x: -32, y: 70 }));
}
unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let state = STATE.get().unwrap();
        if Some(&msg) == RESTART.get() {
            stop_hover();
            notify(h, NIM_ADD);
            return LRESULT(0);
        }
        match msg {
            CALLBACK => {
                let (swap, disabled) = {
                    let s = state.lock().unwrap();
                    (s.settings.swap, s.settings.disable_tray_wheel)
                };
                if lp.0 as u32 == WM_MOUSEMOVE {
                    if !disabled {
                        start_hover(h);
                    }
                    return LRESULT(0);
                }
                stop_hover();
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
            m if m == TRAY_WHEEL => {
                let s = state.lock().unwrap();
                if !s.settings.disable_tray_wheel {
                    let step = if wp.0 != 0 { 1 } else { s.settings.step as i32 };
                    s.send(Command::Wheel(s.snap.output.clone(), lp.0 as i32 * step));
                }
            }
            WM_TIMER if wp.0 == HOVER_TIMER => {
                if let Some(mut hover) = HOVER.get()
                    && let Some(rect) = icon_under_cursor(h)
                    && !state.lock().unwrap().settings.disable_tray_wheel
                {
                    hover.rect = rect;
                    HOVER.set(Some(hover));
                } else {
                    stop_hover();
                }
            }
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
                if !ready && !s.visible && s.wake.is_none() {
                    drop(s);
                    show(state, true)
                }
            }
            WM_CLOSE => {
                stop_hover();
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
                    let area = cursor_area();
                    if let Some(work) = area {
                        position(popup, work, true);
                    }
                    osd::update(popup, &s);
                    drop(s);
                    if let Some(work) = area {
                        position(popup, work, true);
                    }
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
        if let Some(p) = osd::create(instance) {
            let _ = OSD.set(p.0 as isize);
        }
        state.lock().unwrap().tray = h.0 as isize;
        keys(h, &state);
        SetTimer(Some(h), 1, 1800, None);
        if std::env::var("ZINC_UI_TEST").as_deref() == Ok("docs")
            && state.lock().unwrap().wake.is_some()
        {
            let _ = PostMessageW(Some(h), CALLBACK, WPARAM(1), LPARAM(WM_LBUTTONUP as isize));
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = DestroyIcon(ic);
    }
}
