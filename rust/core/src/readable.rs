//! What a screen reader is told about something that OddSnap draws itself. The window part gives it to the system.

use crate::geometry::{Point, Rect};

/// A button.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Readable {
    /// In the language of the user.
    pub name: String,
    /// The key that does the same, or nothing.
    pub shortcut: String,
    /// In the window.
    pub place: Rect,
    /// The one that is chosen, or that stays pressed.
    pub is_on: bool,
    /// The keyboard is on it.
    pub has_focus: bool,
}

impl Readable {
    /// Where a click means this button.
    pub fn middle(&self) -> Point {
        Point { x: self.place.x + self.place.w / 2, y: self.place.y + self.place.h / 2 }
    }
}

/// "Text  (T)" as its name and its key.
pub fn name_and_key(tip: &str) -> (&str, &str) {
    tip.strip_suffix(')').and_then(|tip| tip.rsplit_once(" (")).map_or((tip, ""), |(name, key)| (name.trim_end(), key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tip_has_a_name_and_maybe_a_key() {
        assert_eq!(name_and_key("Text  (T)"), ("Text", "T"));
        assert_eq!(name_and_key("Close"), ("Close", ""));
        assert_eq!(name_and_key("A (b) c"), ("A (b) c", ""));
    }
}
