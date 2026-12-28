//! Keeps the windows of OddSnap out of screenshots and shared screens, for those who want that.

use std::cell::Cell;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Not the pinned captures, which are there to be seen. Those of a capture or a recording stay out by themselves.
const CLASSES: [&str; 6] = ["OddSnapRustPane", "OddSnapRustPreview", "OddSnapRustQuickBar", "OddSnapRustRecent", "OddSnapSettings", "OddSnapSmall"];
/// The editor is a window like that of any other app.
const SEEN: &str = "OddSnapIsSeen";

thread_local! {
    static HOOK: Cell<HWINEVENTHOOK> = const { Cell::new(null_mut()) };
}

pub fn is_always_seen(window: HWND) {
    // SAFETY: the name lives until the call is done. The value is only a number.
    unsafe {
        SetPropW(window, crate::wide(SEEN).as_ptr(), 1 as HANDLE);
        SetWindowDisplayAffinity(window, WDA_NONE);
    }
}

fn is_ours(class: &str, is_seen: bool) -> bool {
    !is_seen && CLASSES.contains(&class)
}

fn keep_out(window: HWND, keeps: bool) {
    let mut class = [0u16; 64];
    // SAFETY: Windows writes at most this many letters, and the name lives until the call is done.
    unsafe {
        let length = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
        let is_seen = !GetPropW(window, crate::wide(SEEN).as_ptr()).is_null();
        if is_ours(&String::from_utf16_lossy(&class[..length]), is_seen) {
            SetWindowDisplayAffinity(window, if keeps { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE });
        }
    }
}

/// All windows of this thread, those that are open and those that will be.
pub fn set(keeps: bool) {
    if HOOK.get().is_null() != keeps {
        return;
    }
    // SAFETY: the calls only get functions and numbers, and the hook belongs to this thread.
    unsafe {
        if keeps {
            let what = EVENT_OBJECT_SHOW;
            HOOK.set(SetWinEventHook(what, what, null_mut(), Some(shown), GetCurrentProcessId(), GetCurrentThreadId(), WINEVENT_OUTOFCONTEXT));
        } else {
            UnhookWinEvent(HOOK.replace(null_mut()));
        }
        EnumThreadWindows(GetCurrentThreadId(), Some(each), LPARAM::from(keeps));
    }
}

unsafe extern "system" fn each(window: HWND, keeps: LPARAM) -> i32 {
    keep_out(window, keeps != 0);
    1
}

unsafe extern "system" fn shown(_: HWINEVENTHOOK, _: u32, window: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object == OBJID_WINDOW {
        keep_out(window, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_windows_of_the_app_stay_out() {
        assert!(is_ours("OddSnapSettings", false) && is_ours("OddSnapRustPreview", false));
        assert!(!is_ours("OddSnapRustPane", true) && !is_ours("OddSnapRustPin", false) && !is_ours("OddSnapRustCapture", false));
    }
}
