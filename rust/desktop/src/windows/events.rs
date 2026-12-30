//! The loop of the program: what happens outside its windows, what other threads want done here, and timers.

use super::{shortcuts, tray};
use crate::events::{Event, Mouse};
use std::cell::Cell;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, Ordering};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// It brings an `Act`.
const RUN: u32 = WM_APP + 17;
type Act = Box<dyn FnOnce() + Send>;

static WINDOW: AtomicIsize = AtomicIsize::new(0);

thread_local! {
    static HAPPENED: Cell<Option<fn(Event)>> = const { Cell::new(None) };
    /// What Explorer sends to all windows when it started again.
    static EXPLORER_STARTED: Cell<u32> = const { Cell::new(0) };
    static FIRST: Cell<fn(&MSG) -> bool> = const { Cell::new(|_| false) };
    /// The second press of a double click on the icon. Letting go of it is no click of its own.
    static IS_SECOND: Cell<bool> = const { Cell::new(false) };
    static IS_MAIN: Cell<bool> = const { Cell::new(false) };
}

/// Before everything else. This thread is the main one from now on. An error when Windows does not allow it.
pub fn start(happened: fn(Event)) -> Result<(), String> {
    super::this_pc::use_real_pixels();
    let class = super::wide("OddSnapRustTray");
    // SAFETY: the texts live until the window is made.
    let window = unsafe {
        EXPLORER_STARTED.set(RegisterWindowMessageW(super::wide("TaskbarCreated").as_ptr()));
        let module = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(on_message), hInstance: module, lpszClassName: class.as_ptr(), ..std::mem::zeroed() });
        CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), module, null())
    };
    HAPPENED.set(Some(happened));
    WINDOW.store(window as isize, Ordering::Release);
    IS_MAIN.set(true);
    if window.is_null() { Err(std::io::Error::last_os_error().to_string()) } else { Ok(()) }
}

/// The settings window has controls of Windows that want to see every message first. `takes` can keep one for itself.
pub fn look_first(takes: fn(&MSG) -> bool) {
    FIRST.set(takes);
}

fn handle(message: &MSG) {
    if !FIRST.get()(message) {
        // SAFETY: a message that Windows gave.
        unsafe {
            TranslateMessage(message);
            DispatchMessageW(message);
        }
    }
}

/// What waits now, while the thread waits for something else. False when the program has to end.
pub fn handle_waiting() -> bool {
    // SAFETY: an ordinary message loop.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
            if message.message == WM_QUIT {
                // For the loop of the program.
                PostQuitMessage(message.wParam as i32);
                return false;
            }
            handle(&message);
        }
    }
    true
}

/// Until `quit`.
pub fn run() {
    // SAFETY: an ordinary message loop.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            handle(&message);
        }
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let event = match (message, l as u32) {
        (RUN, _) => {
            Box::from_raw(l as *mut Act)();
            return 0;
        }
        (WM_HOTKEY, keys) => Event::Shortcut { id: w as i32, modifiers: keys & 0xF, key: keys >> 16 },
        (shortcuts::HEARD, key) => Event::Keys(w as u32, key),
        (tray::MESSAGE, WM_LBUTTONDBLCLK | WM_MBUTTONDBLCLK) => {
            IS_SECOND.set(true);
            return 0;
        }
        (tray::MESSAGE, WM_LBUTTONUP | WM_MBUTTONUP) if IS_SECOND.take() => return 0,
        (tray::MESSAGE, WM_LBUTTONUP) => Event::Click(Mouse::Left),
        (tray::MESSAGE, WM_MBUTTONUP) => Event::Click(Mouse::Middle),
        (tray::MESSAGE, WM_RBUTTONUP) => Event::Click(Mouse::Right),
        // Also when only the taskbar changed between dark and light.
        (WM_THEMECHANGED | WM_SETTINGCHANGE, _) => Event::LooksChanged,
        (WM_DISPLAYCHANGE, _) => Event::ScreensChanged,
        (WM_TIMER, _) => Event::Timer(w),
        (WM_ENDSESSION, _) if w != 0 => Event::Ends,
        _ if message == EXPLORER_STARTED.get() && message != 0 => Event::IconGone,
        _ => return DefWindowProcW(window, message, w, l),
    };
    if let Some(happened) = HAPPENED.get() {
        happened(event);
    }
    0
}

/// Null on other threads, where nothing can be done with it.
pub fn window() -> HWND {
    if IS_MAIN.get() { WINDOW.load(Ordering::Acquire) as HWND } else { null_mut() }
}

/// In two seconds it is told again that the icon is gone.
pub fn add_icon_later() {
    let (window, message) = (WINDOW.load(Ordering::Acquire), EXPLORER_STARTED.get());
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(2));
        // SAFETY: only numbers.
        unsafe { PostMessageW(window as HWND, message, 0, 0) };
    });
}

/// From any thread: does it on the main one, after what happens there now.
pub fn post(act: Act) {
    let act: *mut Act = Box::into_raw(Box::new(act));
    // SAFETY: a window can get messages from every thread. If it is gone, the box comes back here.
    unsafe {
        if PostMessageW(WINDOW.load(Ordering::Acquire) as HWND, RUN, 0, act as LPARAM) == 0 {
            drop(Box::from_raw(act));
        }
    }
}

/// It comes again and again until it is stopped. One that runs already starts anew.
pub fn timer(which: usize, milliseconds: u32) {
    // SAFETY: the window belongs to this thread.
    unsafe { SetTimer(window(), which, milliseconds, None) };
}

/// False when it was not running.
pub fn stop_timer(which: usize) -> bool {
    // SAFETY: as above.
    unsafe { KillTimer(window(), which) != 0 }
}

/// What other threads wanted until now, for when the loop has ended.
pub fn do_waiting() {
    // SAFETY: an ordinary message loop.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while PeekMessageW(&mut message, window(), RUN, RUN, PM_REMOVE) != 0 {
            DispatchMessageW(&message);
        }
    }
}

/// The program ends after what happens now.
pub fn quit() {
    // SAFETY: only a number.
    unsafe { PostQuitMessage(0) };
}

pub fn wait_until(is_done: &dyn Fn() -> bool) {
    // SAFETY: an ordinary message loop.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while !is_done() {
            // The program has to end after this too.
            if GetMessageW(&mut message, null_mut(), 0, 0) <= 0 {
                return PostQuitMessage(0);
            }
            handle(&message);
        }
    }
}
