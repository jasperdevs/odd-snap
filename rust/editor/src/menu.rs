//! Menus as data. The system shows them.

use crate::keys;
use oddsnap_core::geometry::Point;

#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    /// A corner of it, in the window.
    pub at: Point,
    /// That corner is the lower left one, for a button at the bottom of a window.
    pub is_above: bool,
    pub entries: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Goes to `menu_chosen`.
    pub id: &'static str,
    /// In the language of the user.
    pub label: String,
    /// As it is written on this system. Can be empty.
    pub shortcut: String,
    pub icon: Option<&'static str>,
    /// The one that is in use.
    pub is_chosen: bool,
    pub is_enabled: bool,
    /// There is a line above it.
    pub starts_group: bool,
}

impl Entry {
    /// `shortcut` is written as on Windows.
    pub fn new(id: &'static str, label: String, shortcut: &str) -> Self {
        Self { id, label, shortcut: keys::shown(shortcut), icon: None, is_chosen: false, is_enabled: true, starts_group: false }
    }
}
