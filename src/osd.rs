//! A non-activating device notification. All fonts, brushes and DCs live on the tray thread.
use super::*;
use egui::Color32;
use std::cell::RefCell;
use windows::Win32::Graphics::Gdi::*;
#[link(name = "user32")]
unsafe extern "system" {
    fn GetDpiForWindow(hwnd: HWND) -> u32;
}
#[derive(Default)]
struct Card {
    title: String,
    level: Option<u8>,
    mute: bool,
    dark: bool,
    instrument: bool,
}
thread_local! {static CARD: RefCell<Card>=RefCell::default();}
fn color(c: Color32) -> COLORREF {
    COLORREF(u32::from_le_bytes([c.r(), c.g(), c.b(), 0]))
}
fn paint(dc: HDC, card: &Card, width: i32) {
    let t = match (card.dark, card.instrument) {
        (true, true) => theme::OLD_DARK,
        (true, false) => theme::DARK,
        (false, true) => theme::OLD_LIGHT,
        _ => theme::LIGHT,
    };
    let px = |n: i32| (n * width + 150) / 300;
    let bounds = |l, t, r, b| RECT {
        left: px(l),
        top: px(t),
        right: px(r),
        bottom: px(b),
    };
    let fill = |r: RECT, c| unsafe {
        let brush = CreateSolidBrush(color(c));
        FillRect(dc, &r, brush);
        let _ = DeleteObject(brush.into());
    };
    let text = |label: &str, mut r: RECT, face: PCWSTR, size: i32, weight: i32, c, align| unsafe {
        let f = CreateFontW(
            -px(size),
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            0,
            face,
        );
        let old = SelectObject(dc, f.into());
        SetTextColor(dc, color(c));
        SetBkMode(dc, TRANSPARENT);
        let mut chars: Vec<_> = label.encode_utf16().collect();
        DrawTextW(
            dc,
            &mut chars,
            &mut r,
            DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX | align,
        );
        SelectObject(dc, old);
        let _ = DeleteObject(f.into());
    };
    fill(bounds(0, 0, 300, 64), t.line);
    fill(bounds(1, 1, 299, 63), t.bg);
    fill(bounds(10, 12, 50, 52), t.sel);
    let headset =
        card.title.to_lowercase().contains("head") || card.title.to_lowercase().contains("науш");
    let sym = if card.mute {
        "\u{e74f}"
    } else if headset {
        "\u{e7f6}"
    } else {
        "\u{e767}"
    };
    text(
        sym,
        bounds(10, 12, 50, 52),
        w!("Segoe MDL2 Assets"),
        20,
        400,
        t.accent,
        DT_CENTER,
    );
    text(
        tr!("AUDIO OUTPUT", "ВЫХОД ЗВУКА"),
        bounds(62, 5, 220, 23),
        w!("Segoe UI"),
        10,
        600,
        t.weak,
        DT_LEFT,
    );
    text(
        &card.title,
        bounds(62, 20, 236, 45),
        w!("Segoe UI"),
        15,
        600,
        t.text,
        DT_LEFT,
    );
    let pct = if card.mute {
        tr!("Off", "Выкл").into()
    } else {
        card.level.map_or("—".into(), |v| format!("{v}%"))
    };
    text(
        &pct,
        bounds(237, 19, 287, 45),
        w!("Consolas"),
        15,
        600,
        if card.mute { t.red } else { t.accent },
        DT_RIGHT,
    );
    fill(bounds(62, 49, 287, 53), t.side);
    if let Some(value) = card.level
        && !card.mute
    {
        fill(
            bounds(62, 49, 62 + 225 * i32::from(value) / 100, 53),
            t.accent,
        )
    }
}
unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut ps);
                let mut r = RECT::default();
                let _ = GetClientRect(h, &mut r);
                let mem = CreateCompatibleDC(Some(dc));
                let bmp = CreateCompatibleBitmap(dc, r.right, r.bottom);
                let old = SelectObject(mem, bmp.into());
                CARD.with(|c| paint(mem, &c.borrow(), r.right));
                let _ = BitBlt(dc, 0, 0, r.right, r.bottom, Some(mem), 0, 0, SRCCOPY);
                SelectObject(mem, old);
                let _ = DeleteObject(bmp.into());
                let _ = DeleteDC(mem);
                let _ = EndPaint(h, &ps);
                LRESULT(0)
            }
            _ => DefWindowProcW(h, msg, wp, lp),
        }
    }
}
pub fn create(instance: HINSTANCE) -> Option<HWND> {
    unsafe {
        let class = WNDCLASSW {
            lpszClassName: w!("ZincOutputCard"),
            lpfnWndProc: Some(proc),
            hInstance: instance,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return None;
        }
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT,
            class.lpszClassName,
            w!("Zinc"),
            WS_POPUP,
            0,
            0,
            300,
            64,
            None,
            None,
            Some(instance),
            None,
        )
        .ok()
    }
}
pub fn update(h: HWND, s: &Shared) {
    unsafe {
        CARD.replace(Card {
            title: ui::short_name(s.snap.name()),
            level: s.snap.master.as_ref().map(|m| m.level),
            mute: s.snap.master.as_ref().is_some_and(|m| m.mute),
            dark: s.settings.dark,
            instrument: s.settings.instrument,
        });
        let dpi = GetDpiForWindow(h).max(96) as i32;
        let (w, height, r) = (300 * dpi / 96, 64 * dpi / 96, 14 * dpi / 96);
        let _ = SetWindowPos(
            h,
            None,
            0,
            0,
            w,
            height,
            SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
        );
        let region = CreateRoundRectRgn(0, 0, w + 1, height + 1, r, r);
        if SetWindowRgn(h, Some(region), false) == 0 {
            let _ = DeleteObject(region.into());
        }
        let _ = InvalidateRect(Some(h), None, false);
    }
}
#[test]
fn preview() {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: 300,
                biHeight: -64,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let bmp = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
        let old = SelectObject(dc, bmp.into());
        for dark in [false, true] {
            paint(
                dc,
                &Card {
                    title: "Realtek".into(),
                    level: Some(42),
                    dark,
                    ..Default::default()
                },
                300,
            );
            let _ = GdiFlush();
            let pixels = std::slice::from_raw_parts_mut(bits.cast::<u8>(), 300 * 64 * 4);
            for p in pixels.as_chunks_mut::<4>().0 {
                p.swap(0, 2);
                p[3] = 255;
            }
            assert_ne!(
                &pixels[0..3],
                &pixels[300 * 32 * 4 + 15 * 4..300 * 32 * 4 + 15 * 4 + 3]
            );
            if std::env::var_os("ZINC_RENDER_OSD").is_some() {
                image::save_buffer(
                    format!("target/osd-{dark}.png"),
                    pixels,
                    300,
                    64,
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
        }
        SelectObject(dc, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
    }
}
