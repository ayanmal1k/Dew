//! The glass panel over an upload window. It never comes to the front itself: browsers cancel an upload when another
//! window does. So it borrows the arrow keys, Enter and Esc for as long as it is open.

use crate::paint::{self, Item, PANE_H, Pose, SIDE, THUMB};
use crate::sheet::{self, Screen, Sheet};
use crate::{dialog, newest, thumbs};
use std::cell::RefCell;
use std::path::PathBuf;
use std::time::{Instant, SystemTime};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const NAME: &str = "DewPanel";
/// A small picture of a file is ready.
const READY: u32 = WM_APP + 2;
const TICK: usize = 1;
const KEYS: [u16; 6] = [VK_LEFT, VK_RIGHT, VK_HOME, VK_END, VK_RETURN, VK_ESCAPE];

struct Panel {
    sheet: Sheet,
    dialog: HWND,
    /// Where the upload window was. If it moves, the glass would show the wrong things.
    over: RECT,
    /// What was in its name box, and which part of it had the keys. If that changes, the user is busy there.
    typed: Option<Vec<u16>>,
    focus: HWND,
    /// Nobody asked for the panel, so it has to be more careful.
    by_itself: bool,
    files: Vec<PathBuf>,
    items: Vec<Item>,
    shelf: thumbs::Shelf,
    on: usize,
    /// The file under the mouse. It only lights up: a mouse that drifts by must not change what Enter uploads.
    under: Option<usize>,
    dew: Pose,
    speed: (f32, f32),
    shown: f32,
    then: Instant,
    mouse: POINT,
    /// The user asked Windows for less movement.
    still: bool,
    resting: bool,
    /// Hidden, and only waiting for Enter or Esc to be let go, so that the upload window does not get them too.
    done: bool,
}

thread_local!(static OPEN: RefCell<Option<Panel>> = const { RefCell::new(None) });

fn ago(when: SystemTime) -> String {
    let minutes = when.elapsed().map_or(0, |d| d.as_secs() / 60);
    let some = |n: u64, one: &str, more: &str| format!("{n} {}", if n == 1 { one } else { more });
    match minutes {
        0 => "Just now".into(),
        1..60 => some(minutes, "min", "min"),
        60..1440 => some(minutes / 60, "hour", "hours"),
        _ => some(minutes / 1440, "day", "days"),
    }
}

/// Opens the panel, or closes it if it is already there.
pub fn toggle(dialog: HWND) {
    let was_open = OPEN.take().is_some_and(|p| !p.done);
    if !was_open {
        let panel = Panel::new(dialog, newest::newest(5), false);
        if panel.is_none() {
            unsafe { MessageBeep(MB_ICONWARNING) };
        }
        OPEN.set(panel);
    }
}

/// Opens the panel although nobody asked for it, but only if there is something in it.
pub fn offer(dialog: HWND) {
    let files = newest::newest(5);
    if !files.is_empty() && !is_open() {
        OPEN.set(Panel::new(dialog, files, true));
    }
}

pub fn is_open() -> bool {
    OPEN.with(|p| p.try_borrow().map_or(true, |p| p.as_ref().is_some_and(|p| !p.done)))
}

pub fn close() {
    drop(OPEN.take());
}

pub fn register() {
    sheet::register(NAME, Some(on_message));
}

