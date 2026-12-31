//! Small pictures of files, from Windows, the same ones Explorer shows.

use crate::glass::Picture;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::core::HSTRING;

pub type Shelf = Arc<Mutex<Vec<Option<Picture>>>>;

/// OneDrive files that are only online. Making a picture of one would download it.
const ONLINE_ONLY: u32 = 0x0040_0000 | 0x0004_0000 | 0x1000;

/// Fills the shelf from another thread, because a picture of a film can take a while. Calls `ready` after each.
pub fn load(files: Vec<PathBuf>, size: (i32, i32), ready: impl Fn() + Send + 'static) -> Shelf {
    let shelf: Shelf = Arc::new(Mutex::new(files.iter().map(|_| None).collect()));
    let fill = shelf.clone();
    std::thread::spawn(move || unsafe {
        _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        for (i, file) in files.iter().enumerate() {
            if Arc::strong_count(&fill) == 1 {
                break; // the panel is gone
            }
            if let Some(p) = picture(file, size) {
                fill.lock().unwrap()[i] = Some(p);
                ready();
            }
        }
        CoUninitialize();
    });
    shelf
}

unsafe fn picture(file: &Path, size: (i32, i32)) -> Option<Picture> {
    unsafe {
        let online = std::fs::metadata(file).is_ok_and(|m| m.file_attributes() & ONLINE_ONLY != 0);
        let how = if online { SIIGBF_ICONONLY } else { SIIGBF_RESIZETOFIT };
        let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(file), None).ok()?;
        let bitmap = item.GetImage(SIZE { cx: size.0, cy: size.1 }, how).ok()?;
        let mut about = BITMAP::default();
        GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some(&mut about as *mut _ as _));
        let (w, h) = (about.bmWidth, about.bmHeight.abs());
        let mut pixels = vec![0u32; (w * h) as usize];
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let dc = CreateCompatibleDC(None);
        let rows = GetDIBits(dc, bitmap, 0, h as u32, Some(pixels.as_mut_ptr() as _), &mut info, DIB_RGB_COLORS);
        _ = DeleteDC(dc);
        _ = DeleteObject(bitmap.into());
        if rows == 0 {
            return None;
        }
        // photos often come without any alpha at all, which would make them invisible
        if pixels.iter().all(|p| p >> 24 == 0) {
            pixels.iter_mut().for_each(|p| *p |= 0xff00_0000);
        }
        Some(Picture { w: w as usize, h: h as usize, px: pixels })
    }
}
