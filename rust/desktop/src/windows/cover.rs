//! What a window that covers the screen needs beyond others: Escape works also when Windows does not let it have the
//! keyboard, and nothing gets above it.

use std::cell::Cell;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK, DWMWA_TRANSITIONS_FORCEDISABLED};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Escape was pressed, whatever window has the keyboard.
pub const ESCAPE: u32 = WM_APP + 21;
/// Another window took the keyboard.
pub const TAKE_BACK: u32 = WM_APP + 22;
pub const EVERY: u32 = 100;

thread_local! {
    /// What watches the keyboard, and the window that is told.
    static WATCH: Cell<(HHOOK, HWND)> = const { Cell::new((null_mut(), null_mut())) };
    /// The window that was in front before.
    static BEHIND: Cell<HWND> = const { Cell::new(null_mut()) };
}

unsafe extern "system" fn watch_keys(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    let (watch, window) = WATCH.get();
    let is_down = code >= 0 && matches!(w as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
    if is_down && (*(l as *const KBDLLHOOKSTRUCT)).vkCode == u32::from(VK_ESCAPE) && PostMessageW(window, ESCAPE, 0, 0) != 0 {
        return 1;
    }
    CallNextHookEx(watch, code, w, l)
}

/// Before it is shown.
///
/// # Safety
/// The window belongs to this thread.
pub unsafe fn begin(window: HWND) {
    end();
    BEHIND.set(GetForegroundWindow());
    WATCH.set((SetWindowsHookExW(WH_KEYBOARD_LL, Some(watch_keys), GetModuleHandleW(null()), 0), window));
}

pub fn end() {
    let (watch, _) = WATCH.replace((null_mut(), null_mut()));
    if !watch.is_null() {
        // SAFETY: made by `begin` on this thread.
        unsafe { UnhookWindowsHookEx(watch) };
    }
}

/// A window that was in front can bring itself above this one, as some games do all the time.
///
/// # Safety
/// The window belongs to this thread.
pub unsafe fn stay_above(window: HWND) {
    let behind = BEHIND.get();
    let mut above = GetWindow(window, GW_HWNDPREV);
    while !above.is_null() && above != behind {
        above = GetWindow(above, GW_HWNDPREV);
    }
    if !above.is_null() {
        SetWindowPos(window, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

unsafe fn set(window: HWND, what: i32, is_on: bool) {
    let is_on = i32::from(is_on);
    DwmSetWindowAttribute(window, what as u32, &is_on as *const i32 as _, 4);
}

/// Shown, but nobody sees it yet.
///
/// # Safety
/// The window belongs to this thread.
pub unsafe fn cloak(window: HWND, is_on: bool) {
    set(window, DWMWA_CLOAK, is_on);
}

/// Without it Windows never chooses it, as when another window closes.
///
/// # Safety
/// The window belongs to this thread.
pub unsafe fn take_keyboard(window: HWND, takes: bool) {
    let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
    SetWindowLongW(window, GWL_EXSTYLE, if takes { style & !WS_EX_NOACTIVATE } else { style | WS_EX_NOACTIVATE } as i32);
}

/// It is there at once, and does not fade in.
///
/// # Safety
/// The window belongs to this thread.
pub unsafe fn no_transitions(window: HWND) {
    set(window, DWMWA_TRANSITIONS_FORCEDISABLED, true);
}
