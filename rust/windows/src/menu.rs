//! Menus of Windows itself, with the icons of OddSnap. They follow the dark or light look of Windows.

use crate::screen::Picture;
use oddsnap_core::geometry::Point;
use oddsnap_core::icons::IconCache;
use oddsnap_core::look::Look;
use std::ptr::null;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::HBITMAP;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Default)]
pub struct Item {
    pub id: usize,
    /// Already in the language of the user. Empty: a line between groups.
    pub text: String,
    pub shortcut: String,
    pub icon: &'static str,
    pub chosen: bool,
}

/// Only documented by those who use it, but every version of Windows 11 and the later ones of 10 have it.
fn follow_the_look_of_windows() {
    type SetPreferredAppMode = unsafe extern "system" fn(i32) -> i32;
    type FlushMenuThemes = unsafe extern "system" fn();
    type Any = unsafe extern "system" fn() -> isize;
    // SAFETY: the two calls have these arguments since version 1903, and 135 took a BOOL before that, for which 1 is fine.
    unsafe {
        let library = LoadLibraryW(crate::wide("uxtheme.dll").as_ptr());
        if library.is_null() {
            return;
        }
        if let (Some(set), Some(flush)) = (GetProcAddress(library, 135 as *const u8), GetProcAddress(library, 136 as *const u8)) {
            std::mem::transmute::<Any, SetPreferredAppMode>(set)(1);
            std::mem::transmute::<Any, FlushMenuThemes>(flush)();
        }
    }
}

fn picture_of(icon: &str, look: &Look, icons: &mut IconCache) -> Option<Picture> {
    let size = look.px(16);
    let mut picture = Picture::new(size, size)?;
    let (ink, mask) = (look.text, icons.get(icon, false, size));
    for (pixel, cover) in picture.pixels_mut().iter_mut().zip(mask) {
        // Menus want colors that are multiplied by how solid they are.
        let part = |color: u8| u32::from(color) * u32::from(*cover) / 255;
        *pixel = u32::from(*cover) << 24 | part(ink.r) << 16 | part(ink.g) << 8 | part(ink.b);
    }
    Some(picture)
}

/// Waits until something is chosen or the menu is closed, while other messages are still handled. So nothing may be
/// borrowed. `at` is in pixels of the screen, and `align` says
/// which corner or side of the menu is there, as in `TrackPopupMenu`.
pub fn show(owner: HWND, items: &[Item], at: Point, align: u32, look: &Look) -> Option<usize> {
    follow_the_look_of_windows();
    let mut icons = IconCache::default();
    let pictures: Vec<Option<Picture>> =
        items.iter().map(|item| Some(item.icon).filter(|icon| !icon.is_empty()).and_then(|icon| picture_of(icon, look, &mut icons))).collect();
    // SAFETY: the menu is destroyed again, and its texts and pictures live until then.
    unsafe {
        let menu = CreatePopupMenu();
        for (i, item) in items.iter().enumerate() {
            if item.text.is_empty() {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                continue;
            }
            // A single & would underline the next letter.
            let mut text = item.text.replace('&', "&&");
            if !item.shortcut.is_empty() {
                text = format!("{text}\t{}", item.shortcut);
            }
            let chosen = if item.chosen { MF_CHECKED } else { 0 };
            AppendMenuW(menu, MF_STRING | chosen, item.id, crate::wide(&text).as_ptr());
            if let Some(picture) = &pictures[i] {
                let mut info: MENUITEMINFOW = std::mem::zeroed();
                info.cbSize = size_of::<MENUITEMINFOW>() as u32;
                info.fMask = MIIM_BITMAP;
                info.hbmpItem = picture.bitmap() as HBITMAP;
                SetMenuItemInfoW(menu, i as u32, 1, &info);
            }
        }
        SetForegroundWindow(owner); // or a click next to the menu does not close it
        let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | align, at.x, at.y, 0, owner, null());
        PostMessageW(owner, WM_NULL, 0, 0);
        DestroyMenu(menu);
        (chosen > 0).then_some(chosen as usize)
    }
}

pub fn pointer() -> Point {
    let mut p = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
    // SAFETY: Windows fills in the point.
    unsafe { GetCursorPos(&mut p) };
    Point { x: p.x, y: p.y }
}

/// Closes the menu that is open, for example because a capture starts.
pub fn close() {
    // SAFETY: takes no pointers. Without a menu it does nothing.
    unsafe { EndMenu() };
}
