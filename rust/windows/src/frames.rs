//! Tells a window that moves when the screen shows the next picture. Timers of Windows are slower than most screens.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

/// It is time for the next picture.
pub const FRAME: u32 = WM_APP + 31;
/// Pictures that nobody wants before the thread ends.
const PATIENCE: usize = 10;

struct Waiting {
    windows: Vec<isize>,
    runs: bool,
}

static WAITING: Mutex<Waiting> = Mutex::new(Waiting { windows: Vec::new(), runs: false });

/// The window gets one `FRAME`.
pub fn next(window: HWND) {
    let mut waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
    if !waiting.windows.contains(&(window as isize)) {
        waiting.windows.push(window as isize);
    }
    if !std::mem::replace(&mut waiting.runs, true) {
        std::thread::spawn(run);
    }
}

fn run() {
    let mut unwanted = 0;
    loop {
        wait();
        let mut waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
        unwanted = if waiting.windows.is_empty() { unwanted + 1 } else { 0 };
        if unwanted > PATIENCE {
            waiting.runs = false;
            return;
        }
        for window in waiting.windows.drain(..) {
            // SAFETY: only numbers. A window that is gone gets nothing.
            unsafe { PostMessageW(window as HWND, FRAME, 0, 0) };
        }
    }
}

fn wait() {
    let start = Instant::now();
    // SAFETY: it only waits. On a locked screen it can come back at once.
    if unsafe { DwmFlush() } != 0 || start.elapsed() < Duration::from_millis(1) {
        std::thread::sleep(Duration::from_millis(5));
    }
}
