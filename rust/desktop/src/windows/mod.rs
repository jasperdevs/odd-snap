//! Windows itself.

pub mod clipboard;
mod drag;
pub mod events;
pub mod files;
mod flash;
mod frames;
pub mod input;
pub mod letters;
pub mod letters_typed;
pub mod menu;
pub mod open_with;
pub mod picture;
mod print;
pub mod recorded;
pub mod registry;
pub mod secrets;
pub mod shortcuts;
pub mod sounds;
pub mod surface;
pub mod this_pc;
pub mod tray;
pub mod white;
pub mod window_list;
mod window_parts;

pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
