//! Pictures and sound for recordings.

use crate::screen::{see_pointer, Pointer};
use crate::system::recorded as system;
use crate::SystemFonts;
use oddsnap_core::geometry::Rect;
use oddsnap_recording::overlay::{InputOverlay, Moment};
use oddsnap_recording::source::{Drawn, Marks, OpenCamera, OpenFrames, SoundSource};
use oddsnap_recording::{Report, Result};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

pub struct Device {
    pub id: String,
    pub name: String,
}

/// Asks the user for what the next `screen` needs, while no window of OddSnap is in the way. Does nothing where nothing is
/// asked. An error is for the user: then nothing can be recorded.
pub fn prepare(pointer: bool) -> std::result::Result<(), String> {
    system::prepare(pointer)
}

/// There will be no recording after `prepare`.
pub fn cancel() {
    system::cancel();
}

/// Pictures of this part of the screen, one after another, without the windows of OddSnap that are not in captures.
/// The second says whether the system puts the pointer in itself. `compatible`: only the oldest way, for PCs where
/// others go wrong. `report` hears what goes wrong meanwhile.
pub fn screen(area: Rect, pointer: bool, compatible: bool, report: Report) -> (OpenFrames, bool) {
    system::screen(area, pointer, compatible, report)
}

/// Whether `screen` can also give pictures of this area with the colors of a video, which is faster. For `Sources::converts`.
#[cfg(all(windows, not(feature = "made-up")))]
pub use system::can_convert;

/// Only Windows does this so far.
#[cfg(any(not(windows), feature = "made-up"))]
pub fn can_convert(_area: Rect, _compatible: bool) -> bool {
    false
}

/// The pointer, clicks and keys as they were when a picture of `area` was taken.
struct OnTop {
    area: Rect,
    pointer: Option<Pointer>,
    input: Option<Moment>,
    fonts: Rc<RefCell<SystemFonts>>,
}

impl Marks for OnTop {
    fn areas(&self) -> Vec<Rect> {
        let place = |pointer: &Pointer| Rect::new(pointer.place.x - self.area.x, pointer.place.y - self.area.y, pointer.place.w, pointer.place.h);
        self.pointer.iter().map(place).chain(self.input.iter().flat_map(Moment::areas)).collect()
    }

    fn look(&self) -> Option<u64> {
        self.pointer.as_ref().filter(|_| self.input.is_none()).map(Pointer::look)
    }

    fn draw(&self, pixels: &mut [u32]) {
        if let Some(pointer) = &self.pointer {
            pointer.draw(pixels, self.area);
        }
        if let Some(input) = &self.input {
            input.paint(pixels, &mut *self.fonts.borrow_mut());
        }
    }
}

/// Puts the pointer, if that is wanted, and clicks and keys on pictures of this part of the screen.
pub fn with_marks(frames: OpenFrames, area: Rect, pointer: bool, marks: Option<Arc<InputOverlay>>) -> OpenFrames {
    if !pointer && marks.is_none() {
        return frames;
    }
    Box::new(move || {
        let fonts: Rc<RefCell<SystemFonts>> = Rc::default();
        let see = move || {
            let pointer = if pointer { see_pointer() } else { None };
            let pointer = pointer.filter(|pointer| !pointer.place.intersect(area).is_empty());
            let input = marks.as_ref().and_then(|marks| marks.observe(area, Some(crate::input::pointer())));
            let is_there = pointer.is_some() || input.is_some();
            is_there.then(|| Box::new(OnTop { area, pointer, input, fonts: fonts.clone() }) as Box<dyn Marks>)
        };
        Ok(Box::new(Drawn { frames: frames()?, see }))
    })
}

pub fn microphones() -> Vec<Device> {
    system::microphones()
}

/// Those that can be recorded. Empty where only all sound together can be.
pub fn speakers() -> Vec<Device> {
    system::speakers()
}

/// None: the one that the system uses.
pub fn microphone(device: Option<String>) -> Box<dyn SoundSource> {
    system::microphone(device)
}

/// The sound that all programs make.
pub fn desktop_sound(device: Option<String>) -> Box<dyn SoundSource> {
    system::desktop_sound(device)
}

pub fn cameras() -> Result<Vec<Device>> {
    system::cameras()
}

pub fn camera(device: Option<String>) -> OpenCamera {
    system::camera(device)
}

#[cfg(all(test, windows, not(feature = "made-up")))]
mod tests {
    use super::*;
    use crate::system::pointer::tests::arrow;
    use oddsnap_core::geometry::Point;
    use oddsnap_recording::overlay::ClickMark;
    use oddsnap_recording::Size;

    #[test]
    fn everything_on_top_is_in_its_areas() {
        let area = Rect::new(-500, 40, 400, 300);
        let click = ClickMark { at: Point { x: 300, y: 80 }, left: true, held: true, progress: 0.5 };
        let input = Moment { picture: Size::new(400, 300), clicks: vec![click], keys: "Ctrl + S".into(), keys_opacity: 1.0 };
        let on_top = |x, input| OnTop { area, pointer: Some(arrow(x, 90)), input, fonts: Rc::default() };
        let mut pixels = vec![0xFF80_8080; 400 * 300];
        let marks = on_top(-450, Some(input));
        marks.draw(&mut pixels);
        let areas = marks.areas();
        assert_eq!((areas.len(), areas[0]), (3, Rect::new(50, 50, 32, 32)));
        let mut drawn = [0; 3];
        for (i, _) in pixels.iter().enumerate().filter(|(_, pixel)| **pixel != 0xFF80_8080) {
            let at = Point { x: i as i32 % 400, y: i as i32 / 400 };
            drawn[areas.iter().position(|area| area.contains(at)).unwrap()] += 1;
        }
        assert!(drawn.iter().all(|count| *count > 20), "{drawn:?}");

        assert_eq!(marks.look(), None); // it changes all the time
        assert_eq!(on_top(-450, None).look(), on_top(-450, None).look());
        assert_ne!(on_top(-450, None).look(), on_top(-449, None).look());
    }
}
