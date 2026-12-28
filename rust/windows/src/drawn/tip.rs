//! What a button does, beside it after a moment. One for each window that has any.

use super::{fonts, monitor_of, Float};
use oddsnap_core::beside::round_window;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::labels;
use oddsnap_core::look::{Look, CONTROL_RADIUS};
use oddsnap_desktop::surface::{self, InCaptures};
use oddsnap_desktop::Handle;

/// Shorter than what Windows waits.
const DELAY: u32 = 80;

#[derive(Default)]
pub struct Tip {
    /// The button in the window, and what it says.
    wanted: Option<(Rect, String)>,
    shown: Option<Float>,
}

impl Tip {
    /// None when the pointer is over nothing that has one. `timer` is one of the window.
    pub fn want(&mut self, window: Handle, timer: usize, wanted: Option<(Rect, String)>) {
        let wanted = wanted.filter(|(_, text)| !text.is_empty());
        if self.wanted == wanted {
            return;
        }
        // From one button to the next there is no waiting.
        let delay = if self.shown.take().is_some() { 1 } else { DELAY };
        self.wanted = wanted;
        if self.wanted.is_some() { surface::set_timer(window, timer, delay) } else { surface::stop_timer(window, timer) }
    }

    /// The mouse was pressed, or the window goes.
    pub fn hide(&mut self, window: Handle, timer: usize) {
        self.shown = None;
        surface::stop_timer(window, timer);
    }

    /// The timer came.
    pub fn show(&mut self, window: Handle, look: &Look, in_captures: InCaptures) {
        let Some((button, text)) = &self.wanted else { return };
        let inside = surface::area(window);
        let button = Rect::new(button.x + inside.x, button.y + inside.y, button.w, button.h);
        let Some(monitor) = monitor_of(button) else { return };
        let fonts = fonts();
        let size = labels::tip(look, &mut *fonts.borrow_mut(), text);
        let place = labels::place_tip(look, size, button, button, monitor.area);
        let radius = (CONTROL_RADIUS as f32 * look.scale).round() as i32;
        let picture = round_window(size, radius, look.surface, |to| labels::draw_tip(to, look, &mut *fonts.borrow_mut(), text, Rect::new(0, 0, size.0, size.1)));
        self.shown = Float::picture(Point { x: place.x, y: place.y }, &picture, in_captures);
    }
}
