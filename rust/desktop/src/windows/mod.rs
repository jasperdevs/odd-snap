//! Windows itself.

pub mod letters_typed;
pub mod picture;
pub mod surface;

pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