impl Panel {
    fn new(dialog: HWND, found: Vec<newest::Found>, by_itself: bool) -> Option<Self> {
        unsafe {
            let n = found.len();
            let mut over: RECT = std::mem::zeroed();
            GetWindowRect(dialog, &mut over);
            let screen = Screen::of(MonitorFromWindow(dialog, MONITOR_DEFAULTTONEAREST));
            let px = |v| screen.px(v);

            // under the upload window, or over as little of it as possible, but always on the screen
            let wide = paint::pane_width(n);
            let keep = |v: i32, low: i32, high: i32| v.min(high).max(low);
            let work = screen.work;
            let left = keep((over.left + over.right - px(wide)) / 2, work.left + px(8.0), work.right - px(wide + 8.0));
            let top = keep(over.bottom + px(4.0), work.top + px(8.0), work.bottom - px(PANE_H + 8.0));
            let sheet = Sheet::new(NAME, WS_EX_NOACTIVATE, screen, (left, top), (wide, PANE_H))?;
            let hwnd = sheet.hwnd;
            for key in KEYS {
                let once = if key == VK_LEFT || key == VK_RIGHT { 0 } else { MOD_NOREPEAT };
                RegisterHotKey(hwnd, key as i32, once, key as u32);
            }
            GetAsyncKeyState(VK_LBUTTON as i32); // forget earlier clicks
            let mut mouse = std::mem::zeroed();
            GetCursorPos(&mut mouse);
            let mut moves = 1;
            SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut moves as *mut i32 as _, 0);

            let items = found.iter().map(|f| {
                let name = |p: Option<&std::ffi::OsStr>| p.unwrap_or_default().to_string_lossy().into_owned();
                let folder = name(f.path.parent().and_then(|p| p.file_name()));
                Item { name: name(f.path.file_name()), about: format!("{}, {folder}", ago(f.arrived)), picture: None }
            });
            let items: Vec<Item> = items.collect();
            let files: Vec<PathBuf> = found.into_iter().map(|f| f.path).collect();
            let tell = hwnd as isize;
            let shelf = thumbs::load(files.clone(), (px(THUMB.0), px(THUMB.1)), move || {
                PostMessageW(tell as HWND, READY, 0, 0);
            });
            let x = if n == 0 { SIDE + wide / 2.0 } else { paint::middle(0, n) };
            let still = moves == 0;
            let begin = if still { 1.0 } else { 0.0 };
            let mut panel = Self {
                sheet,
                dialog,
                over,
                typed: dialog::typed(dialog),
                focus: dialog::focus(dialog),
                by_itself,
                files,
                items,
                shelf,
                on: 0,
                under: None,
                dew: Pose { x, up: begin, lean: 0.0 },
                speed: (0.0, 0.0),
                shown: begin,
                then: Instant::now(),
                mouse,
                still,
                resting: false,
                done: false,
            };
            panel.draw();
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            SetTimer(hwnd, TICK, 15, None);
            Some(panel)
        }
    }

    fn draw(&mut self) {
        for (item, picture) in self.items.iter_mut().zip(self.shelf.lock().unwrap().iter_mut()) {
            if let Some(p) = picture.take() {
                item.picture = self.sheet.brush.bitmap(&p);
            }
        }
        self.sheet.show(self.shown, |brush| brush.files(&self.items, self.on, self.under, &self.dew));
    }

    /// Moves Dew along. False once everything has come to rest.
    fn step(&mut self) -> bool {
        let time = self.then.elapsed().as_secs_f32().min(0.05);
        self.then = Instant::now();
        let to = if self.items.is_empty() { self.dew.x } else { paint::middle(self.on, self.items.len()) };
        if self.still {
            let moved = self.dew.x != to;
            self.dew.x = to;
            return moved;
        }
        self.shown = (self.shown + time / 0.12).min(1.0);
        // two springs, in small steps so that they stay calm when the computer is busy
        for _ in 0..10 {
            let t = time / 10.0;
            self.speed.0 += ((to - self.dew.x) * 260.0 - self.speed.0 * 21.0) * t;
            self.dew.x += self.speed.0 * t;
            self.speed.1 += ((1.0 - self.dew.up) * 320.0 - self.speed.1 * 20.0) * t;
            self.dew.up += self.speed.1 * t;
        }
        self.dew.lean = (self.speed.0 / 4500.0).clamp(-0.3, 0.3);
        let resting = (to - self.dew.x).abs() < 0.2
            && self.speed.0.abs() < 3.0
            && (1.0 - self.dew.up).abs() < 0.003
            && self.speed.1.abs() < 0.03
            && self.shown == 1.0;
        if resting {
            (self.dew.x, self.dew.up, self.dew.lean, self.speed) = (to, 1.0, 0.0, (0.0, 0.0));
        }
        !resting
    }

    unsafe fn choose(&mut self, to: usize) {
        if to < self.items.len() && to != self.on {
            self.on = to;
            self.then = Instant::now();
            unsafe {
                self.draw();
                SetTimer(self.sheet.hwnd, TICK, 15, None);
            }
        }
    }

    unsafe fn hide(&mut self) {
        self.done = true;
        unsafe {
            ShowWindow(self.sheet.hwnd, SW_HIDE);
            SetTimer(self.sheet.hwnd, TICK, 30, None);
        }
    }

    unsafe fn give(&mut self) {
        unsafe {
            let Some(file) = self.files.get(self.on) else { return };
            ShowWindow(self.sheet.hwnd, SW_HIDE);
            if dialog::hand_over(self.dialog, file).is_err() {
                MessageBeep(MB_ICONWARNING);
            }
            self.hide();
        }
    }

    /// Something else happened, so the panel should not stay.
    unsafe fn is_over(&self) -> bool {
        unsafe {
            let mut mouse = std::mem::zeroed();
            GetCursorPos(&mut mouse);
            let clicked = GetAsyncKeyState(VK_LBUTTON as i32) != 0;
            let elsewhere = clicked && !self.sheet.is_on_glass(mouse);
            elsewhere || self.moved() || GetForegroundWindow() != self.dialog || self.is_busy()
        }
    }

    unsafe fn moved(&self) -> bool {
        unsafe {
            let (mut now, was) = (std::mem::zeroed::<RECT>(), &self.over);
            GetWindowRect(self.dialog, &mut now);
            (now.left, now.top, now.right, now.bottom) != (was.left, was.top, was.right, was.bottom)
        }
    }

    /// The user types a name, or goes to another part of the upload window. Then Enter is not meant for us.
    fn is_busy(&self) -> bool {
        dialog::typed(self.dialog) != self.typed || dialog::focus(self.dialog) != self.focus
    }

    unsafe fn on_key(&mut self, key: u16) {
        unsafe {
            match key {
                VK_LEFT => self.choose(self.on.wrapping_sub(1)),
                VK_RIGHT => self.choose(self.on + 1),
                VK_HOME => self.choose(0),
                VK_END => self.choose(self.items.len().wrapping_sub(1)),
                VK_RETURN if self.is_busy() => self.hide(),
                VK_RETURN => self.give(),
                _ => self.hide(),
            }
        }
    }

    /// False when the panel can go.
    unsafe fn on_tick(&mut self) -> bool {
        unsafe {
            if self.done {
                return [VK_RETURN, VK_ESCAPE].iter().any(|&k| GetAsyncKeyState(k as i32) < 0);
            }
            if self.is_over() {
                if self.by_itself && self.moved() {
                    crate::look_again();
                }
                return false;
            }
            let was_resting = self.resting;
            self.resting = !self.step();
            if !(was_resting && self.resting) {
                self.draw();
                SetTimer(self.sheet.hwnd, TICK, if self.resting { 60 } else { 15 }, None);
            }
            true
        }
    }
}

