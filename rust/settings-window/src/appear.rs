//! A window with controls is only seen once they are drawn. It would be white for a moment otherwise.

use crate::bindings::*;
use std::cell::RefCell;
use windows_core::Result;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};
use windows_sys::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

/// Told before each picture is drawn, so the first one is on the screen by the third time.
const PICTURES: u32 = 3;
/// It is there after this at the latest, also when nothing tells of any pictures.
const LONGEST: u32 = 300;
const TIMER: usize = 0x0DD5;

thread_local! {
    static WAITING: RefCell<Vec<(HWND, u32)>> = const { RefCell::new(Vec::new()) };
    static TOLD_BY: RefCell<Option<Told>> = const { RefCell::new(None) };
}

fn cloak(window: HWND, is_on: bool) {
    let is_on = i32::from(is_on);
    // SAFETY: the value lives as long as the call. Nothing happens to a window that is gone.
    unsafe { DwmSetWindowAttribute(window, DWMWA_CLOAK as u32, (&raw const is_on).cast(), 4) };
}

/// Before the window is shown for the first time.
pub fn once_drawn(window: HWND) {
    cloak(window, true);
    WAITING.with_borrow_mut(|waiting| waiting.push((window, 0)));
    // SAFETY: the window belongs to this thread.
    unsafe { SetTimer(window, TIMER, LONGEST, Some(too_long)) };
    let is_told = TOLD_BY.with_borrow(Option::is_some);
    if !is_told {
        TOLD_BY.set(listen().ok());
    }
}

unsafe extern "system" fn too_long(window: HWND, _: u32, _: usize, _: u32) {
    show(|(waiting, _)| *waiting == window);
}

fn show(is_ready: impl Fn(&(HWND, u32)) -> bool) {
    let ready: Vec<_> = WAITING.with_borrow_mut(|waiting| waiting.extract_if(.., |one| is_ready(one)).collect());
    for (window, _) in ready {
        // SAFETY: the timer belongs to this thread.
        unsafe { KillTimer(window, TIMER) };
        cloak(window, false);
    }
    if WAITING.with_borrow(Vec::is_empty) {
        // Everything is drawn all the time while someone listens.
        TOLD_BY.set(None);
    }
}

/// Listens until it is dropped.
struct Told(i64);

fn listen() -> Result<Told> {
    // The event comes on this thread, but its handler could be called from any.
    let next = EventHandler::new(|_, _| {
        WAITING.with_borrow_mut(|waiting| waiting.iter_mut().for_each(|(_, pictures)| *pictures += 1));
        show(|(_, pictures)| *pictures >= PICTURES);
        Ok(())
    });
    CompositionTarget::Rendering(&next).map(Told)
}

impl Drop for Told {
    fn drop(&mut self) {
        let _ = CompositionTarget::RemoveRendering(self.0);
    }
}
