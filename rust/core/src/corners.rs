//! The round corners of a window. The screen shows what is behind them, so they become see-through in a picture of it.

use crate::geometry::Rect;
use crate::image::Image;

/// Larger than any system draws them.
const LARGEST: i32 = 28;

/// `alone` is the window without the rest of the screen, with colors that are multiplied by how solid they are.
/// Nothing happens and false comes back when it does not fit, or the corners are not round.
pub fn round(picture: &mut Image, alone: &Image) -> bool {
    let shape = solid_part(alone);
    let (w, h) = (picture.width, picture.height);
    if (shape.w, shape.h) != (w, h) || w < LARGEST * 2 || h < LARGEST * 2 {
        return false;
    }
    let from = |x: i32, y: i32| alone.pixels[((shape.y + y) * alone.width + shape.x + x) as usize].to_le_bytes().map(i32::from);
    let mut changed = false;
    for (left, top) in [(true, true), (false, true), (true, false), (false, false)] {
        let (xs, ys) = (if left { 0..LARGEST } else { w - LARGEST..w }, if top { 0..LARGEST } else { h - LARGEST..h });
        let ends = |range: &std::ops::Range<i32>, first: bool| if first { (range.start, range.end - 1) } else { (range.end - 1, range.start) };
        let ((outer_x, inner_x), (outer_y, inner_y)) = (ends(&xs, left), ends(&ys, top));
        // In the very corner there is only a trace of the shadow of the window, which is everywhere below it too. The
        // line around a window is half see-through along the straight edges as well, where it has to stay.
        let (shadow, along_row, along_column) = (from(outer_x, outer_y)[3], from(inner_x, outer_y)[3], from(outer_x, inner_y)[3]);
        for y in ys {
            for x in xs.clone() {
                let [b, g, r, a] = from(x, y);
                let full = if y == outer_y { along_row } else if x == outer_x { along_column } else { 255 };
                if full <= shadow {
                    continue; // not round here, as on a maximized window
                }
                let solid = ((a - shadow) * 255 / (full - shadow)).clamp(0, 255);
                if solid == 255 {
                    continue;
                }
                changed = true;
                // Less than this is an uneven shadow.
                picture.pixels[(y * w + x) as usize] = if solid < 12 || a == 0 {
                    0
                } else {
                    // On the edge the screen shows it mixed with what was behind it. Its own color is known.
                    u32::from_le_bytes([b * 255 / a, g * 255 / a, r * 255 / a, solid].map(|n| n.min(255) as u8))
                };
            }
        }
    }
    changed
}

/// Some windows come with an empty edge around them.
fn solid_part(picture: &Image) -> Rect {
    let (w, h) = (picture.width, picture.height);
    let is_solid = |x: i32, y: i32| picture.pixels[(y * w + x) as usize] >> 24 != 0;
    let row = |y: &i32| (0..w).any(|x| is_solid(x, *y));
    let column = |x: &i32| (0..h).any(|y| is_solid(*x, y));
    let (Some(top), Some(bottom), Some(left), Some(right)) = ((0..h).find(row), (0..h).rfind(row), (0..w).find(column), (0..w).rfind(column)) else {
        return Rect::EMPTY;
    };
    Rect::edges(left, top, right + 1, bottom + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A blue window with round corners, a little shadow in them, and an empty edge around it.
    fn alone(size: i32, edge: i32, radius: f32) -> Image {
        let whole = size + edge * 2;
        let mut window = vec![0xFFC8_6432u32; (size * size) as usize];
        crate::canvas::round_corners(&mut window, size, radius);
        let mut pixels = vec![0; (whole * whole) as usize];
        for y in 0..size {
            for x in 0..size {
                let pixel = window[(y * size + x) as usize];
                pixels[((y + edge) * whole + x + edge) as usize] = if pixel == 0 { 0x0800_0000 } else { pixel };
            }
        }
        Image { pixels, width: whole, height: whole }
    }

    #[test]
    fn only_the_corners_become_see_through() {
        let mut picture = Image { pixels: vec![0xFF11_2233; 100 * 100], width: 100, height: 100 };
        assert!(round(&mut picture, &alone(100, 3, 8.0)));
        let at = |x: i32, y: i32| picture.pixels[(y * 100 + x) as usize];
        assert_eq!([at(0, 0), at(99, 0), at(0, 99), at(99, 99)], [0; 4]);
        assert_eq!([at(50, 0), at(0, 50), at(30, 30), at(8, 8)], [0xFF11_2233; 4]);
        let edge = (0..100).map(|x| at(x, 1)).find(|p| (40..220).contains(&(p >> 24))).expect("a soft edge");
        let [b, g, r, _] = edge.to_le_bytes();
        assert!(b.abs_diff(0x32) < 6 && g.abs_diff(0x64) < 6 && r.abs_diff(0xC8) < 6, "{edge:x}");
    }

    #[test]
    fn nothing_happens_without_round_corners_or_with_another_size() {
        let plain = Image { pixels: vec![0xFF11_2233; 100 * 100], width: 100, height: 100 };
        for alone in [alone(100, 0, 0.0), alone(99, 0, 8.0), Image { pixels: vec![0; 100], width: 10, height: 10 }] {
            let mut picture = plain.clone();
            assert!(!round(&mut picture, &alone));
            assert!(picture.pixels == plain.pixels);
        }
    }
}
