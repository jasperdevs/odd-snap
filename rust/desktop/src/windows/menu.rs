//! Menus of Windows itself, with the icons of OddSnap. They follow the dark or light look of Windows.

use super::picture::Picture;
use super::surface::of;
use crate::handle::Handle;
use crate::menu::{Corner, Entry, Row};
use oddsnap_core::geometry::Point;
use oddsnap_core::icons::IconCache;
use oddsnap_core::look::Look;
use std::ptr::null;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Only documented by those who use it, but every version of Windows 11 and the later ones of 10 have it.
fn follow_the_look_of_windows() {
    type SetPreferredAppMode = unsafe extern "system" fn(i32) -> i32;
    type FlushMenuThemes = unsafe extern "system" fn();
    type Any = unsafe extern "system" fn() -> isize;
    // SAFETY: the two calls have these arguments since version 1903, and 135 took a BOOL before that, for which 1 is fine.
    unsafe {
        let library = LoadLibraryW(super::wide("uxtheme.dll").as_ptr());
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

fn label(entry: &Entry) -> String {
    // A single & would underline the next letter.
    let text = entry.text.replace('&', "&&");
    if entry.shortcut.is_empty() { text } else { format!("{text}\t{}", entry.shortcut) }
}

/// The pictures have to live as long as the menu.
unsafe fn add(menu: HMENU, entry: &Entry, look: &Look, icons: &mut IconCache, pictures: &mut Vec<Picture>) {
    let flags = MF_STRING | if entry.is_chosen { MF_CHECKED } else { 0 } | if entry.is_off { MF_GRAYED } else { 0 };
    AppendMenuW(menu, flags, entry.id, super::wide(&label(entry)).as_ptr());
    if let Some(picture) = entry.icon.and_then(|icon| picture_of(icon, look, icons)) {
        let mut info: MENUITEMINFOW = std::mem::zeroed();
        info.cbSize = size_of::<MENUITEMINFOW>() as u32;
        info.fMask = MIIM_BITMAP;
        info.hbmpItem = picture.bitmap();
        SetMenuItemInfoW(menu, entry.id as u32, 0, &info);
        pictures.push(picture);
    }
}

/// Waits until something is chosen or the menu is closed, while other messages are still handled. So nothing may be
/// borrowed.
pub fn show(owner: Handle, rows: &[Row], at: Point, corner: Corner, right_to_left: bool, look: &Look) -> Option<usize> {
    follow_the_look_of_windows();
    let owner = of(owner);
    let (mut icons, mut pictures) = (IconCache::default(), Vec::new());
    // SAFETY: the menu is destroyed again with those in it, and its texts and pictures live until then.
    unsafe {
        let menu = CreatePopupMenu();
        for row in rows {
            match row {
                Row::Entry(entry) => add(menu, entry, look, &mut icons, &mut pictures),
                Row::Group(name, entries) => {
                    let under = CreatePopupMenu();
                    entries.iter().for_each(|entry| add(under, entry, look, &mut icons, &mut pictures));
                    AppendMenuW(menu, MF_POPUP | MF_STRING, under as usize, super::wide(&name.replace('&', "&&")).as_ptr());
                }
                Row::Line => {
                    AppendMenuW(menu, MF_SEPARATOR, 0, null());
                }
            }
        }
        SetForegroundWindow(owner); // or a click next to the menu does not close it
        let side = side(corner, right_to_left);
        let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | side, at.x, at.y, 0, owner, null());
        PostMessageW(owner, WM_NULL, 0, 0);
        DestroyMenu(menu);
        (chosen > 0).then_some(chosen as usize)
    }
}

/// For `TrackPopupMenu`, which itself changes left and right when text goes the other way.
fn side(corner: Corner, right_to_left: bool) -> u32 {
    let (is_end, down) = match corner {
        Corner::Top => (false, TPM_TOPALIGN),
        Corner::Bottom => (false, TPM_BOTTOMALIGN),
        Corner::TopEnd => (true, TPM_TOPALIGN),
        Corner::BottomEnd => (true, TPM_BOTTOMALIGN),
        Corner::MiddleStart => (false, TPM_VCENTERALIGN),
        Corner::MiddleEnd => (true, TPM_VCENTERALIGN),
    };
    let across = if is_end { TPM_RIGHTALIGN } else { TPM_LEFTALIGN };
    down | across | if right_to_left { TPM_LAYOUTRTL } else { 0 }
}

/// For example because a capture starts.
pub fn close() {
    // SAFETY: takes no pointers. Without a menu it does nothing.
    unsafe { EndMenu() };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_have_their_shortcut_and_no_underlines() {
        let entry = |text: &str, shortcut: &str| label(&Entry { text: text.into(), shortcut: shortcut.into(), ..Default::default() });
        assert_eq!((entry("Copy", "Ctrl+C"), entry("A & B", "")), ("Copy\tCtrl+C".into(), "A && B".into()));
    }
}
