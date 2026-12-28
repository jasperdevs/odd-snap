//! Where Windows has pictures and sound for a recording.

pub mod camera;
mod converted;
pub mod input;
mod on_card;
pub mod screen;
pub mod sound;

use crate::Error;
use std::os::windows::io::AsRawHandle;
use windows::Win32::Foundation::{FILETIME, HANDLE};
use windows::Win32::System::Threading::GetProcessTimes;
use windows::Win32::UI::HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};

impl From<windows::core::Error> for Error {
    fn from(error: windows::core::Error) -> Self {
        Error::Other(error.to_string())
    }
}

/// How much the processor did for a program.
pub(crate) fn time_used(child: &std::process::Child) -> Option<u64> {
    let [mut created, mut ended, mut system, mut user] = [FILETIME::default(); 4];
    // SAFETY: the handle stays open as long as the child is there.
    unsafe { GetProcessTimes(HANDLE(child.as_raw_handle()), &mut created, &mut ended, &mut system, &mut user) }.ok()?;
    let time = |time: FILETIME| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    Some(time(system) + time(user))
}

/// Real pixels on this thread, whatever the scale of a monitor is.
struct RealPixels(DPI_AWARENESS_CONTEXT);

impl RealPixels {
    fn new() -> Self {
        // SAFETY: changes nothing but this thread.
        Self(unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) })
    }
}

impl Drop for RealPixels {
    fn drop(&mut self) {
        // SAFETY: as above.
        unsafe { SetThreadDpiAwarenessContext(self.0) };
    }
}