unsafe extern "system" fn on_message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_MOUSEACTIVATE {
            return MA_NOACTIVATE as LRESULT;
        }
        if !matches!(msg, WM_TIMER | WM_HOTKEY | WM_MOUSEMOVE | WM_LBUTTONUP | READY) {
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        let stay = OPEN.with(|open| {
            let Ok(mut open) = open.try_borrow_mut() else { return true };
            let Some(p) = open.as_mut().filter(|p| p.sheet.hwnd == hwnd) else { return true };
            let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
            let (ux, uy) = p.sheet.units(x, y);
            match msg {
                WM_TIMER => return p.on_tick(),
                _ if p.done => {}
                WM_HOTKEY => p.on_key(wp as u16),
                READY => p.draw(),
                WM_MOUSEMOVE => {
                    // Windows also says this when the panel appears under a mouse that is lying still
                    let mut now = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut now);
                    if (now.x, now.y) != (p.mouse.x, p.mouse.y) {
                        p.mouse = now;
                        let under = paint::hit(ux, uy, p.items.len());
                        if under != p.under {
                            p.under = under;
                            p.draw();
                        }
                    }
                }
                _ => {
                    if let Some(i) = paint::hit(ux, uy, p.items.len()) {
                        p.choose(i);
                        p.give();
                    }
                }
            }
            true
        });
        if !stay {
            drop(OPEN.take());
        }
        0
    }
}
