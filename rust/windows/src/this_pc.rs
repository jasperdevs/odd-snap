//! Small questions to Windows.

use std::ptr::null_mut;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::Globalization::{GetLocaleInfoEx, GetUserDefaultUILanguage, LCIDToLocaleName, LOCALE_SDECIMAL};
use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapCompact};
use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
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

/// Since Windows started this program.
pub fn running_for() -> Duration {
    /// From 1601, where Windows starts counting, to 1970.
    const EARLIER: Duration = Duration::from_secs(11_644_473_600);
    let [mut start, mut end, mut system, mut user] = [FILETIME::default(); 4];
    // SAFETY: Windows writes four times. If not, the start is 0.
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut start, &mut end, &mut system, &mut user) };
    let start = u64::from(start.dwHighDateTime) << 32 | u64::from(start.dwLowDateTime);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default() + EARLIER;
    now.saturating_sub(Duration::from_nanos(start.saturating_mul(100)))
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
    // The user can have told Windows to scale this program, which only a thread can refuse.
    // SAFETY: only a number.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_known_when_this_program_started() {
        let before = running_for();
        std::thread::sleep(Duration::from_millis(30));
        let later = running_for() - before;
        assert!(before < Duration::from_secs(3600) && later >= Duration::from_millis(20), "{before:?} {later:?}");
    }
}
