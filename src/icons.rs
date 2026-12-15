//! Win32 icons rendered off the UI thread, using Iridium's two-pass alpha conversion.
use eframe::egui;
use std::{
    collections::HashMap,
    sync::mpsc::{Receiver, Sender, channel},
};
use windows::{
    Win32::{
        Graphics::Gdi::*,
        UI::{Shell::ExtractIconExW, WindowsAndMessaging::*},
    },
    core::HSTRING,
};
pub struct IconRgba {
    pub width: u32,
    pub height: u32,
    /// RGBA, not premultiplied.
    pub rgba: Vec<u8>,
}

/// Renders the icon on black and on white and derives straight alpha from the difference.
/// Works for every icon format (32-bit alpha, masks, low color) without reading its bitmaps.
unsafe fn rgba(icon: HICON) -> Option<IconRgba> {
    // SAFETY: `icon` is valid; the DIB section, the DC and the selection are released below;
    // `bits` points to w*h*4 bytes owned by the DIB section while it exists.
    unsafe {
        let mut ii = ICONINFO::default();
        GetIconInfo(icon, &mut ii).ok()?;
        let mut bm = BITMAP::default();
        let src = if ii.hbmColor.is_invalid() {
            ii.hbmMask
        } else {
            ii.hbmColor
        };
        GetObjectW(
            src.into(),
            std::mem::size_of::<BITMAP>() as i32,
            Some((&raw mut bm).cast()),
        );
        let w = bm.bmWidth.clamp(1, 256);
        let h = if ii.hbmColor.is_invalid() {
            bm.bmHeight / 2
        } else {
            bm.bmHeight
        }
        .clamp(1, 256);
        if !ii.hbmColor.is_invalid() {
            let _ = DeleteObject(ii.hbmColor.into());
        }
        if !ii.hbmMask.is_invalid() {
            let _ = DeleteObject(ii.hbmMask.into());
        }
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = CreateCompatibleDC(None);
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let Ok(dib) = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(dc);
            return None;
        };
        let old = SelectObject(dc, dib.into());
        let n = (w * h * 4) as usize;
        let pass = |fill: u8| -> Option<Vec<u8>> {
            std::ptr::write_bytes(bits.cast::<u8>(), fill, n);
            DrawIconEx(dc, 0, 0, icon, w, h, 0, None, DI_NORMAL).ok()?;
            let _ = GdiFlush();
            Some(std::slice::from_raw_parts(bits.cast::<u8>(), n).to_vec())
        };
        let black = pass(0);
        let white = pass(255);
        SelectObject(dc, old);
        let _ = DeleteObject(dib.into());
        let _ = DeleteDC(dc);
        let (black, white) = (black?, white?);
        let mut px = vec![0u8; n];
        for i in (0..n).step_by(4) {
            // alpha = 1 - (white - black); color = black / alpha (both BGR).
            let a = 255 - (white[i + 1] as i32 - black[i + 1] as i32).clamp(0, 255);
            px[i + 3] = a as u8;
            if a > 0 {
                for (k, c) in [(0, 2), (1, 1), (2, 0)] {
                    px[i + k] = ((black[i + c] as i32 * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        Some(IconRgba {
            width: w as u32,
            height: h as u32,
            rgba: px,
        })
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryDosDeviceW(name: *const u16, buf: *mut u16, len: u32) -> u32;
}
pub fn path_for(key: &str) -> Option<String> {
    if key == "system" {
        return Some(format!(
            "{}/System32/SndVol.exe",
            std::env::var("WINDIR").ok()?
        ));
    }
    let raw = key.split_once('|').map_or(key, |(_, tail)| tail);
    let end = raw.to_ascii_lowercase().find(".exe")? + 4;
    let path = &raw[..end];
    if path.starts_with(r"\Device\HarddiskVolume") {
        let mut buf = [0u16; 1024];
        for drive in b'A'..=b'Z' {
            let name = [drive as u16, 58, 0];
            if unsafe { QueryDosDeviceW(name.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } == 0 {
                continue;
            }
            let prefix = String::from_utf16_lossy(&buf[..buf.iter().position(|v| *v == 0)?]);
            if let Some(tail) = path.strip_prefix(&prefix)
                && tail.starts_with('\\')
            {
                return Some(format!("{}:{tail}", drive as char));
            }
        }
        return None;
    }
    if path.as_bytes().get(1) != Some(&b':') || !std::path::Path::new(path).is_absolute() {
        return None;
    }
    Some(path.to_owned())
}
fn extract(key: &str) -> Option<IconRgba> {
    let path = path_for(key)?;
    let mut icon = HICON::default();
    unsafe {
        ExtractIconExW(&HSTRING::from(path), 0, Some(&mut icon), None, 1);
        if icon.is_invalid() {
            return None;
        }
        let result = rgba(icon);
        let _ = DestroyIcon(icon);
        result
    }
}
pub struct Cache {
    tx: Sender<String>,
    rx: Receiver<(String, Option<IconRgba>)>,
    items: HashMap<String, Option<egui::TextureHandle>>,
}
impl Cache {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, requests) = channel::<String>();
        let (reply, rx) = channel();
        std::thread::spawn(move || {
            for key in requests {
                let bitmap = extract(&key);
                if reply.send((key, bitmap)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self {
            tx,
            rx,
            items: HashMap::new(),
        }
    }
    pub fn texture(&mut self, ui: &egui::Ui, key: &str) -> Option<egui::TextureId> {
        while let Ok((k, bitmap)) = self.rx.try_recv() {
            if let Some(b) = bitmap
                && let Some(slot) = self.items.get_mut(&k)
            {
                *slot = Some(ui.ctx().load_texture(
                    "session icon",
                    egui::ColorImage::from_rgba_unmultiplied(
                        [b.width as usize, b.height as usize],
                        &b.rgba,
                    ),
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
        if !self.items.contains_key(key) {
            if self.items.len() >= 512 {
                self.items.clear()
            }
            self.items.insert(key.into(), None);
            let _ = self.tx.send(key.into());
        }
        self.items.get(key)?.as_ref().map(|t| t.id())
    }
}
#[test]
fn session_path() {
    assert_eq!(
        path_for("endpoint|C:/Apps/Player.exe%b123").as_deref(),
        Some("C:/Apps/Player.exe")
    );
    assert_eq!(path_for("//server/share/file.exe"), None)
}
#[test]
fn system_icon() {
    let b = extract("system").unwrap();
    assert!(b.rgba.as_chunks::<4>().0.iter().any(|c| c[3] > 0))
}
