//! The loop of the program: what happens outside its windows, what other threads want done here, and timers.

use oddsnap_desktop::caught;
use crate::{shortcuts, tray};
use std::cell::Cell;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, Ordering};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// A window. None is `NO_WINDOW`.
pub type Handle = HWND;
pub const NO_WINDOW: Handle = null_mut();

/// What happens outside the windows.
pub enum Event {
    /// The keys of `shortcuts::take`, with its `id`.
    Shortcut { id: i32, modifiers: u32, key: u32 },
    /// Someone chooses a shortcut and pressed this one.
    Keys(u32, u32),
    /// On the icon.
    Click(Mouse),
    /// All icons are gone.
    IconGone,
    /// Light and dark changed, or something else about how the system looks.
    LooksChanged,
    Timer(usize),
    /// The system ends the program after this, whatever it is doing.
    Ends,
}

pub enum Mouse {
    Left,
    Middle,
    Right,
}

/// It brings an `Act`.
const RUN: u32 = WM_APP + 17;
type Act = Box<dyn FnOnce() + Send>;

static WINDOW: AtomicIsize = AtomicIsize::new(0);

thread_local! {
    static HAPPENED: Cell<Option<fn(Event)>> = const { Cell::new(None) };
    /// What Explorer sends to all windows when it started again.
    static EXPLORER_STARTED: Cell<u32> = const { Cell::new(0) };
    static IS_MAIN: Cell<bool> = const { Cell::new(false) };
}

/// Before everything else. This thread is the main one from now on. False when Windows does not allow it.
pub fn start(happened: fn(Event)) -> bool {
    let class = crate::wide("OddSnapRustTray");
    // SAFETY: the texts live until the window is made.
    let window = unsafe {
        EXPLORER_STARTED.set(RegisterWindowMessageW(crate::wide("TaskbarCreated").as_ptr()));
        let module = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(on_message), hInstance: module, lpszClassName: class.as_ptr(), ..std::mem::zeroed() });
        CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), module, null())
    };
    HAPPENED.set(Some(happened));
    WINDOW.store(window as isize, Ordering::Release);
    IS_MAIN.set(true);
    !window.is_null()
}

/// Until `quit`. `takes` can keep a message for itself.
pub fn run(takes: fn(&MSG) -> bool) {
    // SAFETY: an ordinary message loop.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            if !takes(&message) {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let event = match (message, l as u32) {
        (RUN, _) => {
            let act = Box::from_raw(l as *mut Act);
            caught::run(act);
            return 0;
        }
        (WM_HOTKEY, keys) => Event::Shortcut { id: w as i32, modifiers: keys & 0xF, key: keys >> 16 },
        (shortcuts::HEARD, key) => Event::Keys(w as u32, key),
        (tray::MESSAGE, WM_LBUTTONUP) => Event::Click(Mouse::Left),
        (tray::MESSAGE, WM_MBUTTONUP) => Event::Click(Mouse::Middle),
        (tray::MESSAGE, WM_RBUTTONUP) => Event::Click(Mouse::Right),
        // Also when only the taskbar changed between dark and light.
        (WM_THEMECHANGED | WM_SETTINGCHANGE, _) => Event::LooksChanged,
        (WM_TIMER, _) => Event::Timer(w),
        (WM_ENDSESSION, _) if w != 0 => Event::Ends,
        _ if message == EXPLORER_STARTED.get() && message != 0 => Event::IconGone,
        _ => return DefWindowProcW(window, message, w, l),
    };
    if let Some(happened) = HAPPENED.get() {
        caught::run(|| happened(event));
    }
    0
}

/// Null on other threads, where nothing can be done with it.
pub fn window() -> Handle {
    if IS_MAIN.get() { WINDOW.load(Ordering::Acquire) as HWND } else { NO_WINDOW }
}

/// A handle that can go to another thread and back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sent(isize);

pub fn sent(window: Handle) -> Sent {
    Sent(window as isize)
}

impl Sent {
    pub fn back(self) -> Handle {
        self.0 as HWND
    }
}

/// From any thread: does it on the main one, after what happens there now.
pub fn post(act: impl FnOnce() + Send + 'static) {
    let act: *mut Act = Box::into_raw(Box::new(Box::new(act)));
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
