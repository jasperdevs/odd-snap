//! Where Windows has pictures and sound for a recording.

pub mod camera;
mod converted;
pub mod input;
mod on_card;
pub mod screen;
pub mod sound;

use crate::Error;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows::Win32::Foundation::{FILETIME, HANDLE};
use windows::Win32::System::JobObjects::*;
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

/// A program and all that it starts. They end with this.
pub(crate) struct Family(OwnedHandle);

impl Family {
    /// None where Windows does not allow it. Then only the program itself counts.
    pub fn of(child: &std::process::Child) -> Option<Self> {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: the new handle has one owner, and the child is there during the calls.
        unsafe {
            let job = CreateJobObjectW(None, None).ok()?;
            let family = Self(OwnedHandle::from_raw_handle(job.0));
            SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size_of_val(&limits) as u32).ok()?;
            AssignProcessToJobObject(job, HANDLE(child.as_raw_handle())).ok()?;
            Some(family)
        }
    }

    fn handle(&self) -> HANDLE {
        HANDLE(self.0.as_raw_handle())
    }

    pub fn time_used(&self) -> Option<u64> {
        let mut used = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        // SAFETY: Windows writes as much as there is room for.
        unsafe {
            QueryInformationJobObject(Some(self.handle()), JobObjectBasicAccountingInformation, (&raw mut used).cast(), size_of_val(&used) as u32, None).ok()?;
        }
        Some((used.TotalUserTime + used.TotalKernelTime) as u64)
    }

    pub fn kill(&self) {
        // SAFETY: the handle is open.
        let _ = unsafe { TerminateJobObject(self.handle(), 1) };
    }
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
