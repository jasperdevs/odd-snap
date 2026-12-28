//! Reads text in pictures with what the system has for it. From any thread, and slow, so not on the main one.
//! `chosen` is a language tag or "auto", and `own` is what the user reads.

use crate::system::reading as system;
use oddsnap_core::image::Image;
use oddsnap_core::read_text::{in_lines, is_long, Line};
use oddsnap_pictures::read::Reader;
use std::sync::{Mutex, PoisonError};

pub use system::NAME;

/// One picture at a time: each needs a lot of memory, and no system is faster with more.
static ONE: Mutex<()> = Mutex::new(());

const NEW_LINE: &str = if cfg!(windows) { "\r\n" } else { "\n" };

/// Empty when nothing is found, and also when the system has no language for it.
pub fn read(image: &Image, chosen: &str, own: &str) -> Result<String, String> {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    system::read(image, chosen, own)
}

/// For the search in history. A long scrolling capture is read in strips: small letters are lost when it is shrunk.
pub fn read_for_search(image: &Image, chosen: &str, own: &str) -> Result<String, String> {
    if !is_long(image.width, image.height) {
        return read(image, chosen, own);
    }
    let Some((tag, right_to_left)) = system::language(chosen, own) else { return Ok(String::new()) };
    let mut one = |strip: &Image| lines(strip, chosen, own);
    let found = Reader { longest_side: longest_side(), read: &mut one }.words(image, 1.0, false)?;
    Ok(in_lines(&found, &tag, right_to_left, NEW_LINE))
}

/// The words with their places in the picture. Without a language this is an error, because "there is nothing" would be
/// wrong.
pub fn lines(image: &Image, chosen: &str, own: &str) -> Result<Vec<Line>, String> {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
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

#[cfg(all(test, windows, not(feature = "made-up")))]
mod tests {
    use super::*;
    use crate::SystemFonts;
    use oddsnap_core::text::{Fonts, Style};

    #[test]
    fn the_end_of_a_long_capture_is_found() {
        if system::language("auto", "en-US").is_none() {
            eprintln!("NOT TESTED: this Windows has no language for reading text");
            return;
        }
        let mask = SystemFonts::default().draw("Capture the screen\nwith OddSnap 2026", &Style::plain(32.0));
        let (w, h) = (mask.width + 60, 6100);
        let mut long = Image { pixels: vec![0xFFFF_FFFF; (w * h) as usize], width: w, height: h };
        for (i, cover) in mask.cover.iter().enumerate() {
            let (x, y) = (i as i32 % mask.width + 30, i as i32 / mask.width + h - mask.height - 30);
            long.pixels[(y * w + x) as usize] = 0xFF00_0000 | (u32::from(255 - cover) * 0x01_0101);
        }
        let found = read_for_search(&long, "auto", "en-US").unwrap();
        assert!(found.contains("Capture the screen") && found.contains("OddSnap 2026"), "{found}");
    }
}
