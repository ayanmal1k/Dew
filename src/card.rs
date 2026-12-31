//! The settings, on a piece of glass next to the tray.

use crate::paint::{self, CARD, Pose, SIDE};
use crate::settings::{self, COUNT};
use crate::sheet::{self, Screen, Sheet};
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};
use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const NAME: &str = "DewCard";
thread_local!(static OPEN: RefCell<Option<Card>> = const { RefCell::new(None) });

thread_local!(static CLOSED: Cell<Option<Instant>> = const { Cell::new(None) });

struct Card {
    sheet: Sheet,
    on: Option<usize>,
}

pub fn close() {
    drop(OPEN.take());
}

pub fn register() {
    sheet::register(NAME, Some(on_message));
}

/// Opens above `near`, a point on the screen, or closes if it is already there.
pub fn toggle(near: Option<POINT>) {
    // a click on the tray first closes the card, because it is no longer in front, and only then arrives here
    let just_closed = CLOSED.get().is_some_and(|c| c.elapsed() < Duration::from_millis(400));
    if OPEN.take().is_some() || (just_closed && near.is_some()) {
        return;
    }
    let screen =
        Screen::of(unsafe { MonitorFromPoint(near.unwrap_or(POINT { x: 0, y: 0 }), MONITOR_DEFAULTTOPRIMARY) });
    let (px, work) = (|v| screen.px(v), screen.work);
    let right = work.right - px(CARD.0 + 12.0);
    let left = near.map_or(right, |p| p.x - px(CARD.0 / 2.0)).min(right).max(work.left + px(12.0));
    let top = work.bottom - px(CARD.1 + 12.0);
    let Some(sheet) = Sheet::new(NAME, 0, screen, (left, top), CARD) else { return };
    let hwnd = sheet.hwnd;
    let card = Card { sheet, on: None };
    card.draw();
    OPEN.set(Some(card));
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
    }
}

impl Card {
    fn draw(&self) {
        let states: [bool; COUNT] = std::array::from_fn(settings::get);
        let dew = Pose { x: SIDE + CARD.0 - 62.0, up: 1.0, lean: 0.0 };
        self.sheet.show(1.0, |brush| brush.card(&states, self.on, &dew));
    }

    fn press(&self, line: usize) {
        unsafe {
            if line >= COUNT {
                crate::quit();
            } else if !settings::flip(line) {
                MessageBeep(MB_ICONWARNING);
            }
        }
        self.draw();
    }
}

unsafe extern "system" fn on_message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let leaving = msg == WM_ACTIVATE && wp & 0xffff == WA_INACTIVE as usize;
        if leaving || (msg == WM_KEYDOWN && wp as u16 == VK_ESCAPE) {
            // not at once: Windows is still busy with this window
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
            return 0;
        }
        if msg == WM_CLOSE {
            // a card that was closed and opened again is another window
            let mine = OPEN.with(|o| o.try_borrow().is_ok_and(|o| o.as_ref().is_some_and(|c| c.sheet.hwnd == hwnd)));
            if mine {
                drop(OPEN.take());
                CLOSED.set(Some(Instant::now()));
            }
            return 0;
        }
        if !matches!(msg, WM_KEYDOWN | WM_MOUSEMOVE | WM_LBUTTONUP) {
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        OPEN.with(|open| {
            let Ok(mut open) = open.try_borrow_mut() else { return };
            let Some(card) = open.as_mut() else { return };
            let (x, y) = card.sheet.units(lp as i16 as i32, (lp >> 16) as i16 as i32);
            match msg {
                WM_KEYDOWN => {
                    let back = GetKeyState(VK_SHIFT as i32) < 0;
                    let next = card.on.map_or(0, |i| (i + 1) % (COUNT + 1));
                    let before = card.on.map_or(COUNT, |i| (i + COUNT) % (COUNT + 1));
                    match wp as u16 {
                        VK_TAB if back => card.on = Some(before),
                        VK_DOWN | VK_TAB => card.on = Some(next),
                        VK_UP => card.on = Some(before),
                        // held keys should not flip it on and off
                        VK_SPACE | VK_RETURN if lp >> 30 & 1 == 0 => card.on.iter().for_each(|&i| card.press(i)),
                        _ => return,
                    }
                    card.draw();
                }
                WM_MOUSEMOVE => {
                    let line = paint::line_at(x, y);
                    if line != card.on {
                        card.on = line;
                        card.draw();
                    }
                }
                _ => paint::line_at(x, y).into_iter().for_each(|i| card.press(i)),
            }
        });
        0
    }
}
