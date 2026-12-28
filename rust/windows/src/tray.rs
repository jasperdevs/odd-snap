//! The icon next to the clock and its menu.

use oddsnap_core::image::Image;
use oddsnap_pictures::open::read;
use oddsnap_pictures::smaller::with_longest_side;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const MESSAGE: u32 = WM_APP + 1;

pub struct Tray(NOTIFYICONDATAW);

/// As much of the text as there is room for, and a zero at the end.
fn fill(to: &mut [u16], text: &str) {
    let room = to.len() - 1;
    to.fill(0);
    for (to, from) in to[..room].iter_mut().zip(text.encode_utf16()) {
        *to = from;
    }
}

/// The logo in one color, as large as Windows wants it here, with a dot while something is recorded.
fn picture(size: i32, white: bool, dot: bool) -> Option<Image> {
    static LOGO: &[u8] = include_bytes!("../../../src/OddSnap/Assets/oddsnap_square.png");
    let logo = read(LOGO).ok()?;
    let mut image = with_longest_side(&logo, size).unwrap_or(logo);
    let color = if white { 0x00FF_FFFF } else { 0 };
    image.pixels.iter_mut().for_each(|pixel| *pixel = *pixel & 0xFF00_0000 | color);
    if dot {
        let around = (size as f32 / 3.0).max(5.0);
        let middle = size as f32 - around / 2.0 - 1.0;
        for (i, pixel) in image.pixels.iter_mut().enumerate() {
            let (x, y) = ((i as i32 % image.width) as f32 + 0.5 - middle, (i as i32 / image.width) as f32 + 0.5 - middle);
            let from_middle = x.hypot(y);
            for (radius, color) in [(around / 2.0 + 1.0, 0x00FF_FFFF), (around / 2.0, 0x00EF_4444)] {
                *pixel = over(*pixel, color, (radius + 0.5 - from_middle).clamp(0.0, 1.0));
            }
        }
    }
    Some(image)
}

/// Puts a color on a pixel that can be see-through itself.
fn over(under: u32, color: u32, cover: f32) -> u32 {
    let rest = (under >> 24) as f32 / 255.0 * (1.0 - cover);
    let all = cover + rest;
    if all <= 0.0 {
        return 0;
    }
    let part = |shift: u32| (((color >> shift & 255) as f32 * cover + (under >> shift & 255) as f32 * rest) / all).round() as u32;
    ((all * 255.0).round() as u32) << 24 | part(16) << 16 | part(8) << 8 | part(0)
}

fn icon(dot: bool) -> HICON {
    // SAFETY: Windows copies the picture, and only reads as much as there is.
    unsafe {
        let size = GetSystemMetrics(SM_CXSMICON);
        let Some(png) = picture(size, crate::screen::is_taskbar_dark(), dot).and_then(|picture| picture.png()) else { return null_mut() };
        CreateIconFromResourceEx(png.as_ptr(), png.len() as u32, 1, 0x0003_0000, size, size, LR_DEFAULTCOLOR)
    }
}

impl Tray {
    pub fn new(window: HWND, tip: &str) -> Self {
        // SAFETY: a structure of numbers and texts that may all be zero.
        let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = window;
        data.uID = 1;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = MESSAGE;
        data.hIcon = icon(false);
        fill(&mut data.szTip, tip);
        let tray = Self(data);
        tray.add();
        tray
    }

    /// Also when Explorer started again, which forgets all icons.
    pub fn add(&self) {
        // SAFETY: the data lives as long as the call.
        unsafe { Shell_NotifyIconW(NIM_ADD, &self.0) };
    }

    /// Another picture or text, for example when Windows changes between dark and light.
    pub fn change(&mut self, tip: &str, dot: bool) {
        let old = self.0.hIcon;
        self.0.hIcon = icon(dot);
        fill(&mut self.0.szTip, tip);
        // SAFETY: as in add. The old icon is not shown any more after the first call.
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &self.0);
            DestroyIcon(old);
        }
    }

    /// A message from Windows next to the clock.
    pub fn tell(&self, title: &str, text: &str) {
        let mut data = self.0;
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = NIIF_WARNING | if crate::files::is_silent() { NIIF_NOSOUND } else { 0 };
        fill(&mut data.szInfoTitle, title);
        fill(&mut data.szInfo, text);
        // SAFETY: as in add.
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        // SAFETY: as in add.
        unsafe { Shell_NotifyIconW(NIM_DELETE, &self.0) };
    }
}

pub fn make_window(on_message: WNDPROC) -> HWND {
    let class = crate::wide("OddSnapRustTray");
    // SAFETY: the class name lives until the window is made.
    unsafe {
        let module = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW { lpfnWndProc: on_message, hInstance: module, lpszClassName: class.as_ptr(), ..std::mem::zeroed() });
        CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), module, null())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_can_be_loaded() {
        assert!(!icon(false).is_null() && !icon(true).is_null());
    }

    #[test]
    fn it_is_in_one_color_with_a_dot_in_the_corner() {
        let plain = picture(32, true, false).unwrap();
        assert_eq!((plain.width, plain.height), (32, 32));
        assert!(plain.pixels.iter().all(|pixel| pixel & 0xFF_FFFF == 0xFF_FFFF));
        assert!(plain.pixels.iter().filter(|pixel| *pixel >> 24 > 200).count() > 50);
        let dark = picture(32, false, true).unwrap();
        assert_eq!(dark.pixels[25 * 32 + 25], 0xFFEF_4444);
        assert!(dark.pixels[..32 * 16].iter().all(|pixel| pixel & 0xFF_FFFF == 0));
    }
}
