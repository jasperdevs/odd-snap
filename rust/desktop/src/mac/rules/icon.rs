//! The icon in the menu bar.

use oddsnap_core::image::Image;
use oddsnap_core::look::Color;

const PICTURE: &[u8] = include_bytes!("../../../../../src/OddSnap/Assets/oddsnap_square.png");
pub const SIZE: i32 = 64;
/// How far the middle of the dot is from the right and the bottom, and how much room it has around it.
const ROOM: f32 = 13.0;
const DOT: f32 = 10.0;

/// All black: macOS gives it the color that fits the menu bar.
pub fn draw(dot: bool) -> Image {
    let logo = oddsnap_pictures::open::read(PICTURE).unwrap_or(Image { pixels: vec![0; 1], width: 1, height: 1 });
    // Only how solid it is counts, so that is made smaller as if it was a color.
    let solid = |pixel: &u32| 0xFF00_0000 | ((pixel >> 24) * 0x01_0101);
    let gray = Image { pixels: logo.pixels.iter().map(solid).collect(), ..logo };
    let mut small = gray.scaled(SIZE, SIZE, Color::rgb(0, 0, 0));
    for (i, pixel) in small.pixels.iter_mut().enumerate() {
        let mut alpha = *pixel & 255;
        if dot {
            let middle = SIZE as f32 - ROOM;
            let (x, y) = (i as i32 % SIZE, i as i32 / SIZE);
            let far = (x as f32 + 0.5 - middle).hypot(y as f32 + 0.5 - middle);
            let inside = |radius: f32| (radius + 0.5 - far).clamp(0.0, 1.0);
            alpha = (alpha as f32 * (1.0 - inside(ROOM)) + 255.0 * inside(DOT)).round().min(255.0) as u32;
        }
        *pixel = alpha << 24;
    }
    small
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_black_and_has_a_dot_with_room_around_it() {
        let alpha = |image: &Image, x: i32, y: i32| image.pixels[(y * SIZE + x) as usize] >> 24;
        let (plain, dotted) = (draw(false), draw(true));
        assert_eq!((plain.width, plain.height), (SIZE, SIZE));
        assert!(plain.pixels.iter().all(|pixel| pixel & 0xFF_FFFF == 0));
        assert!(plain.pixels.iter().any(|pixel| pixel >> 24 == 255) && plain.pixels.iter().any(|pixel| pixel >> 24 == 0));
        assert_eq!([alpha(&dotted, 51, 51), alpha(&dotted, 51, 39)], [255, 0]);
        assert_eq!(dotted.pixels[..(SIZE * 30) as usize], plain.pixels[..(SIZE * 30) as usize]);
    }
}
