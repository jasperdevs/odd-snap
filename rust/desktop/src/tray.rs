//! The icon in the menu bar of a Mac, or in the panel of a Linux desktop.

use crate::menu::Row;
use crate::system::tray as system;

pub struct Tray(system::Tray);

impl Tray {
    /// Not seen until `add`.
    pub fn new(tip: &str) -> Self {
        Self(system::Tray::new(tip))
    }

    /// Shows it. Also after `Event::IconGone`.
    pub fn add(&self) {
        self.0.add();
    }

    /// `dot`: a red one, while something is recorded.
    pub fn change(&mut self, tip: &str, dot: bool) {
        self.0.change(tip, dot);
    }

    /// For systems that open the menu themselves. The answer to `Event::MenuOpens`.
    pub fn set_menu(&self, rows: Vec<Row>) {
        self.0.set_menu(rows);
    }

    /// A message in the notifications of the system, without a sound.
    pub fn tell(&self, title: &str, text: &str) {
        self.0.tell(title, text);
    }
}
