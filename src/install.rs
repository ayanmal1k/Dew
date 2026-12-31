//! Puts Dew where programs belong, and takes it away again. Only for this user, so nobody needs to be administrator.
//! There is no separate installer: Dew installs itself when its file is called something with "setup".

use crate::settings::{self, named, wide};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::time::Duration;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{HSTRING, Interface};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::Shell::{FOLDERID_Programs, FOLDERID_UserProgramFiles};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::GUID;

const LIST: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\";
const PAGE: &str = "https://github.com/ayanmal1k/Dew";

pub fn is_setup() -> bool {
    let me = std::env::current_exe().unwrap_or_default();
    me.file_stem().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("setup"))
}

/// A folder of Windows, or in tests one next to the test's settings.
fn folder(id: &GUID, test: &str) -> Option<PathBuf> {
    settings::test().map(|t| t.join(test)).or_else(|| crate::newest::known(id))
}

fn home() -> Option<PathBuf> {
    Some(folder(&FOLDERID_UserProgramFiles, "programs")?.join("Dew"))
}

fn shortcut() -> Option<PathBuf> {
    Some(folder(&FOLDERID_Programs, "start menu")?.join("Dew.lnk"))
}

/// Windows can hold on to a program for a moment after it has stopped.
fn patiently<T>(mut what: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    for _ in 0..20 {
        if let Ok(done) = what() {
            return Ok(done);
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    what()
}

fn say(text: &str, buttons: u32) -> i32 {
    unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), wide("Dew").as_ptr(), buttons | MB_SETFOREGROUND) }
}

pub fn install() {
    match try_install() {
        Ok(program) => _ = std::process::Command::new(program).arg("--installed").spawn(),
        Err(why) => _ = say(&format!("Dew could not be installed.\n\n{why}"), MB_ICONERROR),
    }
}

fn try_install() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let home = home().ok_or("Windows did not say where programs go.")?;
    let program = home.join("Dew.exe");
    let content = std::fs::read(std::env::current_exe()?)?;
    crate::stop_running();
    std::fs::create_dir_all(&home)?;
    patiently(|| std::fs::write(&program, &content))?;
    let link = shortcut().ok_or("Windows did not say where the Start menu is.")?;
    std::fs::create_dir_all(link.parent().unwrap())?;
    make_link(&program, &link)?;
    list(&home, &program, content.len());
    Ok(program)
}

fn make_link(program: &Path, link: &Path) -> windows::core::Result<()> {
    unsafe {
        _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        shell.SetPath(&HSTRING::from(program))?;
        shell.SetDescription(windows::core::w!("Your newest files, one key away from any upload window"))?;
        shell.cast::<IPersistFile>()?.Save(&HSTRING::from(link), true)
    }
}

/// Puts Dew in the list of installed apps, from where Windows can remove it.
fn list(home: &Path, program: &Path, size: usize) {
    let key = wide(&format!("{LIST}{}", String::from_utf16_lossy(&named("Dew")).trim_end_matches('\0')));
    let words = [
        ("DisplayName", "Dew".to_string()),
        ("DisplayVersion", env!("CARGO_PKG_VERSION").to_string()),
        ("Publisher", "ayanmal1k".to_string()),
        ("DisplayIcon", program.display().to_string()),
        ("InstallLocation", home.display().to_string()),
        ("URLInfoAbout", PAGE.to_string()),
        ("UninstallString", format!("\"{}\" --uninstall", program.display())),
        ("QuietUninstallString", format!("\"{}\" --uninstall --quiet", program.display())),
    ];
    unsafe {
        for (name, value) in words {
            let value = wide(&value);
            let size = value.len() as u32 * 2;
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), wide(name).as_ptr(), REG_SZ, value.as_ptr() as _, size);
        }
        for (name, value) in [("NoModify", 1), ("NoRepair", 1), ("EstimatedSize", size as u32 / 1024)] {
            let value: *const u32 = &value;
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), wide(name).as_ptr(), REG_DWORD, value as _, 4);
        }
    }
}

pub fn uninstall(quiet: bool) {
    let ask = "Remove Dew from this computer?\n\nYour own files stay. Only Dew and its settings go.";
    if !quiet && say(ask, MB_ICONQUESTION | MB_YESNO) != IDYES {
        return;
    }
    crate::stop_running();
    settings::forget();
    if let Some(link) = shortcut() {
        _ = std::fs::remove_file(link);
    }
    let key = wide(&format!("{LIST}{}", String::from_utf16_lossy(&named("Dew")).trim_end_matches('\0')));
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, key.as_ptr()) };
    let gone = home().is_none_or(|home| {
        // a running program cannot delete itself, but it can move away, to where Windows cleans up
        let me = std::env::current_exe().unwrap_or_default();
        let program = home.join("Dew.exe");
        let away = std::env::temp_dir().join(format!("dew-removed-{}.exe", std::process::id()));
        let moved =
            if me == program { std::fs::rename(&program, away) } else { patiently(|| std::fs::remove_file(&program)) };
        moved.is_ok() && std::fs::remove_dir(home).is_ok()
    });
    if !quiet {
        let text =
            if gone { "Dew is gone. Goodbye!" } else { "Dew is switched off, but its folder could not be deleted." };
        say(text, MB_ICONINFORMATION);
    }
}
