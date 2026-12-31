//! Finds a Windows "open file" window and hands it a file.

use std::path::Path;
use std::time::Duration;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

/// The "File name" box of a window that opens files. Save windows and folder pickers use other numbers, and we
/// never touch those: filling in a save window could overwrite the file.
const FILE_NAME: i32 = 1148;
const PATIENCE: u32 = 1000;
const TRIES: u32 = 3;

#[derive(Debug, PartialEq)]
pub enum Refused {
    NotAnUploadWindow,
    NotAFile,
    /// The window did not take the text, for example because its app runs as administrator.
    Ignored,
    /// It took the text but stayed open, for example because the app does not accept this kind of file.
    StillOpen,
}

unsafe fn is_class(hwnd: HWND, name: &str) -> bool {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize]) == name
}

/// The text field itself, which sits inside one or two combo boxes, or stands alone in old windows.
unsafe fn field(dialog: HWND) -> Option<HWND> {
    unsafe {
        if !is_class(dialog, "#32770") {
            return None;
        }
        let mut at = GetDlgItem(dialog, FILE_NAME);
        for inner in [w!("ComboBox"), w!("Edit")] {
            let next = FindWindowExW(at, std::ptr::null_mut(), inner, std::ptr::null());
            if !at.is_null() && !next.is_null() {
                at = next;
            }
        }
        (!at.is_null() && is_class(at, "Edit")).then_some(at)
    }
}

unsafe fn send(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> bool {
    unsafe { SendMessageTimeoutW(hwnd, msg, wp, lp, SMTO_ABORTIFHUNG, PATIENCE, std::ptr::null_mut()) != 0 }
}

pub fn takes_files(dialog: HWND) -> bool {
    unsafe { field(dialog).is_some() }
}

/// What is in the name box now. Nothing if the window does not let us read it: then we could not fill it in either.
pub fn typed(dialog: HWND) -> Option<Vec<u16>> {
    unsafe {
        let mut text = vec![0u16; 1024];
        send(field(dialog)?, WM_GETTEXT, text.len(), text.as_mut_ptr() as LPARAM).then(|| {
            text.truncate(text.iter().position(|&c| c == 0).unwrap_or(0));
            text
        })
    }
}

/// The part of the window that gets the keys.
pub fn focus(dialog: HWND) -> HWND {
    unsafe {
        let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..std::mem::zeroed() };
        GetGUIThreadInfo(GetWindowThreadProcessId(dialog, std::ptr::null_mut()), &mut info);
        info.hwndFocus
    }
}

/// Puts the file in the window and presses Open, but only once the window really shows that file.
/// Fine means the window has closed.
pub fn hand_over(dialog: HWND, file: &Path) -> Result<(), Refused> {
    use std::os::windows::ffi::OsStrExt;
    if !file.is_file() {
        return Err(Refused::NotAFile);
    }
    let path: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let field = field(dialog).ok_or(Refused::NotAnUploadWindow)?;
        let mut shown = vec![0u16; path.len() + 1];
        let told = send(field, WM_SETTEXT, 0, path.as_ptr() as LPARAM)
            && send(field, WM_GETTEXT, shown.len(), shown.as_mut_ptr() as LPARAM)
            && shown[..path.len()] == path[..];
        let open = GetDlgItem(dialog, IDOK);
        if !told || open.is_null() {
            return Err(Refused::Ignored);
        }
        // not a click on the button: Windows may ignore those while the window is not in front
        for _ in 0..TRIES {
            PostMessageW(dialog, WM_COMMAND, IDOK as WPARAM, open as LPARAM);
            for _ in 0..25 {
                std::thread::sleep(Duration::from_millis(20));
                if IsWindow(dialog) == 0 || IsWindowVisible(dialog) == 0 {
                    return Ok(());
                }
                // it is asking or telling the user something, so the rest is up to them
                if IsWindowEnabled(dialog) == 0 {
                    return Err(Refused::StillOpen);
                }
            }
        }
    }
    Err(Refused::StillOpen)
}
