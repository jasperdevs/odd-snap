//! The windows that OddSnap draws itself. The same for every system: `oddsnap_desktop` has what is different.

pub mod beside;
pub mod flash;
pub mod overlay;
pub mod pane_window;
pub mod pin;
pub mod preview;
pub mod quick_bar;
pub mod recent;
pub mod recording;
pub mod scrolling;
pub mod temporary;
pub mod tip;

use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::Color;
use oddsnap_desktop::surface::{self, InCaptures, Input, Kind, Start};
use oddsnap_desktop::{input, screen, Handle, SystemFonts};
use oddsnap_desktop::screen::Monitor;
use oddsnap_editor::board::SharedFonts;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

thread_local! {
    /// All windows have the same letters, which take a while to load.
    static FONTS: Rc<RefCell<SystemFonts>> = Rc::default();
    static START: Instant = Instant::now();
}

/// The key for menus, and Shift+F10, which not every keyboard needs.
pub fn opens_menu(input: &Input) -> bool {
    matches!(input, Input::Key { code: 0x5D, .. }) || matches!(input, Input::Key { code: 0x79, held, .. } if held.shift && !held.ctrl && !held.alt)
}

pub fn fonts() -> SharedFonts {
    FONTS.with(|fonts| fonts.clone() as SharedFonts)
}

/// Milliseconds, from any moment.
pub fn now() -> u64 {
    START.with(|start| start.elapsed().as_millis() as u64)
}

/// The one with the pointer, or else the main one.
pub fn monitor_under_pointer() -> Option<Monitor> {
    monitor_at(input::pointer())
}

pub fn monitor_at(at: Point) -> Option<Monitor> {
    let all = screen::monitors();
    all.iter().find(|monitor| monitor.area.contains(at)).or(all.first()).copied()
}

/// The one that shows most of this.
pub fn monitor_of(area: Rect) -> Option<Monitor> {
    let shared = |monitor: &Monitor| {
        let part = monitor.area.intersect(area);
        i64::from(part.w) * i64::from(part.h)
    };
    let all = screen::monitors();
    // The first one of those that show the same is the main one.
    all.iter().rev().max_by_key(|monitor| shared(monitor)).copied()
}

/// Around all monitors.
pub fn all_screens() -> Rect {
    screen::monitors().iter().fold(Rect::EMPTY, |all, monitor| all.union(monitor.area))
}

pub fn corner(area: Rect) -> Point {
    Point { x: area.x, y: area.y }
}

/// A window that shows one picture and takes no mouse. It goes when this is dropped.
pub struct Float(pub Handle);

impl Drop for Float {
    fn drop(&mut self) {
        surface::close(self.0);
    }
}

impl Float {
    fn open(area: Rect, in_captures: InCaptures, blends: bool) -> Option<Self> {
        let start = Start { kind: Kind::Float, area, blends, is_click_through: true, in_captures, right_to_left: false };
        surface::open(start, Rc::new(|_, _: Input| false)).map(Self)
    }

    pub fn picture(at: Point, picture: &Image, in_captures: InCaptures) -> Option<Self> {
        let float = Self::open(Rect::new(at.x, at.y, picture.width, picture.height), in_captures, true)?;
        float.show(at, picture);
        surface::show(float.0, false);
        Some(float)
    }

    pub fn color(area: Rect, color: Color, in_captures: InCaptures) -> Option<Self> {
        let float = Self::open(area, in_captures, color.a < 255)?;
        surface::fill(float.0, color);
        surface::show(float.0, false);
        Some(float)
    }

    /// The window becomes as large as the picture.
    pub fn show(&self, at: Point, picture: &Image) {
        put(self.0, at, picture);
    }
}

/// All of a window at once, with its place.
pub fn put(window: Handle, at: Point, picture: &Image) {
    let size = (picture.width, picture.height);
    let place = Rect::new(at.x, at.y, size.0, size.1);
    if surface::area(window) != place {
        surface::place(window, place);
    }
    surface::draw(window, &picture.pixels, size, Rect::new(0, 0, size.0, size.1));
}
