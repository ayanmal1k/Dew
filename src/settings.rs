//! What the user can switch on and off. Kept in a small text file, except for starting with Windows, which Windows
//! itself remembers.

use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows_sys::Win32::System::Registry::*;
use windows_sys::core::w;

pub const BY_ITSELF: usize = 0;
pub const AT_START: usize = 1;
/// Downloads, and then Screenshots and Desktop.
pub const FOLDERS: usize = 2;
pub const COUNT: usize = 5;

pub const LABELS: [&str; COUNT] = ["Open by itself", "Start with Windows", "Downloads", "Screenshots", "Desktop"];
const KEYS: [&str; COUNT] = ["open_by_itself", "", "downloads", "screenshots", "desktop"];
static ON: [AtomicBool; COUNT] = [const { AtomicBool::new(true) }; COUNT];

const RUN: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
/// Where the Startup page of Task Manager and of Settings writes that the user switched something off.
const APPROVED: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");

/// The tests set this to a folder of their own, so that they meet neither the user's settings nor a running Dew.
pub fn test() -> Option<PathBuf> {
    std::env::var_os("DEW_TEST").map(PathBuf::from)
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// A name that Windows knows us by. Another one in tests.
pub fn named(name: &str) -> Vec<u16> {
    wide(&format!("{name}{}", if test().is_some() { "Test" } else { "" }))
}

fn file() -> Option<PathBuf> {
    let folder = test().or_else(|| Some(PathBuf::from(std::env::var_os("APPDATA")?).join("Dew")))?;
    Some(folder.join("settings.txt"))
}

fn read(text: &str) {
    for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
        if let Some(i) = KEYS.iter().position(|k| !k.is_empty() && *k == key.trim()) {
            ON[i].store(value.trim() != "no", Relaxed);
        }
    }
}

fn write() -> String {
    let line = |i: usize| format!("{}={}\n", KEYS[i], if ON[i].load(Relaxed) { "yes" } else { "no" });
    (0..COUNT).filter(|&i| i != AT_START).map(line).collect()
}

pub fn load() {
    if let Some(text) = file().and_then(|f| std::fs::read_to_string(f).ok()) {
        read(&text);
    }
    // the program may have been moved since
    if starts() {
        set_start(true);
    }
}

pub fn get(which: usize) -> bool {
    if which == AT_START { starts() } else { ON[which].load(Relaxed) }
}

/// False if it could not be saved.
pub fn flip(which: usize) -> bool {
    if which == AT_START {
        return set_start(!starts());
    }
    ON[which].fetch_xor(true, Relaxed);
    let Some(file) = file() else { return false };
    _ = std::fs::create_dir_all(file.parent().unwrap());
    std::fs::write(file, write()).is_ok()
}

fn starts() -> bool {
    let name = named("Dew");
    unsafe {
        let there =
            RegGetValueW(HKEY_CURRENT_USER, RUN, name.as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut());
        let (mut state, mut size) = ([0u8; 12], 12);
        let at = state.as_mut_ptr() as _;
        RegGetValueW(HKEY_CURRENT_USER, APPROVED, name.as_ptr(), RRF_RT_REG_BINARY, null_mut(), at, &mut size);
        there == 0 && state[0] & 1 == 0
    }
}

fn set_start(on: bool) -> bool {
    let name = named("Dew");
    unsafe {
        if !on {
            return RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, name.as_ptr()) == 0;
        }
        let Ok(me) = std::env::current_exe() else { return false };
        let line = wide(&format!("\"{}\" --quiet", me.display()));
        let size = line.len() as u32 * 2;
        RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED, name.as_ptr());
        RegSetKeyValueW(HKEY_CURRENT_USER, RUN, name.as_ptr(), REG_SZ, line.as_ptr() as _, size) == 0
    }
}

/// Leaves nothing behind when Dew is removed.
pub fn forget() {
    set_start(false);
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED, named("Dew").as_ptr()) };
    if let Some(file) = file() {
        _ = std::fs::remove_file(&file);
        // only if nothing else is in it
        _ = std::fs::remove_dir(file.parent().unwrap());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_and_nonsense_is_ignored() {
        read("open_by_itself = no\nscreenshots=no\nwhat=no\n=no\n\u{0}garbage");
        assert_eq!([0, 2, 3, 4].map(get), [false, true, false, true]);
        let saved = write();
        read("open_by_itself=yes\nscreenshots=yes\ndesktop=no");
        assert_eq!([0, 2, 3, 4].map(get), [true, true, true, false]);
        read(&saved);
        assert_eq!([0, 2, 3, 4].map(get), [false, true, false, true]);
    }
}
