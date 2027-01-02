//! The loop of the program: what happens outside its windows, what other threads want done here, and timers.

pub use crate::handle::{Handle, NO_WINDOW};
use crate::caught;
use crate::system::events as system;
use std::cell::Cell;

/// What happens outside the windows.
pub enum Event {
    /// The keys of `shortcuts::take`, with its `id`.
    Shortcut { id: i32, modifiers: u32, key: u32 },
    /// The desktop or the user said no to all of them. Only on Linux, where it takes a while.
    ShortcutsRefused,
    /// Nothing on the desktop shows icons of programs, so the menu cannot be reached. Only on Linux.
    NoIcons,
    /// Someone chooses a shortcut and pressed this one.
    Keys(u32, u32),
    /// On the icon.
    Click(Mouse),
    /// The menu of the icon is about to open, for systems that show it themselves. `tray::Tray::set_menu` fills it.
    MenuOpens,
    /// The entry of that menu with this `id`.
    Chosen(usize),
    /// The icon has to be made again, because what showed it started again.
    IconGone,
    /// Light and dark changed, or something else about how the system looks.
    LooksChanged,
    /// Other monitors, or other places or scales of them.
    ScreensChanged,
    Timer(usize),
    /// The system ends the program after this, whatever it is doing.
    Ends,
    /// Command and Q. Only on a Mac.
    Quits,
    /// The system wants these files opened, for example because they were dropped on the icon of the program.
    Open(Vec<std::path::PathBuf>),
    /// The user started the program again, and the system told this one instead of starting another. Only on macOS.
    StartedAgain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mouse {
    Left,
    Middle,
    Right,
}

thread_local! {
    static HAPPENED: Cell<Option<fn(Event)>> = const { Cell::new(None) };
}

/// A mistake in it ends only that.
fn happened_safely(event: Event) {
    if let Some(happened) = HAPPENED.get() {
        caught::run(|| happened(event));
    }
}

/// Before everything else. This thread is the main one from now on. An error, in English, when there is no screen.
pub fn start(happened: fn(Event)) -> Result<(), String> {
    HAPPENED.set(Some(happened));
    system::start(happened_safely)
}

/// Until `quit`.
pub fn run() {
    system::run();
}

/// The program ends after what happens now.
pub fn quit() {
    system::quit();
}

/// From any thread: does it on the main one, after what happens there now. Also while a menu or a question is open.
pub fn post(act: impl FnOnce() + Send + 'static) {
    system::post(Box::new(|| {
        caught::run(act);
    }));
}

/// What other threads wanted until now, for when the loop has ended.
pub fn do_waiting() {
    system::do_waiting();
}

/// `Event::Timer` comes again and again until it is stopped. One that runs already starts anew.
pub fn timer(which: usize, milliseconds: u32) {
    system::timer(which, milliseconds);
}

/// False when it was not running.
pub fn stop_timer(which: usize) -> bool {
    system::stop_timer(which)
}

/// Lets everything else happen until `is_done` says yes. For questions that are asked in the middle of something.
pub fn wait_until(is_done: &dyn Fn() -> bool) {
    system::wait_until(is_done);
}
