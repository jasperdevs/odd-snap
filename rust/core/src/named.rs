//! What tips and screen readers say about something that OddSnap draws itself.

use crate::geometry::Rect;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    #[default]
    Button,
    Text,
    Picture,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Named {
    pub name: String,
    /// The tip. Of a text it is all of it, also when that was too long to show.
    pub help: String,
    pub role: Role,
    /// In the window.
    pub place: Rect,
    /// It stays pressed.
    pub is_on: bool,
    /// The keyboard is on it.
    pub has_focus: bool,
}

impl Named {
    pub fn new(role: Role, name: &str, help: &str, place: Rect) -> Self {
        Self { name: name.into(), help: help.into(), role, place, is_on: false, has_focus: false }
    }
}
