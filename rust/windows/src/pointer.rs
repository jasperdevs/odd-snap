//! Draws the mouse pointer into a capture, for those who want it there.

use crate::screen::{setting, Picture};
use oddsnap_core::geometry::Rect;
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForSystem, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Those of Windows itself. Only these are made larger when the user wants a large pointer.
const OF_WINDOWS: [u16; 14] = [32512, 32513, 32514, 32515, 32516, 32642, 32643, 32644, 32645, 32646, 32648, 32649, 32650, 32651];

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
        let scale = if OF_WINDOWS.iter().any(|id| LoadCursorW(null_mut(), *id as usize as _) == now.hCursor) { scale(&now) } else { 1.0 };
        let large = |n: i32| (f64::from(n) * scale.max(1.0)).round() as i32;
        let place = Rect::new(
            now.ptScreenPos.x - area.x - large(tip_x), now.ptScreenPos.y - area.y - large(tip_y), large(w), large(h),
        );
        let part = place.intersect(Rect::new(0, 0, area.w, area.h));
        let Some(mut picture) = Picture::new(part.w, part.h) else { return };
        let rows = |y: i32| ((part.y + y) * area.w + part.x) as usize;
        for y in 0..part.h {
            picture.pixels_mut()[(y * part.w) as usize..][..part.w as usize].copy_from_slice(&pixels[rows(y)..][..part.w as usize]);
        }
        DrawIconEx(picture.dc, place.x - part.x, place.y - part.y, now.hCursor, place.w, place.h, 0, null_mut(), DI_NORMAL);
        for y in 0..part.h {
            let row = &picture.pixels()[(y * part.w) as usize..][..part.w as usize];
            for (to, from) in pixels[rows(y)..].iter_mut().zip(row) {
                *to = from | 0xFF00_0000;
            }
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
    let chosen = setting::<4>(r"Control Panel\Cursors", "CursorBaseSize").map_or(32, u32::from_le_bytes).clamp(32, 256);
    let (mut dpi, mut same) = (96, 96);
    GetDpiForMonitor(MonitorFromPoint(now.ptScreenPos, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
    let (there, handed) = (GetSystemMetricsForDpi(SM_CXCURSOR, dpi), GetSystemMetricsForDpi(SM_CXCURSOR, GetDpiForSystem()).max(1));
    f64::from(chosen) / 32.0 * f64::from(there) / f64::from(handed)
}
