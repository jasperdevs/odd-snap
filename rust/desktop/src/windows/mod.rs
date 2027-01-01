//! Windows itself.

pub(crate) mod clipboard;
mod cover;
mod drag;
pub mod events;
pub(crate) mod files;
mod flash;
mod frames;
mod graphics_card;
pub(crate) mod input;
pub mod letters;
pub(crate) mod letters_typed;
mod long;
pub(crate) mod menu;
pub(crate) mod open_with;
pub(crate) mod picture;
pub(crate) mod pointer;
mod print;
mod readable;
pub mod reading;
pub(crate) mod recorded;
pub(crate) mod registry;
pub(crate) mod screen;
pub mod secrets;
pub(crate) mod shortcuts;
pub mod sounds;
pub(crate) mod speaker;
pub(crate) mod surface;
pub(crate) mod this_pc;
#[cfg(test)]
mod times;
pub(crate) mod tray;
pub(crate) mod white;
pub(crate) mod window_list;
mod window_parts;

pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
