//! Shows the flash of a capture in a window that Windows leaves out of every picture of the screen.

use crate::screen::Monitor;
use crate::white;
use oddsnap_core::flash::{is_wanted, level, LENGTH};
use oddsnap_core::geometry::{Point, Rect};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub enum Shape {
    Plain,
    /// The corners of a window.
    Round,
    /// From the corner of the area.
    Drawn(Vec<Point>),
}

/// On a thread of its own, so the capture goes on.
pub fn show(area: Rect, shape: Shape) {
    let monitors = Monitor::all();
    if !is_wanted(area, &monitors.iter().map(|m| m.area).collect::<Vec<_>>()) {
        return;
    }
    let middle = Point { x: area.x + area.w / 2, y: area.y + area.h / 2 };
    let monitor = monitors.iter().find(|m| m.area.contains(middle)).copied();
    let whole = monitors.iter().any(|m| area.intersect(m.work) == m.work);
    let shape = if whole && matches!(shape, Shape::Round) { Shape::Plain } else { shape };
    let scale = monitor.map_or(1.0, |m| m.scale);
    let mixes_light = monitor.is_some_and(|m| white::mixes_light(&m.name()));
    std::thread::spawn(move || run(area, &shape, scale, mixes_light));
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        _ => DefWindowProcW(window, message, w, l),
    }
}

fn run(area: Rect, shape: &Shape, scale: f32, mixes_light: bool) {
    let class = crate::wide("OddSnapRustFlash");
    // SAFETY: the window belongs to this thread and is gone at the end. A region belongs to the window once it has it.
    unsafe {
        let module = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: module,
            hbrBackground: GetStockObject(WHITE_BRUSH) as HBRUSH,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        });
        let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
        let window = CreateWindowExW(style, class.as_ptr(), null(), WS_POPUP, area.x, area.y, area.w, area.h, null_mut(), null_mut(), module, null());
        // Rather no flash than one in a picture.
        if window.is_null() || SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE) == 0 {
            DestroyWindow(window);
            return;
        }
        let round = (16.0 * scale) as i32;
        let region = match shape {
            Shape::Plain => null_mut(),
            Shape::Round => CreateRoundRectRgn(0, 0, area.w + 1, area.h + 1, round, round),
            Shape::Drawn(points) => {
                let points: Vec<POINT> = points.iter().map(|p| POINT { x: p.x, y: p.y }).collect();
                CreatePolygonRgn(points.as_ptr(), points.len() as i32, ALTERNATE)
            }
        };
        if !region.is_null() && SetWindowRgn(window, region, 0) == 0 {
            DeleteObject(region);
        }
        let show = |ms: f64| SetLayeredWindowAttributes(window, 0, (level(ms, mixes_light) * 255.0).round() as u8, LWA_ALPHA);
        show(0.0);
        ShowWindow(window, SW_SHOWNOACTIVATE);
        UpdateWindow(window);
        DwmFlush();
        let start = Instant::now();
        loop {
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            if ms >= LENGTH {
                break;
            }
            show(ms);
            let mut message: MSG = std::mem::zeroed();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&message);
            }
            let frame = Instant::now();
            if DwmFlush() != 0 || frame.elapsed() < Duration::from_millis(1) {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        DestroyWindow(window);
    }
}
