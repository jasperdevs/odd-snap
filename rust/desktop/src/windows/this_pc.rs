//! Small questions to Windows.

use super::surface::handle;
use crate::handle::Handle;
use std::ptr::{null, null_mut};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::Globalization::{GetDateFormatEx, GetLocaleInfoEx, GetTimeFormatEx, GetUserDefaultUILanguage, LCIDToLocaleName, DATE_SHORTDATE, LOCALE_SDECIMAL, TIME_NOSECONDS};
use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapCompact};
use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
use windows_sys::Win32::System::ProcessStatus::{K32EmptyWorkingSet, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows_sys::Win32::System::Time::FileTimeToSystemTime;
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

pub fn set_direction(_right_to_left: bool) {}

/// Between whole numbers and the rest, as the user chose in Windows.
pub fn decimal() -> char {
    let mut sign = [0u16; 4];
    // SAFETY: the length is that of the buffer.
    unsafe { GetLocaleInfoEx(null_mut(), LOCALE_SDECIMAL, sign.as_mut_ptr(), sign.len() as i32) };
    char::from_u32(u32::from(sign[0])).filter(|sign| *sign != '\0').unwrap_or('.')
}

/// How the clock is here at that moment.
fn here(moment: SystemTime) -> SYSTEMTIME {
    let (seconds, ahead) = super::files::seconds_here(moment);
    let time = (seconds + i64::from(ahead) + 11_644_473_600) * 10_000_000;
    let time = FILETIME { dwHighDateTime: (time >> 32) as u32, dwLowDateTime: time as u32 };
    // SAFETY: only fills in numbers.
    unsafe {
        let mut parts = std::mem::zeroed();
        FileTimeToSystemTime(&time, &mut parts);
        parts
    }
}

fn text(length: i32, letters: &[u16]) -> String {
    String::from_utf16_lossy(&letters[..(length - 1).max(0) as usize])
}

/// As the user chose in Windows.
pub fn date(moment: SystemTime) -> String {
    let (parts, mut to) = (here(moment), [0u16; 128]);
    // SAFETY: the length is that of the buffer.
    let length = unsafe { GetDateFormatEx(null(), DATE_SHORTDATE, &parts, null(), to.as_mut_ptr(), to.len() as i32, null()) };
    text(length, &to)
}

pub fn time(moment: SystemTime) -> String {
    let (parts, mut to) = (here(moment), [0u16; 128]);
    // SAFETY: the length is that of the buffer.
    let length = unsafe { GetTimeFormatEx(null(), TIME_NOSECONDS, &parts, null(), to.as_mut_ptr(), to.len() as i32) };
    text(length, &to)
}

/// What Windows is asked for belongs to a thread, so there is one for it.
pub fn keep_awake(_why: &str) -> impl Send + 'static {
    let (end, ended) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        // SAFETY: only numbers, and it is over when this thread ends.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED) };
        let _ = ended.recv();
    });
    end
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
pub fn window_in_front() -> Handle {
    // SAFETY: only asks which window that is.
    handle(unsafe { GetForegroundWindow() })
}

/// Memory that is free but still counts as that of this program.
/// Everything that this system says for OddSnap is translated before.
pub fn set_language(_chosen: &str) {}

pub fn give_memory_back() {
    super::screen::let_go_of_card();
    // SAFETY: both are of this process.
    unsafe {
        HeapCompact(GetProcessHeap(), 0);
        K32EmptyWorkingSet(GetCurrentProcess());
    }
}

pub fn memory_in_use() -> Option<u64> {
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    let mut found = PROCESS_MEMORY_COUNTERS_EX { cb: size, ..Default::default() };
    // SAFETY: Windows gets the real size, and takes the longer kind too.
    let done = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut found).cast(), size) };
    (done != 0).then_some(found.PrivateUsage as u64)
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

    #[test]
    fn dates_and_times_have_numbers() {
        let now = SystemTime::now();
        assert!(date(now).chars().any(|letter| letter.is_numeric()) && time(now).chars().any(|letter| letter.is_numeric()));
        assert!(!language().is_empty());
    }
}
