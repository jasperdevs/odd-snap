//! Shows the flash of a capture, which no picture of the screen has.

use oddsnap_core::flash::{is_wanted, level, LENGTH};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_desktop::{screen, surface};

pub enum Shape {
    Plain,
    /// The corners of a window.
    Round,
    /// From the corner of the area.
    Drawn(Vec<Point>),
}

/// The capture goes on meanwhile.
pub fn show(area: Rect, shape: Shape, animations: bool) {
    let monitors = screen::monitors();
    if !is_wanted(area, &monitors.iter().map(|monitor| monitor.area).collect::<Vec<_>>(), animations) {
        return;
    }
    let is_whole = monitors.iter().any(|monitor| area.intersect(monitor.work) == monitor.work);
    let is_window = matches!(shape, Shape::Round) && !is_whole;
    let outline = if let Shape::Drawn(outline) = shape { Some(outline) } else { None };
    surface::flash(area, outline, is_window, LENGTH, |ms| level(ms, false));
}
