//! Drawing on a capture and the editor, without windows: what they show, and what the mouse and the keyboard do. Every
//! system shares it.
#![cfg_attr(test, allow(unused_must_use))]

#[cfg(test)]
mod anything;
pub mod background;
mod bars;
pub mod board;
mod board_draw;
pub mod capture_board;
pub mod choices;
mod colors;
mod crop;
pub mod editor;
pub mod form;
mod ink;
pub mod keys;
mod last_window;
mod line;
mod lists;
pub mod menu;
pub mod pane;
pub mod pictures;
pub mod pin;
pub mod questions;
pub mod recording;
#[cfg(test)]
mod tests;
mod show;
pub mod sticker;
mod text_bar;
pub mod toolset;
#[cfg(test)]
mod window_tests;

pub use bars::Button;
pub use board::{Board, Change, Cursor, Mouse, MouseButton, Options, What, Wish};
pub use capture_board::CaptureBoard;
pub use choices::Choices;
pub use editor::{Ask, Background, BackgroundQuestion, Editor, Saved};
pub use ink::title_back;
pub use menu::{Entry, Menu};
