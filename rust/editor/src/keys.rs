//! Keys have the numbers that Windows gives them, like everywhere in the settings.

#[cfg(not(test))]
use oddsnap_core::key_names::HERE;
use oddsnap_core::key_names::Style;
use oddsnap_drawing::Modifiers;

pub const BACKSPACE: u32 = 0x08;
pub const TAB: u32 = 0x09;
pub const ENTER: u32 = 0x0D;
pub const ESCAPE: u32 = 0x1B;
pub const SPACE: u32 = 0x20;
pub const END: u32 = 0x23;
pub const HOME: u32 = 0x24;
pub const LEFT: u32 = 0x25;
pub const UP: u32 = 0x26;
pub const RIGHT: u32 = 0x27;
pub const DOWN: u32 = 0x28;
pub const INSERT: u32 = 0x2D;
pub const DELETE: u32 = 0x2E;
pub const ZERO: u32 = 0x30;
pub const A: u32 = 0x41;
pub const B: u32 = 0x42;
pub const C: u32 = 0x43;
pub const D: u32 = 0x44;
pub const P: u32 = 0x50;
pub const R: u32 = 0x52;
pub const S: u32 = 0x53;
pub const V: u32 = 0x56;
pub const X: u32 = 0x58;
pub const Y: u32 = 0x59;
pub const Z: u32 = 0x5A;
/// Opens the menu of what the keyboard is on.
pub const MENU: u32 = 0x5D;
pub const PAD_ZERO: u32 = 0x60;
pub const PAD_PLUS: u32 = 0x6B;
pub const PAD_MINUS: u32 = 0x6D;
pub const F10: u32 = 0x79;
pub const PLUS: u32 = 0xBB;
pub const MINUS: u32 = 0xBD;

/// The system whose keys are used.
#[cfg(not(test))]
pub(crate) fn here() -> Style {
    HERE
}

// In tests it is Windows, on every system that runs them.
#[cfg(test)]
thread_local!(static PRETENDED: std::cell::Cell<Style> = const { std::cell::Cell::new(Style::Windows) });

#[cfg(test)]
pub(crate) fn here() -> Style {
    PRETENDED.get()
}

/// Until this is dropped, the keys are those of another system.
#[cfg(test)]
#[must_use]
pub(crate) struct Pretended;

#[cfg(test)]
impl Drop for Pretended {
    fn drop(&mut self) {
        PRETENDED.set(Style::Windows);
    }
}

#[cfg(test)]
pub(crate) fn pretend(style: Style) -> Pretended {
    PRETENDED.set(style);
    Pretended
}

/// Whether this undoes, or with true does it again. Ctrl and Alt together write a letter on many keyboards.
pub(crate) fn travels(code: u32, held: Modifiers) -> Option<bool> {
    match code {
        _ if !held.ctrl || held.alt => None,
        Z => Some(held.shift),
        Y if here() != Style::Mac => Some(true),
        _ => None,
    }
}

pub(crate) fn opens_menu(code: u32, held: Modifiers) -> bool {
    !held.ctrl && !held.alt && (code == MENU || code == F10 && held.shift)
}

/// A shortcut as people read it on this system. Written as on Windows, like "Ctrl+Shift+S".
pub fn shown(shortcut: &str) -> String {
    shown_as(shortcut, here())
}

fn shown_as(shortcut: &str, style: Style) -> String {
    // Redo has another key on the other systems.
    let shortcut = if shortcut == "Ctrl+Y" && style != Style::Windows { "Ctrl+Shift+Z" } else { shortcut };
    if style != Style::Mac {
        return shortcut.to_owned();
    }
    // A plus can be the key itself.
    let (held, key) = match shortcut.strip_suffix("++") {
        Some(held) => (held, "+"),
        None => shortcut.rsplit_once('+').unwrap_or(("", shortcut)),
    };
    let signs = [("Alt", '\u{2325}'), ("Shift", '\u{21E7}'), ("Ctrl", '\u{2318}')];
    let key = match key {
        "Up" => "\u{2191}",
        "Down" => "\u{2193}",
        "Left" => "\u{2190}",
        "Right" => "\u{2192}",
        key => key,
    };
    signs.iter().filter(|(name, _)| held.split('+').any(|key| key == *name)).map(|(_, sign)| *sign).chain(key.chars()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_are_written_as_on_each_system() {
        let all = |shortcut| [Style::Windows, Style::Linux, Style::Mac].map(|style| shown_as(shortcut, style));
        assert_eq!(all("Ctrl+Y"), ["Ctrl+Y", "Ctrl+Shift+Z", "\u{21E7}\u{2318}Z"]);
        assert_eq!(all("Ctrl++"), ["Ctrl++", "Ctrl++", "\u{2318}+"]);
        assert_eq!(all("Alt+Up"), ["Alt+Up", "Alt+Up", "\u{2325}\u{2191}"]);
        assert_eq!(all("Del"), ["Del"; 3]);
    }
}
