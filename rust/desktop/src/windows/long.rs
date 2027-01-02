//! The numbers that Windows keeps for a window, as large as a pointer. On 32-bit Windows they have other names and types,
//! so here they are the same for all.
#![allow(non_snake_case, clippy::unnecessary_cast)]

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging as windows;

/// # Safety
/// As in Windows.
pub unsafe fn GetWindowLongPtrW(window: HWND, which: i32) -> isize {
    windows::GetWindowLongPtrW(window, which) as isize
}

/// # Safety
/// As in Windows: some of them have to be a pointer to what the window expects.
pub unsafe fn SetWindowLongPtrW(window: HWND, which: i32, value: isize) -> isize {
    windows::SetWindowLongPtrW(window, which, value as _) as isize
}

/// # Safety
/// As in Windows.
pub unsafe fn GetClassLongPtrW(window: HWND, which: i32) -> usize {
    #[cfg(target_pointer_width = "64")]
    return windows::GetClassLongPtrW(window, which);
    #[cfg(target_pointer_width = "32")]
    return windows::GetClassLongW(window, which) as usize;
}

/// # Safety
/// As in Windows.
pub unsafe fn SetClassLongPtrW(window: HWND, which: i32, value: isize) -> usize {
    #[cfg(target_pointer_width = "64")]
    return windows::SetClassLongPtrW(window, which, value);
    #[cfg(target_pointer_width = "32")]
    return windows::SetClassLongW(window, which, value as i32) as usize;
}
