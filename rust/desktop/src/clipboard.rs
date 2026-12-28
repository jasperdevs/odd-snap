//! What is copied, and what others copied.

use crate::system::clipboard as system;
use oddsnap_core::image::Image;
use std::path::Path;

/// As a picture, and as a file for programs that take one. On Linux it is still there after OddSnap ended if a clipboard
/// manager runs. False when the clipboard could not be used.
pub fn copy(image: &Image, path: Option<&Path>) -> bool {
    system::copy(image, path)
}

pub fn copy_text(text: &str) -> bool {
    system::copy_text(text)
}

pub fn copy_file(path: &Path) -> bool {
    system::copy_file(path)
}

pub fn text() -> Option<String> {
    system::text()
}

/// A picture, or a file with one.
pub fn has_picture() -> bool {
    system::has_picture()
}

/// An error is why it could not be read, in English.
pub fn picture() -> Result<Option<Image>, String> {
    system::picture()
}
