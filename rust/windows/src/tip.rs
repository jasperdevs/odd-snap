//! One tip of Windows for a window whose buttons are only drawn.

use oddsnap_core::geometry::Rect;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// It goes away with its window.
pub struct Tip {
    window: HWND,
    tip: HWND,
}

impl Tip {
    pub fn new(window: HWND) -> Self {
        // SAFETY: the tip belongs to the window, and copies the text.
        let tip = unsafe {
            let style = WS_POPUP | TTS_NOPREFIX | TTS_ALWAYSTIP;
            let tip = CreateWindowExW(WS_EX_TOPMOST, TOOLTIPS_CLASSW, null(), style, 0, 0, 0, 0, window, null_mut(), GetModuleHandleW(null()), null());
            SendMessageW(tip, TTM_ADDTOOLW, 0, &tool(window, Rect::EMPTY, &mut [0]) as *const _ as LPARAM);
            tip
        };
        Self { window, tip }
    }

    /// Longer texts get more lines.
    pub fn set_width(&self, most: i32) {
        // SAFETY: only a number.
        unsafe { SendMessageW(self.tip, TTM_SETMAXTIPWIDTH, 0, most as LPARAM) };
    }

    /// What it says from now on while the pointer is there.
    pub fn say(&self, area: Rect, text: &str) {
        let mut text = crate::wide(text);
        let tool = tool(self.window, area, &mut text);
        // SAFETY: the tip copies the text.
        unsafe {
            SendMessageW(self.tip, TTM_POP, 0, 0);
            SendMessageW(self.tip, TTM_UPDATETIPTEXTW, 0, &tool as *const _ as LPARAM);
            SendMessageW(self.tip, TTM_NEWTOOLRECTW, 0, &tool as *const _ as LPARAM);
        }
    }
}

fn tool(window: HWND, area: Rect, text: &mut [u16]) -> TTTOOLINFOW {
    // SAFETY: all of it can be zero.
    let mut tool: TTTOOLINFOW = unsafe { std::mem::zeroed() };
    tool.cbSize = size_of::<TTTOOLINFOW>() as u32;
    (tool.uFlags, tool.hwnd, tool.uId, tool.lpszText) = (TTF_SUBCLASS, window, 1, text.as_mut_ptr());
    tool.rect = RECT { left: area.x, top: area.y, right: area.right(), bottom: area.bottom() };
    tool
}
