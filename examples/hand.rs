//! For the tests: hands one file to the upload window of one program.
//! Usage: hand <process id> <file>. Only looks at that process, so it never touches other windows.

#[path = "../src/dialog.rs"]
#[allow(dead_code)]
mod dialog;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

struct Search {
    pid: u32,
    upload: HWND,
    dialogs: u32,
}

unsafe extern "system" fn visit(hwnd: HWND, found: LPARAM) -> i32 {
    unsafe {
        let found = &mut *(found as *mut Search);
        let (mut pid, mut class) = (0, [0u16; 8]);
        GetWindowThreadProcessId(hwnd, &mut pid);
        let n = GetClassNameW(hwnd, class.as_mut_ptr(), 8);
        if pid == found.pid && IsWindowVisible(hwnd) != 0 && String::from_utf16_lossy(&class[..n as usize]) == "#32770"
        {
            found.dialogs += 1;
            if dialog::takes_files(hwnd) {
                found.upload = hwnd;
            }
        }
        1
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, pid, file] = &args[..] else {
        eprintln!("usage: hand <process id> <file>");
        std::process::exit(2);
    };
    let mut found = Search { pid: pid.parse().unwrap_or(0), upload: std::ptr::null_mut(), dialogs: 0 };
    let start = std::time::Instant::now();
    unsafe { EnumWindows(Some(visit), &mut found as *mut _ as LPARAM) };
    let result = dialog::hand_over(found.upload, std::path::Path::new(file));
    println!("dialogs={} result={result:?} took={:?}", found.dialogs, start.elapsed());
    std::process::exit(result.is_err() as i32);
}
