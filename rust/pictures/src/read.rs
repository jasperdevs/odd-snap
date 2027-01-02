//! Reads the words of a picture with their places. The reading itself is done by the system; this gives it the picture
//! enlarged and in strips, so small print is found and a long scrolling capture is not shrunk first.

use crate::paint::{copy, cut};
use crate::scale::stretched;
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;
use oddsnap_core::read_text::{Line, Word};

pub struct Reader<'a> {
    /// The longest side of a picture that `read` takes.
    pub longest_side: i32,
    /// Every line of a picture. Only the words and their places count.
    pub read: &'a mut dyn FnMut(&Image) -> Result<Vec<Line>, String>,
}

/// Lines close to an edge are often skipped, so every strip gets a border.
const BORDER: i32 = 40;
const STRIP: i32 = 700;
const OVERLAP: i32 = 80;

impl Reader<'_> {
    /// `shifted` cuts the strips elsewhere, for a second reading that doesn't repeat the same misses.
    pub fn words(&mut self, image: &Image, scale: f32, shifted: bool) -> Result<Vec<Line>, String> {
        let scale = scale.min((self.longest_side as f32 - 1.0) / (image.width + BORDER * 2) as f32);
        let mut lines = Vec::new();
        let mut top = if shifted { -STRIP / 2 } else { 0 };
        while top < image.height {
            let (from, to) = (top.max(0), (top + STRIP + OVERLAP).min(image.height));
            top += STRIP;
            let (width, height) = (image.width + BORDER * 2, to - from + BORDER * 2);
            let around = image.pixels[(from * image.width) as usize];
            let mut strip = Image { pixels: vec![around; width as usize * height as usize], width, height };
            copy(image, Rect::new(0, from, image.width, to - from), &mut strip, BORDER, BORDER);
            let (wide, tall) = (width as f32 * scale, height as f32 * scale);
            let strip = stretched(&strip, (0.0, 0.0, wide, tall), (wide as i32).max(1), (tall as i32).max(1));

            let scale = f64::from(scale);
            for mut line in (self.read)(&strip)? {
                for word in &mut line.words {
                    *word = Word {
                        x: word.x / scale - f64::from(BORDER),
                        y: word.y / scale - f64::from(BORDER - from),
                        w: word.w / scale,
                        h: word.h / scale,
                        text: std::mem::take(&mut word.text),
                    };
                }
                lines.push(line);
            }
        }
        Ok(lines)
    }

    /// The same for a part of a picture.
    pub fn words_in(&mut self, image: &Image, area: Rect, scale: f32) -> Result<Vec<Line>, String> {
        let mut lines = self.words(&cut(image, area), scale, false)?;
        for word in lines.iter_mut().flat_map(|line| &mut line.words) {
            word.x += f64::from(area.x);
            word.y += f64::from(area.y);
        }
        Ok(lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_where_they_are_in_the_picture() {
        // One black box. What reads it finds only that.
        let mut image = Image { pixels: vec![0xFFFF_FFFF; 300 * 1500], width: 300, height: 1500 };
        for y in 1000..1020 {
            image.pixels[y * 300 + 100..y * 300 + 160].fill(0xFF00_0000);
        }
        let mut sizes = Vec::new();
        let mut read = |strip: &Image| {
            sizes.push((strip.width, strip.height));
            let dark: Vec<(i32, i32)> =
                (0..strip.height).flat_map(|y| (0..strip.width).map(move |x| (x, y))).filter(|(x, y)| strip.pixels[(y * strip.width + x) as usize] & 255 < 128).collect();
            let (Some(first), Some(last)) = (dark.first(), dark.last()) else { return Ok(Vec::new()) };
            let word = Word { text: "box".into(), x: first.0.into(), y: first.1.into(), w: (last.0 + 1 - first.0).into(), h: (last.1 + 1 - first.1).into() };
            Ok(vec![Line { text: "box".into(), words: vec![word] }])
        };
        for (scale, shifted) in [(2.0, false), (2.5, true), (9.0, false)] {
            let lines = Reader { longest_side: 2000, read: &mut read }.words(&image, scale, shifted).unwrap();
            assert!(!lines.is_empty());
            for word in lines.iter().flat_map(|line| &line.words) {
                for (a, b) in [(word.x, 100.0), (word.y, 1000.0), (word.w, 60.0), (word.h, 20.0)] {
                    assert!((a - b).abs() < 1.2, "{word:?}");
                }
            }
        }
        assert_eq!(sizes[..3], [(760, 1720), (760, 1720), (760, 360)]);
        assert!(sizes.iter().all(|size| size.0 < 2000));
        assert_eq!(Reader { longest_side: 2000, read: &mut |_| Err("no".into()) }.words(&image, 2.0, false), Err("no".into()));
    }
}
