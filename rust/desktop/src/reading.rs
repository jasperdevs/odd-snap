//! Reads text in pictures with what the system has for it. From any thread, and slow, so not on the main one.
//! `chosen` is a language tag or "auto", and `own` is what the user reads.

use crate::system::reading as system;
use oddsnap_core::image::Image;
use oddsnap_core::read_text::Line;

/// Empty when nothing is found, and also when the system has no language for it.
pub fn read(image: &Image, chosen: &str, own: &str) -> Result<String, String> {
    system::read(image, chosen, own)
}

/// The words with their places in the picture. Without a language this is an error, because "there is nothing" would be
/// wrong.
pub fn lines(image: &Image, chosen: &str, own: &str) -> Result<Vec<Line>, String> {
    system::lines(image, chosen, own)
}

/// Of a picture that can be read.
pub fn longest_side() -> i32 {
    system::longest_side()
}

/// The tags of the languages that can be read, and their names in the language of the user.
pub fn languages() -> Vec<(String, String)> {
    system::languages()
}
