//! Shortcuts that work in every program. The numbers for Ctrl and so on are those of Windows: Alt 1, Ctrl 2, Shift 4,
//! Windows 8. On macOS Ctrl is Command, and the Windows key is Control.

use crate::system::shortcuts as system;

/// Someone chooses a shortcut now: those that are taken do nothing, and what is pressed comes as `Event::Keys` where a
/// window does not hear it by itself.
pub fn listen(starts: bool) {
    system::listen(starts);
}

/// Gives back all with an `id` up to this.
pub fn release(most: i32) {
    system::release(most);
}

/// `word` is its name in the settings file. Some systems keep it, and let the user change the keys that belong to it.
/// `name` is what it does, for systems that show a list of them to the user. `is_own`: the user chose it, and did not only
/// leave it as it was. False when another program has it, or the system does not allow it.
pub fn take(id: i32, word: &'static str, modifiers: u32, key: u32, is_own: bool, name: &str) -> bool {
    system::take(id, word, modifiers, key, is_own, name)
}

/// After the last `take`: tells the system about all of them at once, where it wants that. False when it says no.
pub fn update() -> bool {
    system::update()
}
