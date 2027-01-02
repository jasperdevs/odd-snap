//! Shortcuts that work in every program. The numbers for Ctrl and so on are those of Windows: Alt 1, Ctrl 2, Shift 4,
//! Windows 8. On macOS Ctrl is Command, and the Windows key is Control.

use crate::system::shortcuts as system;
use std::ops::RangeInclusive;

/// Someone chooses a shortcut now: those that are taken do nothing, and what is pressed comes as `Event::Keys` where a
/// window does not hear it by itself.
pub fn listen(starts: bool) {
    system::listen(starts);
}

/// Gives back those with these numbers. Each part has its own, so none takes away what another still needs.
pub fn release(ids: RangeInclusive<i32>) {
    system::release(ids);
}

/// Takes them out of the settings of a desktop that keeps them. For uninstalling.
pub fn forget() {
    #[cfg(all(target_os = "linux", not(feature = "made-up")))]
    system::forget();
}

/// `word` is its name in the settings file. Some systems keep it, and let the user change the keys that belong to it.
/// `name` is what it does, for systems that show a list of them to the user. False when another program has it, or the system does not allow it.
pub fn take(id: i32, word: &'static str, modifiers: u32, key: u32, name: &str) -> bool {
    system::take(id, word, modifiers, key, name)
}

/// A key for a while: its number, its word, the key and what it does.
pub type ForNow = (i32, &'static str, u32, &'static str);

/// Keys that work whatever has the keyboard, until `release`. All of them or none. False on desktops that would ask the
/// user for each.
pub fn take_for_now(keys: &[ForNow]) -> bool {
    if !system::can_take_for_now() {
        return false;
    }
    let done = keys.iter().all(|(id, word, key, name)| system::take(*id, word, 0, *key, name));
    if !done {
        keys.iter().for_each(|(id, ..)| system::release(*id..=*id));
    }
    done
}

/// After the last `take`: tells the system about all of them at once, where it wants that. False when it says no.
pub fn update() -> bool {
    system::update()
}
