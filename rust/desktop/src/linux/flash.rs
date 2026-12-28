//! White over a part of the screen for a moment. It has its own thread and connection, so it is smooth while the capture
//! is saved, and goes away whatever happens.

use super::x::X;
use oddsnap_core::geometry::{Point, Rect};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::*;

const STEP: Duration = Duration::from_millis(8);

static RUNS: Mutex<Option<(Sender<()>, std::thread::JoinHandle<()>)>> = Mutex::new(None);

/// The round corners of a window stay as they are in the picture that was taken, so the flash has none of its own.
pub fn flash(area: Rect, outline: Option<Vec<Point>>, _is_window: bool, length: f64, level: fn(f64) -> f64) {
    end();
    let (stop, stops) = channel();
    let run = move || {
        let Some(x) = X::new().ok() else { return };
        let Some(window) = open(&x, area, outline.as_deref(), level(0.0)) else { return };
        let start = Instant::now();
        while stops.recv_timeout(STEP) == Err(RecvTimeoutError::Timeout) {
            let time = start.elapsed().as_secs_f64() * 1000.0;
            if time >= length {
                break;
            }
            let _ = x.c.change_window_attributes(window, &ChangeWindowAttributesAux::new().background_pixel(white(level(time))));
            let _ = x.c.clear_area(false, window, 0, 0, 0, 0);
            x.flush();
        }
        let _ = x.c.destroy_window(window);
        x.wait();
    };
    let thread = std::thread::Builder::new().name("flash".into()).spawn(run);
    if let Ok(thread) = thread {
        *RUNS.lock().unwrap_or_else(PoisonError::into_inner) = Some((stop, thread));
    }
}

/// Before the next picture, which should not have it.
pub fn end() {
    let Some((stop, thread)) = RUNS.lock().unwrap_or_else(PoisonError::into_inner).take() else { return };
    let was_there = !thread.is_finished();
    drop(stop);
    let _ = thread.join();
    if was_there {
        // What was behind it needs a moment to be drawn.
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Its colors are multiplied by how solid they are, so all four parts are the same.
fn white(level: f64) -> u32 {
    (level.clamp(0.0, 1.0) * 255.0).round() as u32 * 0x0101_0101
}

/// The rows of an outline, as X wants them. The same rule as for the picture: inside is where a line crosses it an odd number
/// of times.
fn rows(outline: &[Point], height: i32) -> Vec<Rectangle> {
    let mut rows = Vec::new();
    for y in 0..height {
        let middle = f64::from(y) + 0.5;
        let mut crossed: Vec<f64> = Vec::new();
        for (i, a) in outline.iter().enumerate() {
            let b = outline[(i + 1) % outline.len()];
            let (from, to) = (f64::from(a.y), f64::from(b.y));
            if (from <= middle) != (to <= middle) {
                crossed.push(f64::from(a.x) + (middle - from) / (to - from) * f64::from(b.x - a.x));
            }
        }
        crossed.sort_by(f64::total_cmp);
        for pair in crossed.chunks_exact(2) {
            let (left, right) = (pair[0].round(), pair[1].round());
            if right > left {
                rows.push(Rectangle { x: left as i16, y: y as i16, width: (right - left) as u16, height: 1 });
            }
        }
    }
    rows
}

fn open(x: &X, area: Rect, outline: Option<&[Point]>, level: f64) -> Option<Window> {
    // Without somebody who puts the windows together it would be all white.
    let (visual, colors) = x.blended.filter(|_| x.owner_of(&format!("_NET_WM_CM_S{}", x.screen)) != 0)?;
    let window = x.c.generate_id().ok()?;
    let about = CreateWindowAux::new().background_pixel(white(level)).border_pixel(0).override_redirect(1).colormap(colors);
    let (w, h) = (area.w.max(1) as u16, area.h.max(1) as u16);
    x.c.create_window(32, window, x.root, area.x as i16, area.y as i16, w, h, 0, WindowClass::INPUT_OUTPUT, visual, &about).ok()?.check().ok()?;
    // KDE fades other free windows in, which would take longer than all of this.
    x.set_atoms(window, "_NET_WM_WINDOW_TYPE", &["_NET_WM_WINDOW_TYPE_UTILITY"]);
    // On Wayland KDE does not let clicks through. Nobody clicks again this soon after letting go of the mouse.
    x.c.shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, window, 0, 0, &[]).ok()?;
    if let Some(outline) = outline {
        x.c.shape_rectangles(SO::SET, SK::BOUNDING, ClipOrdering::YX_BANDED, window, 0, 0, &rows(outline, area.h)).ok()?;
    }
    x.c.map_window(window).ok()?;
    x.flush();
    Some(window)
}
