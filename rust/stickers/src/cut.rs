//! What goes into a sticker model, and what is made of its answer. The same as the rembg package does.

use crate::picture::{channels, multiplied};
use crate::scale::{scale, Outside};
use oddsnap_core::image::Image;

/// How a model wants to see a picture.
pub struct Recipe {
    /// It looks at this many pixels, wide and tall.
    pub size: usize,
    /// What is taken off each color, red first, and what it is divided by then.
    pub mean: [f32; 3],
    pub spread: [f32; 3],
    /// The answer still has to be brought between 0 and 1.
    pub squash: bool,
}

fn size(picture: &Image) -> (usize, usize) {
    (picture.width as usize, picture.height as usize)
}

/// Squeezed to the size of the model, all of one color after the other.
pub fn prepare(picture: &Image, recipe: &Recipe) -> Vec<f32> {
    let small = {
        let pixels: Vec<[u8; 4]> = picture.pixels.iter().map(|pixel| multiplied(*pixel)).collect();
        scale(&pixels, size(picture), (recipe.size, recipe.size), Outside::Mirror)
    };
    // The brightest value of the picture counts as 1.
    let brightest = small.iter().flat_map(|pixel| &pixel[..3]).copied().max().unwrap_or(0).max(1);
    let mut values = Vec::with_capacity(small.len() * 3);
    for i in 0..3 {
        let (mean, spread) = (recipe.mean[i], recipe.spread[i]);
        values.extend(small.iter().map(|pixel| (f32::from(pixel[2 - i]) / f32::from(brightest) - mean) / spread));
    }
    values
}

/// 255 is the subject. Stretched so the surest pixel is 255 and the least sure 0.
pub fn mask(answer: &[f32], squash: bool) -> Vec<u8> {
    let solid: Vec<f32> = answer.iter().map(|value| if squash { 1.0 / (1.0 + (-value).exp()) } else { *value }).collect();
    let lowest = solid.iter().copied().fold(f32::MAX, f32::min);
    let range = solid.iter().copied().fold(f32::MIN, f32::max) - lowest;
    solid.iter().map(|value| if range <= 0.0 { 0 } else { ((value - lowest) / range * 255.0) as u8 }).collect()
}

/// The picture, as see-through everywhere as the mask is dark there.
pub fn cut(picture: &Image, mask: &[u8], mask_size: (usize, usize)) -> Image {
    let mask: Vec<[u8; 1]> = mask.iter().map(|value| [*value]).collect();
    let mask = scale(&mask, mask_size, size(picture), Outside::Mirror);
    let pixels = picture.pixels.iter().zip(mask).map(|(pixel, [solid])| {
        let [b, g, r, a] = channels(*pixel);
        match (u32::from(solid) * u32::from(a) / 255) as u8 {
            // What can't be seen has no color either: a file is smaller that way, and nothing of the background is left in it.
            0 => 0,
            solid => u32::from_le_bytes([b, g, r, solid]),
        }
    });
    Image { pixels: pixels.collect(), ..*picture }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_surest_pixel_is_white_and_the_least_sure_black() {
        assert_eq!(mask(&[-2.0, 0.0, 2.0, 6.0], false), [0, 63, 127, 255]);
        // Far below zero is no, far above is yes, zero is undecided.
        let squashed = mask(&[-20.0, 0.0, 20.0, 20.0], true);
        assert!(squashed[0] == 0 && (126..=128).contains(&squashed[1]) && squashed[2] == 255);
    }

    #[test]
    fn an_answer_that_is_the_same_everywhere_cuts_nothing_out() {
        assert_eq!(mask(&[0.5; 4], false), [0; 4]);
        assert_eq!(mask(&[f32::NAN; 4], false), [0; 4]);
    }

    #[test]
    fn the_picture_is_as_see_through_as_the_mask_is_dark() {
        let picture = Image { pixels: vec![0xFFC8_6432; 800], width: 40, height: 20 };
        let mask: Vec<u8> = (0..800).map(|i| if i % 40 < 20 { 255 } else { 0 }).collect();
        let result = cut(&picture, &mask, (40, 20));
        assert_eq!((result.pixels[10 * 40 + 5], result.pixels[10 * 40 + 35]), (0xFFC8_6432, 0));
    }

    #[test]
    fn colors_go_in_red_first() {
        let picture = Image { pixels: vec![0xFFFF_8000; 9], width: 3, height: 3 };
        let recipe = Recipe { size: 2, mean: [0.5; 3], spread: [0.5, 1.0, 1.0], squash: false };
        let values = prepare(&picture, &recipe);
        assert_eq!((values[0], values[11]), (1.0, -0.5));
        assert!((values[4] - (128.0 / 255.0 - 0.5)).abs() < 1e-6);
    }
}
