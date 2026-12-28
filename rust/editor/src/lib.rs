//! Drawing on a capture and the editor, without windows: what they show, and what the mouse and the keyboard do. Every
//! system shares it.

mod bars;
pub mod board;
mod board_draw;
pub mod choices;
mod colors;
mod crop;
pub mod editor;
mod ink;
pub mod keys;
mod line;
mod lists;
pub mod menu;
pub mod pictures;
#[cfg(test)]
mod tests;
mod text_bar;
pub mod toolset;
mod show;

pub use bars::Button;
pub use board::{Board, Change, Cursor, Mouse, MouseButton, Options, What, Wish};
pub use choices::Choices;
pub use editor::{Ask, Background, BackgroundQuestion, Editor, Saved};
pub use menu::{Entry, Menu};
