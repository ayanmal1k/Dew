//! Dew: shows your newest files on a piece of glass in every upload window, and hands over the one you pick.
//!
//! dew          starts, and shows the settings; or only shows them if it is already running
//! dew --quiet  starts without showing anything
//! dew --uninstall  removes Dew; with --quiet it does not ask first
//! dew --list   shows the newest files and stops
//! dew --quit   stops the one in the background
//!
//! When the file is called something with "setup", it installs Dew instead.
#![windows_subsystem = "windows"]

mod card;
mod dialog;
mod glass;
mod install;
mod newest;
mod paint;
mod panel;
mod settings;
mod sheet;
mod thumbs;
mod tray;

use settings::named;
use std::cell::Cell;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering::Relaxed};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{CreateMutexW, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::NIN_SELECT;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

const NAME: &str = "DewWaiting";
/// Another window came to the front.
const LOOK: u32 = WM_APP + 1;
/// Someone started Dew again.
const SHOW: u32 = WM_APP + 4;
const SHORTCUT: i32 = 1;
const AGAIN: usize = 1;
/// Time between looks, how many there are, and how often a window has to look the same before it counts as settled.
/// It moves and fades in at first, and the glass would show that.
const PAUSE: u32 = 100;
const LOOKS: u32 = 40;
const SETTLED: u32 = 3;

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static TASKBAR: AtomicU32 = AtomicU32::new(0);

/// What we know about the window in front.
#[derive(Clone, Copy)]
struct Watch {
    /// The shortcut is ours now.
    taken: bool,
    looks_left: u32,
    /// The upload window that already had its offer.
    offered: HWND,
    last: (HWND, [i32; 4], HWND),
    same: u32,
}

thread_local!(static WATCH: Cell<Watch> = const {
    Cell::new(Watch { taken: false, looks_left: 0, offered: null_mut(), last: (null_mut(), [0; 4], null_mut()), same: 0 })
});

fn main() {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    if install::is_setup() {
        return install::install();
    }
    settings::load();
    match std::env::args().nth(1).as_deref() {
        Some("--list") => {
            for f in newest::newest(5) {
                println!("{}", f.path.display());
            }
        }
        Some("--quit") => stop_running(),
        Some("--uninstall") => install::uninstall(std::env::args().nth(2).as_deref() == Some("--quiet")),
        how => unsafe { wait(how == Some("--quiet")) },
    }
}

/// Stops the one in the background, and waits until it is really gone.
pub fn stop_running() {
    let processes = tell_running(WM_CLOSE);
    for process in processes {
        unsafe {
            WaitForSingleObject(process, 5000);
            CloseHandle(process);
        }
    }
}

fn tell_running(msg: u32) -> Vec<HANDLE> {
    let name = named(NAME);
    let mut processes = vec![];
    unsafe {
        // the first versions kept their window among the message-only ones
        for among in [null_mut(), HWND_MESSAGE] {
            let running = FindWindowExW(among, null_mut(), name.as_ptr(), null());
            if !running.is_null() {
                let mut id = 0;
                GetWindowThreadProcessId(running, &mut id);
                AllowSetForegroundWindow(id);
                let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, id);
                if !process.is_null() {
                    processes.push(process);
                }
                PostMessageW(running, msg, 0, 0);
            }
        }
    }
    processes
}

unsafe fn wait(quiet: bool) {
    unsafe {
        let name = named(NAME);
        let _only_one = CreateMutexW(null(), 0, named("Local\\DewWaiting").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if !quiet {
                _ = tell_running(SHOW);
            }
            return;
        }
        panel::register();
        card::register();
        let me = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(on_message),
            lpszClassName: name.as_ptr(),
            hInstance: me,
            ..std::mem::zeroed()
        });
        // never shown, but an ordinary window, because only those hear that the taskbar has started again
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            name.as_ptr(),
            w!("Dew"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            me,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        WINDOW.store(hwnd as isize, Relaxed);
        TASKBAR.store(RegisterWindowMessageW(w!("TaskbarCreated")), Relaxed);
        tray::add(hwnd);
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            null_mut(),
            Some(on_front),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        PostMessageW(hwnd, if quiet { LOOK } else { SHOW }, 0, 0);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&msg);
        }
        // while everything still works: windows that go away during the end of the program can block it
        card::close();
        panel::close();
        tray::remove(hwnd);
    }
}

pub fn quit() {
    unsafe { PostQuitMessage(0) };
}

/// The window in front moved away from the panel. When it has settled, it gets another offer.
pub fn look_again() {
    WATCH.set(Watch { offered: null_mut(), ..WATCH.get() });
    unsafe { PostMessageW(WINDOW.load(Relaxed) as HWND, LOOK, 0, 0) };
}

unsafe extern "system" fn on_front(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    unsafe { PostMessageW(WINDOW.load(Relaxed) as HWND, LOOK, 0, 0) };
}

/// The shortcut is ours only while an upload window is in front. Everywhere else it belongs to other programs:
/// in Word and Excel it is "Paste Special".
unsafe fn look(hwnd: HWND) {
    unsafe {
        let mut watch = WATCH.get();
        let front = GetForegroundWindow();
        let wanted = dialog::takes_files(front);
        if wanted && !watch.taken {
            let (more, key) = if settings::test().is_some() { (MOD_SHIFT, VK_F9) } else { (0, b'V' as u16) };
            watch.taken = RegisterHotKey(hwnd, SHORTCUT, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT | more, key as u32) != 0;
        } else if !wanted && watch.taken {
            UnregisterHotKey(hwnd, SHORTCUT);
            watch.taken = false;
        }

        let offer = wanted && settings::get(settings::BY_ITSELF) && watch.offered != front;
        let mut now = false;
        if offer {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(front, &mut r);
            let state = (front, [r.left, r.top, r.right, r.bottom], dialog::focus(front));
            // Windows gets it ready before it shows it
            let settled = state == watch.last && IsWindowVisible(front) != 0;
            watch.same = if settled { watch.same + 1 } else { 0 };
            watch.last = state;
            // Enter may still be down from opening this window. It must not choose a file.
            now = watch.same >= SETTLED && GetAsyncKeyState(VK_RETURN as i32) >= 0;
        }
        if now {
            watch.offered = front;
        }
        // the window can come to the front before everything in it is there
        if watch.looks_left == 0 || (watch.taken && (now || !offer)) {
            KillTimer(hwnd, AGAIN);
        } else {
            watch.looks_left -= 1;
            SetTimer(hwnd, AGAIN, PAUSE, None);
        }
        WATCH.set(watch);
        // someone who is already typing a name does not need us
        if now && dialog::typed(front).is_some_and(|t| t.is_empty()) {
            panel::offer(front);
        }
    }
}

unsafe extern "system" fn on_message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            LOOK => {
                WATCH.set(Watch { looks_left: LOOKS, same: 0, ..WATCH.get() });
                look(hwnd);
            }
            WM_TIMER => look(hwnd),
            WM_HOTKEY => panel::toggle(GetForegroundWindow()),
            SHOW => card::toggle(tray::place(hwnd)),
            tray::TRAY => match lp as u32 & 0xffff {
                NIN_SELECT | tray::KEY_SELECT => card::toggle(tray::place(hwnd)),
                WM_CONTEXTMENU => tray::menu(hwnd, POINT { x: wp as i16 as i32, y: (wp >> 16) as i16 as i32 }),
                _ => {}
            },
            WM_CLOSE => quit(),
            _ => {
                if msg == TASKBAR.load(Relaxed) && msg != 0 {
                    tray::add(hwnd);
                }
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
        }
        0
    }
}
