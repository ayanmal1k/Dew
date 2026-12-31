//! The little drop next to the clock.

use crate::paint::Brush;
use crate::settings::{self, COUNT, FOLDERS, LABELS, wide};
use crate::sheet::canvas;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Something happened to the drop.
pub const TRAY: u32 = WM_APP + 3;
/// Enter or space on the drop. Not in the Windows library that we use.
pub const KEY_SELECT: u32 = NIN_SELECT | 1;
const QUIT: usize = COUNT + 1;

fn about(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, ..unsafe { std::mem::zeroed() } }
}

pub fn add(hwnd: HWND) {
    unsafe {
        let mut n = about(hwnd);
        n.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        n.uCallbackMessage = TRAY;
        n.hIcon = drop_icon(GetSystemMetrics(SM_CXSMICON));
        let tip = wide("Dew: your newest files for any upload window");
        n.szTip[..tip.len()].copy_from_slice(&tip);
        Shell_NotifyIconW(NIM_ADD, &n);
        n.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        Shell_NotifyIconW(NIM_SETVERSION, &n);
        DestroyIcon(n.hIcon);
    }
}

pub fn remove(hwnd: HWND) {
    unsafe { Shell_NotifyIconW(NIM_DELETE, &about(hwnd)) };
}

/// The middle of the drop, if it can be seen.
pub fn place(hwnd: HWND) -> Option<POINT> {
    unsafe {
        let id = NOTIFYICONIDENTIFIER {
            cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: hwnd,
            uID: 1,
            ..std::mem::zeroed()
        };
        let mut r = std::mem::zeroed();
        (Shell_NotifyIconGetRect(&id, &mut r) == 0)
            .then(|| POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 })
    }
}

/// Dew at this size, so that it is sharp on every screen. Icons want colours that are not multiplied by alpha.
fn drawn(side: i32) -> Vec<u32> {
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let (bitmap, bits) = canvas(dc, side, side);
        let old = SelectObject(dc, bitmap);
        let mut px = vec![0; (side * side) as usize];
        if let (Ok(brush), false) = (Brush::new(1.0), bits.is_null()) {
            _ = brush.on(dc, (side, side), || brush.icon(side as f32));
            GdiFlush();
            px = std::slice::from_raw_parts(bits, px.len()).to_vec();
        }
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        for p in &mut px {
            let a = *p >> 24;
            let c = |s: u32| ((*p >> s & 255) * 255 / a.max(1)).min(255) << s;
            *p = a << 24 | c(16) | c(8) | c(0);
        }
        px
    }
}

fn drop_icon(side: i32) -> HICON {
    unsafe {
        let color = CreateBitmap(side, side, 1, 32, drawn(side).as_ptr() as _);
        let mask = CreateBitmap(side, side, 1, 1, null());
        let icon = CreateIconIndirect(&ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color });
        DeleteObject(mask);
        DeleteObject(color);
        icon
    }
}

/// The same settings as an ordinary menu, which also works with a screen reader.
pub fn menu(hwnd: HWND, at: POINT) {
    unsafe {
        let menu = CreatePopupMenu();
        for (i, label) in LABELS.iter().enumerate() {
            let label = if i >= FOLDERS { format!("Look in {label}") } else { label.to_string() };
            let check = if settings::get(i) { MF_CHECKED } else { 0 };
            AppendMenuW(menu, MF_STRING | check, i + 1, wide(&label).as_ptr());
            if i + 1 == FOLDERS || i + 1 == COUNT {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            }
        }
        AppendMenuW(menu, MF_STRING, QUIT, wide("Quit Dew").as_ptr());
        SetForegroundWindow(hwnd); // otherwise the menu stays when the user clicks elsewhere
        match TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, at.x, at.y, 0, hwnd, null()) as usize
        {
            0 => {}
            QUIT => crate::quit(),
            i => _ = settings::flip(i - 1),
        }
        DestroyMenu(menu);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The icon of the program file, drawn by the same code as the rest.
    #[test]
    #[ignore = "writes dew.ico: cargo test icon_file -- --ignored"]
    fn icon_file() {
        let sides = [16, 20, 24, 32, 48, 64, 128];
        let (mut head, mut body) = (vec![0u8, 0, 1, 0, sides.len() as u8, 0], vec![]);
        for side in sides {
            let mask = vec![0u8; ((side + 31) / 32 * 4 * side) as usize];
            let size = 40 + side * side * 4 + mask.len() as i32;
            head.extend([side as u8, side as u8, 0, 0, 1, 0, 32, 0]);
            head.extend(size.to_le_bytes());
            head.extend((6 + 16 * sides.len() as i32 + body.len() as i32).to_le_bytes());
            for v in [40, side, side * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
                body.extend(v.to_le_bytes());
            }
            let px = drawn(side);
            px.chunks(side as usize).rev().flatten().for_each(|p| body.extend(p.to_le_bytes()));
            body.extend(mask);
        }
        head.extend(body);
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/dew.ico"), head).unwrap();
    }
}
