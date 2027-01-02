//! A window that OddSnap draws itself: the capture screen, previews, the editor, pinned captures, bars.

use crate::{caught, Handle};
use crate::system::surface as system;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::look::{Color, Look};
use oddsnap_core::readable::Readable;
use oddsnap_core::region::Region;
use oddsnap_drawing::Modifiers;
use oddsnap_editor::{Cursor, MouseButton};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// Covers its place above everything, also panels, docks and full screen programs, and takes the keyboard. Escape
    /// comes also when the system does not give it that. Not in captures of others where the system can leave it out. Made
    /// once: it is shown and hidden again and again.
    Cover,
    /// Small, without a frame, above everything and in no list of windows. It only takes the keyboard with `activate`.
    Float,
    /// With the title bar and buttons of the system.
    Titled {
        title: String,
        /// The smallest and largest that the inside may be. The same twice for one that cannot be changed.
        smallest: (i32, i32),
        largest: (i32, i32),
        /// It belongs to this window, which takes no input until it closes.
        owner: Handle,
        /// Above the windows of other programs too.
        is_on_top: bool,
        /// Not in the lists of windows that the system has.
        is_tool: bool,
    },
}

/// Whether pictures and recordings of the screen, by OddSnap or by others, have a window. Where the system cannot leave out
/// windows, `hide_from_picture` hides them for a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InCaptures {
    Always,
    /// Unless the user wants to keep OddSnap out, see `keep_out`.
    Usually,
    /// Then there is no window if it cannot be left out while something is recorded.
    Never,
}

#[derive(Clone, Debug)]
pub struct Start {
    pub kind: Kind,
    /// On the screen, without a frame.
    pub area: Rect,
    /// It has see-through parts.
    pub blends: bool,
    /// The mouse goes to whatever is below.
    pub is_click_through: bool,
    pub in_captures: InCaptures,
    pub right_to_left: bool,
}

/// What a window is told. Places are in the window, in pixels.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Move { at: Point, on_screen: Point },
    /// The pointer went elsewhere. Not while a button is held.
    Leave,
    /// `clicks`: how often in a row, quickly and in one place. `is_pen`: not a mouse, touchpad or finger.
    Press { button: MouseButton, at: Point, on_screen: Point, clicks: u32, is_pen: bool },
    Release { button: MouseButton, at: Point, on_screen: Point },
    /// The buttons that were held are not any more, but nobody let go of them here: a menu opened, for example.
    LostMouse,
    /// Whole steps, positive is up. Fine wheels and touchpads add up.
    Wheel { steps: i32, at: Point },
    /// On macOS Command counts as Ctrl.
    Key { code: u32, held: Modifiers, repeats: bool },
    KeyUp { code: u32 },
    /// Letters that were typed. Comes after `Key`, and not when its answer was yes.
    Text(String),
    /// Letters that are still put together, with the caret in them. Empty when that ends.
    Composing(String, usize),
    /// Whether it has the keyboard.
    Focus(bool),
    /// The inside has this size now.
    Resized(i32, i32),
    /// It is on a monitor with another scale, or the monitor changed.
    Scaled(f32),
    /// Light and dark changed, or something else about how the system looks.
    LooksChanged,
    ScreensChanged,
    /// The user wants to close it. It stays until `close`.
    CloseWanted,
    /// Only after `take_files`.
    Dropped(Vec<PathBuf>),
    /// `set_timer`, once.
    Timer(usize),
    /// The answer to `want_draw`: now is the time to call `draw`. `Kind::Cover` also gets it when its picture is lost.
    Draw,
    /// It is gone. The last thing it hears, whoever closed it.
    Gone,
}

/// Gets what happens. The answer only counts for `Key`: yes when the key did something. It can close windows and open
/// others, also its own, so nothing may be borrowed while it is called. It can also be called again from inside.
pub type Listener = dyn Fn(Handle, Input) -> bool;

/// Not seen until `show`. None when the system has no window for it.
pub fn open(start: Start, listener: std::rc::Rc<Listener>) -> Option<Handle> {
    // A mistake in it ends only what it was doing.
    system::open(start, std::rc::Rc::new(move |window, input| caught::run(|| listener(window, input)).unwrap_or(false)))
}

/// Without asking. Without a window this and everything below does nothing.
pub fn close(window: Handle) {
    system::close(window);
}

pub fn show(window: Handle, activate: bool) {
    system::show(window, activate);
}

pub fn hide(window: Handle) {
    system::hide(window);
}

/// For `Kind::Cover`, before its picture is there: does what takes time and nobody sees. Pictures of the screen that are
/// taken now do not have it. Then `draw` and `show`, or `hide` when nothing comes of it. Long before is good too.
pub fn get_ready(window: Handle, area: Rect) {
    #[cfg(all(windows, not(feature = "made-up")))]
    system::get_ready(window, area);
    #[cfg(any(not(windows), feature = "made-up"))]
    system::place(window, area);
}

/// What the window looks like. `pixels` are as many as `size` says, blue in the lowest byte. With `blends` their colors
/// are multiplied by how solid they are. `part`: where something changed. If the window has another size, it gets this
/// one, all at once when the system can. Before `show` it is what is seen first, so it never flashes empty.
pub fn draw(window: Handle, pixels: &[u32], size: (i32, i32), part: Rect) {
    system::draw(window, pixels, size, part);
}

