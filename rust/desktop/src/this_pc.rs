//! Small questions to the system.

use crate::handle::Handle;
use crate::system::this_pc as system;

/// The language that the system shows its texts in, such as "fr-FR".
pub fn language() -> String {
    system::language()
}

/// The language of OddSnap is written from right to left. A Mac puts the buttons of windows on the other side then, from
/// the next start on: it only reads this once.
pub fn set_direction(right_to_left: bool) {
    system::set_direction(right_to_left);
}

/// A date and a time as the user wants them, short.
pub fn date(moment: std::time::SystemTime) -> String {
    system::date(moment)
}

pub fn time(moment: std::time::SystemTime) -> String {
    system::time(moment)
}

/// Ends this program without asking any part of it or of the system to clean up, so nothing can hold that up. All that
/// has to stay must be written by now.
pub fn end_now() -> ! {
    system::end_now()
}

/// Whether a game has the screen to itself.
pub fn has_game() -> bool {
    system::has_game()
}

/// The user is in a window of this program.
pub fn is_in_front() -> bool {
    system::is_in_front()
}

/// The window that has the keyboard, of any program.
pub fn window_in_front() -> Handle {
    system::window_in_front()
}

/// Since this program was started.
#[cfg(all(windows, not(feature = "made-up")))]
pub fn running_for() -> std::time::Duration {
    system::running_for()
}

/// Since the first time that this was asked, which `main` does.
#[cfg(any(not(windows), feature = "made-up"))]
pub fn running_for() -> std::time::Duration {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed()
}

/// The language that the user chose, for the few texts that a system part says by itself. "auto" is that of the system.
pub fn set_language(chosen: &str) {
    system::set_language(chosen);
}

/// Memory that is free but still counts as that of this program.
pub fn give_memory_back() {
    system::give_memory_back();
}

/// Of this program alone, in bytes. None when the system does not say.
pub fn memory_in_use() -> Option<u64> {
    system::memory_in_use()
}

/// The screen stays on until this is dropped.
pub fn keep_awake(why: &str) -> impl Send + 'static {
    system::keep_awake(why)
}
