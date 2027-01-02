//! The icon in the panel.

use oddsnap_core::image::Image;
use oddsnap_core::look::Color;

const SIDE: i32 = 64;

/// The shape of the logo in one color, with a red dot while something is recorded. Its bytes are as a panel wants them:
/// how solid it is, red, green, blue, not multiplied.
pub fn draw(logo: &Image, is_white: bool, dot: bool) -> (i32, Vec<u8>) {
    // Only its shape counts.
    let shape = logo.pixels.iter().map(|pixel| 0xFF00_0000 | (pixel >> 24)).collect();
    let small = Image { pixels: shape, ..*logo }.scaled(SIDE, SIDE, Color::rgb(0, 0, 0));
    let ink = if is_white { 255 } else { 0 };
    let center = (SIDE - 13) as f32;
    let mut bytes = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for (i, pixel) in small.pixels.iter().enumerate() {
        let (x, y) = ((i as i32 % SIDE) as f32 + 0.5, (i as i32 / SIDE) as f32 + 0.5);
        let away = (x - center).hypot(y - center);
        let inside = |radius: f32| if dot { (radius - away + 0.5).clamp(0.0, 1.0) } else { 0.0 };
        // A ring without anything keeps the dot apart from the logo.
        let logo = (pixel & 255) as f32 / 255.0 * (1.0 - inside(13.0));
        let dot = inside(10.0);
        let color = |red: f32| if dot > 0.0 { red } else { ink as f32 };
        bytes.extend([logo.max(dot) * 255.0 + 0.5, color(239.0), color(68.0), color(68.0)].map(|part| part as u8));
    }
    (SIDE, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_logo_has_one_color_and_maybe_a_dot() {
        let logo = Image { pixels: vec![0xFF12_3456; 128 * 128], width: 128, height: 128 };
        let at = |bytes: &[u8], x: usize, y: usize| bytes[(y * 64 + x) * 4..][..4].to_vec();
        let (side, white) = draw(&logo, true, false);
        assert_eq!((side, at(&white, 5, 5), at(&white, 51, 51)), (64, vec![255; 4], vec![255; 4]));
        let (_, black) = draw(&logo, false, true);
        assert_eq!(at(&black, 5, 5), [255, 0, 0, 0]);
        assert_eq!(at(&black, 51, 51), [255, 239, 68, 68]);
        assert_eq!(at(&black, 51, 39)[0], 0);
        assert_eq!(at(&black, 51, 30)[0], 255);
    }
}
