//! The mouse and the keyboard of the user.

use oddsnap_core::geometry::Point;
use oddsnap_drawing::Modifiers;
pub use oddsnap_recording::windows::input::Watcher;
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

pub fn pointer() -> Point {
    let mut at = POINT { x: 0, y: 0 };
    // SAFETY: Windows writes one point.
    unsafe { GetCursorPos(&mut at) };
    Point { x: at.x, y: at.y }
}

pub fn move_pointer(to: Point) {
    // SAFETY: only numbers.
    unsafe { SetCursorPos(to.x, to.y) };
}

pub fn is_key_down(key: u32) -> bool {
    // SAFETY: only a number.
    unsafe { GetAsyncKeyState(key as i32) < 0 }
}

/// Down now, or pressed since this was asked last.
pub fn was_pressed(key: u32) -> bool {
    // SAFETY: only a number.
    unsafe { GetAsyncKeyState(key as i32) != 0 }
}

/// As they were at the message that is handled now.
pub fn held() -> Modifiers {
    // SAFETY: only a number.
    let is_down = |key: u16| unsafe { GetKeyState(i32::from(key)) } < 0;
    Modifiers { ctrl: is_down(VK_CONTROL), shift: is_down(VK_SHIFT), alt: is_down(VK_MENU) }
}

pub fn can_scroll() -> bool {
    true
}

pub fn scroll(amount: i32) {
    let wheel = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: amount as u32, dwFlags: MOUSEEVENTF_WHEEL, time: 0, dwExtraInfo: 0 } },
    };
    // SAFETY: one structure of this size.
    unsafe { SendInput(1, &wheel, size_of::<INPUT>() as i32) };
}
