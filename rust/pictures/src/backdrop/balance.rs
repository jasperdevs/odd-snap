//! Evens out the empty space around what is in a screenshot, so one that was cut out in a hurry looks neat.

use super::style::Style;
use crate::paint::{area, blank, channel, fill_with, rectangle, Inside};
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;

/// The part of the screenshot to keep, and how much empty space it gets on each side.
pub fn measure(source: &Image, style: &Style) -> (Rect, i32) {
    let whole = Rect::new(0, 0, source.width, source.height);
    let Some(content) = Some(source).filter(|_| style.even_margins).and_then(content) else { return (whole, 0) };
    // The narrowest side decides, within reason.
    let longest = f64::from(source.width.max(source.height));
    let narrowest = content.x.min(content.y).min(source.width - content.right()).min(source.height - content.bottom());
    (content, f64::from(narrowest).clamp(longest * 0.025, longest * 0.06).round_ties_even() as i32)
}

/// The evened out screenshot, or none when it stays as it is.
pub fn apply(source: &Image, style: &Style) -> Option<Image> {
    let (part, margin) = measure(source, style);
    if margin == 0 {
        return None;
    }
    let mut result = blank(part.w + margin * 2, part.h + margin * 2, source.pixels[0])?;
    let at = Rect::new(margin, margin, part.w, part.h);
    fill_with(&mut result, &[rectangle(area(at))], Inside::Odd, at, |x, y| {
        source.pixels[((y - margin + part.y) * source.width + x - margin + part.x) as usize]
    });
    Some(result)
}

/// Everything that differs from the plain color around it. None when the edges are not one color.
fn content(source: &Image) -> Option<Rect> {
    let first = *source.pixels.first()?;
    let plain = |pixel: &u32| [0, 8, 16, 24].iter().all(|shift| channel(*pixel, *shift).abs_diff(channel(first, *shift)) <= 10);
    let rows: Vec<&[u32]> = source.pixels.chunks_exact(source.width as usize).collect();
    let (mut top, mut bottom) = (None, 0);
    let (mut left, mut right) = (source.width as usize, 0);
    for (y, row) in rows.iter().enumerate() {
        if let Some(from) = row.iter().position(|pixel| !plain(pixel)) {
            top = top.or(Some(y));
            bottom = y + 1;
            left = left.min(from);
            right = right.max(row.iter().rposition(|pixel| !plain(pixel)).map_or(0, |to| to + 1));
        }
    }
    let top = top?;
    let touches = top == 0 || bottom == rows.len() || left == 0 || right == source.width as usize;
    (!touches).then(|| Rect::edges(left as i32, top as i32, right as i32, bottom as i32))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn even() -> Style {
        Style { even_margins: true, ..Style::default() }
    }

    #[test]
    fn margins_are_the_same_on_every_side() {
        let source = super::super::render::tests::sloppy();
        let result = apply(&source, &even()).unwrap();
        assert_eq!((result.width, result.height), (500 + 22 * 2, 300 + 22 * 2));
        assert!(apply(&source, &Style::default()).is_none());
    }

    #[test]
    fn pictures_that_fill_the_screenshot_are_left_alone() {
        let mut source = blank(60, 40, 0).unwrap();
        assert!(apply(&source, &even()).is_none());
        source.pixels[20 * 60] = 0xFFFF_0000;
        assert!(apply(&source, &even()).is_none());
    }
}
