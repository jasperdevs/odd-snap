//! Pictures and files that may not be larger than something.

use crate::paint::over;
use crate::scale::resized;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder};
use oddsnap_core::image::{Format, Image};

/// None when it is small enough already, or when 0 says that any size is fine.
pub fn with_longest_side(image: &Image, most: i32) -> Option<Image> {
    let longest = image.width.max(image.height);
    if most <= 0 || longest <= most {
        return None;
    }
    let scale = f64::from(most) / f64::from(longest);
    let size = |size: i32| ((f64::from(size) * scale).round_ties_even() as i32).max(1);
    Some(resized(image, size(image.width), size(image.height)))
}

/// JPEG and BMP have nothing see-through, so it becomes white first.
pub fn fill_see_through(image: &mut Image) {
    for pixel in &mut image.pixels {
        *pixel = over(0xFFFF_FFFF, *pixel, 255);
    }
}

fn tight_png(image: &Image) -> Option<Vec<u8>> {
    let whole = image.pixels.iter().all(|p| p >> 24 == 255);
    let color = if whole { ExtendedColorType::Rgb8 } else { ExtendedColorType::Rgba8 };
    let shifts: &[u32] = if whole { &[16, 8, 0] } else { &[16, 8, 0, 24] };
    let bytes: Vec<u8> = image.pixels.iter().flat_map(|p| shifts.iter().map(move |s| (p >> s) as u8)).collect();
    let mut file = Vec::new();
    PngEncoder::new_with_quality(&mut file, CompressionType::Default, FilterType::Adaptive)
        .write_image(&bytes, image.width as u32, image.height as u32, color)
        .ok()?;
    Some(file)
}

/// A file for a limit, giving up as little as possible: first as it is, then as a JPEG, then with fewer pixels.
pub fn fit(image: &Image, most_bytes: u64) -> Option<(Vec<u8>, Format)> {
    let fits = |file: &[u8]| file.len() as u64 <= most_bytes;
    // The usual PNG is made fast, and can be three times as large as one that took longer.
    if let Some(file) = image.png().filter(|file| fits(file)).or_else(|| tight_png(image).filter(|file| fits(file))) {
        return Some((file, Format::Png));
    }
    let mut solid = image.clone();
    fill_see_through(&mut solid);
    let longest = f64::from(solid.width.max(solid.height));
    let mut scale = 1.0;
    loop {
        let smaller = with_longest_side(&solid, ((longest * scale).round_ties_even() as i32).max(1));
        let last = longest * scale < 32.0;
        for quality in [92, 85, 78, 70] {
            // None: too long for a JPEG, so it has to get smaller anyway.
            match smaller.as_ref().unwrap_or(&solid).file(Format::Jpeg, quality) {
                Some(file) if last || fits(&file) => return Some((file, Format::Jpeg)),
                None if last => return None,
                _ => {}
            }
        }
        scale *= 0.8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise() -> Image {
        let mut n = 1u32;
        let pixels = (0..500 * 400).map(|_| {
            n ^= n << 13;
            n ^= n >> 17;
            n ^= n << 5;
            n | 0xFF00_0000
        });
        Image { pixels: pixels.collect(), width: 500, height: 400 }
    }

    #[test]
    fn pictures_fit_into_the_limit() {
        assert_eq!(fit(&noise(), 5_000_000).unwrap().1, Format::Png);
        let (file, format) = fit(&noise(), 40_000).unwrap();
        assert_eq!(format, Format::Jpeg);
        assert!(file.len() <= 40_000);
        assert!(crate::open::read(&file).unwrap().width > 60);
        // Not possible, but it ends.
        assert!(fit(&noise(), 10).unwrap().0.len() > 10);
    }

    #[test]
    fn only_larger_ones_get_smaller() {
        assert!(with_longest_side(&noise(), 0).is_none());
        assert!(with_longest_side(&noise(), 500).is_none());
        let small = with_longest_side(&noise(), 99).unwrap();
        assert_eq!((small.width, small.height), (99, 79));
        assert!(small.pixels.iter().all(|p| p >> 24 == 255));
    }

    #[test]
    fn see_through_becomes_white() {
        let mut image = Image { pixels: vec![0, 0x0012_3456, 0x8000_0000, 0xFF12_3456], width: 4, height: 1 };
        fill_see_through(&mut image);
        assert_eq!(image.pixels, [0xFFFF_FFFF, 0xFFFF_FFFF, 0xFF7F_7F7F, 0xFF12_3456]);
    }
}
