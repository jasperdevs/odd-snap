//! Small questions to Windows.

use std::ptr::null_mut;
use windows_sys::Win32::Globalization::{GetLocaleInfoEx, GetUserDefaultUILanguage, LCIDToLocaleName, LOCALE_SDECIMAL};
use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapCompact};
use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows_sys::Win32::System::Threading::GetCurrentProcess;
use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
use windows_sys::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN};
use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

/// The language that Windows shows its texts in, such as "fr-FR". Dates and numbers can have another.
pub fn language() -> String {
    let mut name = [0u16; 85];
    // SAFETY: Windows writes at most this many characters.
    let length = unsafe { LCIDToLocaleName(u32::from(GetUserDefaultUILanguage()), name.as_mut_ptr(), name.len() as i32, 0) };
    String::from_utf16_lossy(&name[..(length - 1).max(0) as usize])
}

/// Between whole numbers and the rest, as the user chose in Windows.
pub fn decimal() -> char {
    let mut sign = [0u16; 4];
    // SAFETY: the length is that of the buffer.
    unsafe { GetLocaleInfoEx(null_mut(), LOCALE_SDECIMAL, sign.as_mut_ptr(), sign.len() as i32) };
    char::from_u32(u32::from(sign[0])).filter(|sign| *sign != '\0').unwrap_or('.')
}

/// Whether a game has the screen to itself.
pub fn has_game() -> bool {
    let mut state = 0;
    // SAFETY: Windows writes one number.
    unsafe { SHQueryUserNotificationState(&mut state) == 0 && state == QUNS_RUNNING_D3D_FULL_SCREEN }
}

/// The user is in a window of this program.
pub fn is_in_front() -> bool {
    // SAFETY: only asks for a window of this thread.
    !unsafe { GetActiveWindow() }.is_null()
}

/// The window that has the keyboard, of any program.
pub fn window_in_front() -> crate::events::Handle {
    // SAFETY: only asks which window that is.
    unsafe { GetForegroundWindow() }
}

/// Memory that is free but still counts as that of this program.
pub fn give_memory_back() {
    // SAFETY: both are of this process.
    unsafe {
        HeapCompact(GetProcessHeap(), 0);
        K32EmptyWorkingSet(GetCurrentProcess());
    }
}

/// Before there are any windows, so that Windows does not make them larger by itself.
pub fn use_real_pixels() {
    // SAFETY: only a number.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}
