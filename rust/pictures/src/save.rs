//! A finished picture as a file.

use crate::smaller::fill_see_through;
use crate::webp;
use oddsnap_core::image::{Format, Image};
use std::path::Path;

/// None when this format cannot hold it, for example because it is too long.
pub fn file(image: &Image, format: Format, jpeg_quality: u8) -> Option<Vec<u8>> {
    match format {
        Format::Webp => webp::write(image),
        // These have nothing see-through.
        Format::Jpeg | Format::Bmp if image.pixels.iter().any(|pixel| pixel >> 24 != 255) => {
            let mut solid = image.clone();
            fill_see_through(&mut solid);
            solid.file(format, jpeg_quality)
        }
        _ => image.file(format, jpeg_quality),
    }
}

/// What the ending of a file says. None for one that is no picture, such as a recording.
pub fn format_of(path: &Path) -> Option<Format> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => Some(Format::Png),
        "jpg" | "jpeg" => Some(Format::Jpeg),
        "bmp" => Some(Format::Bmp),
        "webp" => Some(Format::Webp),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_see_through_becomes_white_where_it_has_to() {
        let image = Image { pixels: vec![0x0000_0000; 16], width: 4, height: 4 };
        let bmp = file(&image, Format::Bmp, 90).unwrap();
        assert!(bmp[54..].iter().all(|byte| *byte == 255));
        let webp = file(&image, Format::Webp, 90).unwrap();
        assert_eq!(crate::webp::read(&webp).unwrap().pixels[0] >> 24, 0);
        let formats = ["a.JPG", "a.webp", "a.gif", "a"].map(|name| format_of(Path::new(name)));
        assert_eq!(formats, [Some(Format::Jpeg), Some(Format::Webp), None, None]);
    }
}
