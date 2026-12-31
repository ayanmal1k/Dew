//! A piece of glass on the screen: a window without a frame that shows what is behind it.

use crate::glass::{Pane, Picture, glass};
use crate::paint::{ABOVE, BELOW, Brush, ROUND, SIDE};
use crate::settings::named;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

/// The part of a screen that windows may use, and how large things are there.
#[derive(Clone, Copy)]
pub struct Screen {
    pub work: RECT,
    pub scale: f32,
}

impl Screen {
    pub fn of(monitor: HMONITOR) -> Self {
        unsafe {
            let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
            GetMonitorInfoW(monitor, &mut about);
            let (mut dpi, mut same) = (96, 96);
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
            Self { work: about.rcWork, scale: dpi as f32 / 96.0 }
        }
    }

    pub fn px(&self, v: f32) -> i32 {
        (v * self.scale).round() as i32
    }
}

pub struct Sheet {
    pub hwnd: HWND,
    pub brush: Brush,
    place: POINT,
    size: SIZE,
    pane: (f32, f32),
    scale: f32,
    glass: Picture,
    dc: HDC,
    bitmap: HBITMAP,
    bits: *mut u32,
}

impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            DeleteDC(self.dc);
            DeleteObject(self.bitmap);
            // this also gives borrowed keys back
            DestroyWindow(self.hwnd);
        }
    }
}

pub fn register(name: &str, on_message: WNDPROC) {
    let name = named(name);
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: on_message,
            lpszClassName: name.as_ptr(),
            hInstance: GetModuleHandleW(null()),
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            ..std::mem::zeroed()
        });
    }
}

impl Sheet {
    /// `pane` is the size of the glass in design units; `left` and `top` are where it goes, in pixels.
    pub fn new(class: &str, style: u32, screen: Screen, (left, top): (i32, i32), pane: (f32, f32)) -> Option<Self> {
        unsafe {
            let px = |v| screen.px(v);
            let place = POINT { x: left - px(SIDE), y: top - px(ABOVE) };
            let size = SIZE { cx: px(pane.0 + 2.0 * SIDE), cy: px(ABOVE + pane.1 + BELOW) };
            let desktop = GetDC(null_mut());
            let dc = CreateCompatibleDC(desktop);
            let (bitmap, bits) = canvas(dc, size.cx, size.cy);
            SelectObject(dc, bitmap);
            BitBlt(dc, 0, 0, size.cx, size.cy, desktop, place.x, place.y, SRCCOPY);
            ReleaseDC(null_mut(), desktop);
            GdiFlush();
            let brush = Brush::new(screen.scale);
            if bits.is_null() || brush.is_err() {
                DeleteDC(dc);
                DeleteObject(bitmap);
                return None;
            }
            let (w, h) = (size.cx as usize, size.cy as usize);
            let behind = Picture { w, h, px: std::slice::from_raw_parts(bits, w * h).to_vec() };
            let shape = Pane {
                x: px(SIDE) as f32,
                y: px(ABOVE) as f32,
                w: px(pane.0) as f32,
                h: px(pane.1) as f32,
                round: ROUND * screen.scale,
            };
            let glass = glass(&behind, shape, screen.scale);
            let (class, me) = (named(class), GetModuleHandleW(null()));
            let style = style | WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
            let (x, y) = (place.x, place.y);
            let hwnd = CreateWindowExW(
                style,
                class.as_ptr(),
                w!("Dew"),
                WS_POPUP,
                x,
                y,
                size.cx,
                size.cy,
                null_mut(),
                null_mut(),
                me,
                null(),
            );
            Some(Self { hwnd, brush: brush.unwrap(), place, size, pane, scale: screen.scale, glass, dc, bitmap, bits })
        }
    }

    /// Shows the glass with something drawn on it. `shown` goes from 0, invisible, to 1.
    pub fn show(&self, shown: f32, what: impl FnOnce(&Brush) -> windows::core::Result<()>) {
        unsafe {
            std::ptr::copy_nonoverlapping(self.glass.px.as_ptr(), self.bits, self.glass.px.len());
            _ = self.brush.on(self.dc, (self.size.cx, self.size.cy), || what(&self.brush));
            GdiFlush();
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: (shown * 255.0) as u8,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let from = POINT { x: 0, y: 0 };
            UpdateLayeredWindow(self.hwnd, null_mut(), &self.place, &self.size, self.dc, &from, 0, &blend, ULW_ALPHA);
        }
    }

    /// From a point of the window to design units.
    pub fn units(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }

    pub fn is_on_glass(&self, screen: POINT) -> bool {
        let (x, y) = self.units(screen.x - self.place.x, screen.y - self.place.y);
        (SIDE..SIDE + self.pane.0).contains(&x) && (ABOVE..ABOVE + self.pane.1).contains(&y)
    }
}

/// An empty picture that both Windows and we can draw on.
pub unsafe fn canvas(dc: HDC, w: i32, h: i32) -> (HBITMAP, *mut u32) {
    unsafe {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..std::mem::zeroed()
            },
            ..std::mem::zeroed()
        };
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        (bitmap, bits as *mut u32)
    }
}
