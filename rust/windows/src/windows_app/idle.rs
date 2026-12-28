//! Gives memory back once nothing happens, because OddSnap runs all day.

use super::{is_idle, App, TRAY_WINDOW};
use crate::recording;
use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapCompact};
use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows_sys::Win32::System::Threading::GetCurrentProcess;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::SetTimer;

pub(super) const REST: usize = 6;
const AFTER: u32 = 10_000;

/// After everything that uses memory.
pub(super) fn wait() {
    // SAFETY: the window belongs to this thread. A timer that runs starts again.
    unsafe { SetTimer(TRAY_WINDOW.get(), REST, AFTER, None) };
}

/// False when it has to be tried again later.
pub(super) fn rest(app: &App) -> bool {
    let is_used = app.overlay.is_open() || recording::is_open() || !is_idle(app) || app.working.borrow().iter().any(|thread| !thread.is_finished()) || app.uploads.are_running();
    // SAFETY: only asks for a window of this thread.
    if is_used || !unsafe { GetActiveWindow() }.is_null() {
        return false;
    }
    // Then everything stays ready.
    if app.values.borrow().is_on("FastCapture") {
        return true;
    }
    *app.card.borrow_mut() = None;
    // SAFETY: both are of this process.
    unsafe {
        HeapCompact(GetProcessHeap(), 0);
        K32EmptyWorkingSet(GetCurrentProcess());
    }
    true
}