/// The same when only these parts changed: a few lines far from each other are much less than the area around them.
pub fn draw_parts(window: Handle, pixels: &[u32], size: (i32, i32), parts: &Region) {
    /// More of them take longer than what is between them.
    const MOST: usize = 24;
    let around = parts.bounds();
    let in_all: i64 = parts.parts().iter().map(|part| i64::from(part.w) * i64::from(part.h)).sum();
    // The Mac always gets a whole picture.
    if cfg!(target_os = "macos") || parts.parts().len() > MOST || in_all * 2 > i64::from(around.w) * i64::from(around.h) {
        if !around.is_empty() {
            draw(window, pixels, size, around);
        }
        return;
    }
    parts.parts().iter().for_each(|part| draw(window, pixels, size, *part));
}

/// `Input::Draw` comes once, after the input that waits already and not more often than the monitor shows pictures. So many
/// moves of the mouse are drawn as one. Asking again before it came changes nothing. Not while the window is hidden.
pub fn want_draw(window: Handle) {
    system::want_draw(window);
}

/// One color all over instead of a picture, for large windows. It can be see-through with `blends`.
pub fn fill(window: Handle, color: Color) {
    system::fill(window, color);
}

/// The shadow that the system gives its windows, for a pinned capture. Windows has none for these.
pub fn add_shadow(window: Handle) {
    system::add_shadow(window);
}

/// On a Mac the surface of `look` becomes glass in this part of the window, with the round corners of a surface. What is
/// drawn does not change: `draw` takes the color of the surface out. `solid`: parts that stay as they are, such as pictures.
/// For windows with `blends`. Before `draw`, and again when a place or the look changed. No glass for an empty area.
pub fn set_glass(window: Handle, look: &Look, area: Rect, solid: &[Rect]) {
    system::set_glass(window, look, area, solid);
}

/// How solid all of it is, from 0 to 1.
pub fn set_opacity(window: Handle, opacity: f32) {
    system::set_opacity(window, opacity);
}

/// The inside of it goes there.
pub fn place(window: Handle, area: Rect) {
    system::place(window, area);
}

/// The inside of it on the screen.
pub fn area(window: Handle) -> Rect {
    system::area(window)
}

/// What the frame adds on each side of a titled window on a monitor with this scale: left, top, right, bottom.
pub fn frame(scale: f32, can_be_sized: bool) -> [i32; 4] {
    system::frame(scale, can_be_sized)
}

/// The scale of the monitor it is on.
pub fn scale(window: Handle) -> f32 {
    system::scale(window)
}

/// In front of the other windows and with the keyboard, also when it was minimized. If a window that belongs to it is
/// open, that one gets the keyboard.
pub fn activate(window: Handle) {
    system::activate(window);
}

/// Above other windows that want to be above everything.
pub fn raise(window: Handle) {
    system::raise(window);
}

pub fn set_title(window: Handle, title: &str) {
    system::set_title(window, title);
}

/// The title bar looks like the rest, where the system allows that.
pub fn color_title(window: Handle, color: Color, is_dark: bool) {
    system::color_title(window, color, is_dark);
}

/// None hides it. `Turn` is a picture of OddSnap, see `oddsnap_editor`.
pub fn set_cursor(window: Handle, cursor: Option<Cursor>) {
    system::set_cursor(window, cursor);
}

/// Where the caret is, so letters can be put together there. None when nothing is typed, and then keys are only keys.
pub fn set_caret(window: Handle, caret: Option<Rect>) {
    system::set_caret(window, caret);
}

/// Files can be dropped on it.
pub fn take_files(window: Handle) {
    system::take_files(window);
}

/// `Input::Timer` comes once after this time. One that runs already starts anew.
pub fn set_timer(window: Handle, which: usize, milliseconds: u32) {
    system::set_timer(window, which, milliseconds);
}

/// `Input::Timer` comes once, when the monitor shows its next picture. For something that moves.
pub fn next_frame(window: Handle, which: usize) {
    system::next_frame(window, which);
}

pub fn stop_timer(window: Handle, which: usize) {
    system::stop_timer(window, which);
}

/// What is drawn in it, for screen readers. Called again when that changes. Pressing one with a screen reader is a click
/// in the middle of it: `Input::Move`, `Press` and `Release`.
pub fn set_readable(window: Handle, parts: Vec<Readable>) {
    system::set_readable(window, parts);
}

/// Until the button of the mouse is up: gives a file to another program. True when one took it. `picture` is what is
/// seen under the pointer.
pub fn drag(window: Handle, file: &std::path::Path, picture: Option<&oddsnap_core::image::Image>) -> Result<bool, String> {
    system::drag(window, file, picture)
}

/// Leaves all windows that are `InCaptures::Usually` out of captures, now and later, and those of the settings too. Does
/// nothing where the system cannot do that.
pub fn keep_out(keeps: bool) {
    system::keep_out(keeps);
}

/// Hides those that would be in a picture of the screen, for systems that cannot leave them out, until this is dropped.
/// Waits until they are really gone.
pub fn hide_from_picture() -> Hidden {
    Hidden(system::hide_from_picture())
}

pub struct Hidden(Vec<Handle>);

impl Drop for Hidden {
    fn drop(&mut self) {
        system::show_again(&self.0);
    }
}

/// White over a part of the screen for a moment, that no picture of the screen has. `level` says how solid it is after so
/// many milliseconds, for `length`. Nobody waits for it. `outline` is from the corner of the area, `is_window` for one
/// with the round corners of a window.
pub fn flash(area: Rect, outline: Option<Vec<Point>>, is_window: bool, length: f64, level: fn(f64) -> f64) {
    system::flash(area, outline, is_window, length, level);
}

/// Whether a window can be shown while a picture of the screen is taken and not be in it.
pub fn can_leave_out() -> bool {
    #[cfg(all(windows, not(feature = "made-up")))]
    return system::can_leave_out();
    #[cfg(any(not(windows), feature = "made-up"))]
    false
}

/// Without a compositor windows cannot be see-through.
pub fn can_blend() -> bool {
    system::can_blend()
}
