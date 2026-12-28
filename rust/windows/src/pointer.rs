//! Draws the mouse pointer into a capture, for those who want it there.

use crate::screen::{setting, Picture};
use oddsnap_core::geometry::Rect;
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForSystem, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Those of Windows itself. Only these are made larger when the user wants a large pointer.
/// With the names that the registry has for their files.
const OF_WINDOWS: [(u16, &str); 14] = [
    (32512, "Arrow"), (32513, "IBeam"), (32514, "Wait"), (32515, "Crosshair"), (32516, "UpArrow"), (32642, "SizeNWSE"), (32643, "SizeNESW"),
    (32644, "SizeWE"), (32645, "SizeNS"), (32646, "SizeAll"), (32648, "No"), (32649, "Hand"), (32650, "AppStarting"), (32651, "Help"),
];
const FOLDER: &str = r"Control Panel\Cursors";

/// `area` is what the picture shows of the screen.
pub fn draw(pixels: &mut [u32], area: Rect) {
    // SAFETY: every handle that is made here is freed here, and the picture is as large as what is drawn on.
    unsafe {
        let mut now: CURSORINFO = std::mem::zeroed();
        now.cbSize = size_of::<CURSORINFO>() as u32;
        if GetCursorInfo(&mut now) == 0 || now.flags & CURSOR_SHOWING == 0 || now.hCursor.is_null() {
            return;
        }
        let Some((w, h, tip_x, tip_y)) = measure(now.hCursor) else { return };
        let name = OF_WINDOWS.iter().find(|(id, _)| LoadCursorW(null_mut(), *id as usize as _) == now.hCursor).map(|(_, name)| *name);
        let scale = if name.is_some() { scale(&now) } else { 1.0 };
        let large = |n: i32| (f64::from(n) * scale.max(1.0)).round() as i32;
        let (w, h, mut tip_x, mut tip_y) = (large(w), large(h), large(tip_x), large(tip_y));
        // Its file has a sharper one of that size. Without one it is stretched.
        let sharp = name.filter(|_| scale > 1.0).and_then(|name| load_large(name, w, h));
        if let Some((_, x, y)) = sharp {
            (tip_x, tip_y) = (x, y);
        }
        let place = Rect::new(now.ptScreenPos.x - area.x - tip_x, now.ptScreenPos.y - area.y - tip_y, w, h);
        draw_at(pixels, area, sharp.map_or(now.hCursor, |(pointer, ..)| pointer), place);
        if let Some((pointer, ..)) = sharp {
            DestroyCursor(pointer);
        }
    }
}

unsafe fn draw_at(pixels: &mut [u32], area: Rect, pointer: HCURSOR, place: Rect) {
    let part = place.intersect(Rect::new(0, 0, area.w, area.h));
    let Some(mut picture) = Picture::new(part.w, part.h) else { return };
    let rows = |y: i32| ((part.y + y) * area.w + part.x) as usize;
    for y in 0..part.h {
        picture.pixels_mut()[(y * part.w) as usize..][..part.w as usize].copy_from_slice(&pixels[rows(y)..][..part.w as usize]);
    }
    DrawIconEx(picture.dc, place.x - part.x, place.y - part.y, pointer, place.w, place.h, 0, null_mut(), DI_NORMAL);
    for y in 0..part.h {
        let row = &picture.pixels()[(y * part.w) as usize..][..part.w as usize];
        for (to, from) in pixels[rows(y)..].iter_mut().zip(row) {
            *to = from | 0xFF00_0000;
        }
    }
}

/// From the file of the theme, with the place that points. The caller frees it.
unsafe fn load_large(name: &str, w: i32, h: i32) -> Option<(HCURSOR, i32, i32)> {
    let (key, name) = (crate::wide(FOLDER), crate::wide(name));
    let mut file = [0u16; 1024];
    let mut size = size_of_val(&file) as u32;
    // Windows also fills in names like %SystemRoot%.
    if RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), file.as_mut_ptr() as _, &mut size) != 0 || file[0] == 0 {
        return None;
    }
    let pointer = LoadImageW(null_mut(), file.as_ptr(), IMAGE_CURSOR, w, h, LR_LOADFROMFILE);
    if pointer.is_null() {
        return None;
    }
    match measure(pointer) {
        Some((wide, high, x, y)) if (wide, high) == (w, h) => Some((pointer, x, y)),
        _ => {
            DestroyCursor(pointer);
            None
        }
    }
}

unsafe fn measure(pointer: HCURSOR) -> Option<(i32, i32, i32, i32)> {
    let mut info: ICONINFO = std::mem::zeroed();
    if GetIconInfo(pointer, &mut info) == 0 {
        return None;
    }
    let mut bitmap: BITMAP = std::mem::zeroed();
    let has_color = !info.hbmColor.is_null();
    let found = GetObjectW(if has_color { info.hbmColor } else { info.hbmMask }, size_of::<BITMAP>() as i32, &mut bitmap as *mut BITMAP as _);
    DeleteObject(info.hbmMask);
    DeleteObject(info.hbmColor);
    // Without colors there are two pictures above each other.
    let height = if has_color { bitmap.bmHeight } else { bitmap.bmHeight / 2 };
    (found != 0).then_some((bitmap.bmWidth, height, info.xHotspot as i32, info.yHotspot as i32))
}

/// How much larger than what programs get the pointer is on the screen.
unsafe fn scale(now: &CURSORINFO) -> f64 {
    let chosen = setting::<4>(FOLDER, "CursorBaseSize").map_or(32, u32::from_le_bytes).clamp(32, 256);
    let (mut dpi, mut same) = (96, 96);
    GetDpiForMonitor(MonitorFromPoint(now.ptScreenPos, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
    let (there, handed) = (GetSystemMetricsForDpi(SM_CXCURSOR, dpi), GetSystemMetricsForDpi(SM_CXCURSOR, GetDpiForSystem()).max(1));
    f64::from(chosen) / 32.0 * f64::from(there) / f64::from(handed)
}
