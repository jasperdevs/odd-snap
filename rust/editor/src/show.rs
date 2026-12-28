//! The picture in the window of the editor, larger or smaller than it is, with squares around it.

use oddsnap_core::canvas::Canvas;
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, Look};
use std::collections::VecDeque;

/// From here on the pixels themselves are shown.
const SHARP_FROM: f32 = 2.0;

pub struct Colors {
    /// Behind what is see-through.
    behind: [f32; 3],
    squares: [u32; 2],
    /// Around the picture when the system has high contrast.
    pub edge: Option<u32>,
}

impl Colors {
    pub fn new(look: &Look, has_contrast: bool) -> Self {
        let (squares, edge) = match crate::ink::is_dark(look) {
            true => ([0xFF26_2626, 0xFF18_1818], 0xFFFF_FFFF),
            false => ([0xFFDE_DEDE, 0xFFF0_F0F0], 0xFF00_0000),
        };
        Self { behind: [f32::from(crate::ink::canvas_back(look)); 3], squares, edge: has_contrast.then_some(edge) }
    }
}

/// Renews a part of the window. `place` is where all of the picture is. Every pixel looks the same whatever part it is
/// renewed with.
pub fn renew(window: &mut Image, area: Rect, picture: &Image, place: Rect, look: &Look, colors: &Colors) {
    let area = area.intersect(Rect::new(0, 0, window.width, window.height));
    let square = look.px(8);
    let stride = window.width as usize;
    for part in area.around(place) {
        for y in part.y..part.bottom() {
            let row = &mut window.pixels[y as usize * stride + part.x as usize..][..part.w as usize];
            for (pixel, x) in row.iter_mut().zip(part.x..) {
                *pixel = colors.squares[((x / square + y / square) % 2) as usize];
            }
        }
    }
    if let Some(edge) = colors.edge {
        let frame = place.grow(1);
        for part in frame.around(place) {
            let part = part.intersect(area);
            for y in part.y..part.bottom() {
                window.pixels[y as usize * stride + part.x as usize..][..part.w as usize].fill(edge);
            }
        }
    }

    let area = area.intersect(place);
    if area.is_empty() || picture.width < 1 || picture.height < 1 {
        return;
    }
    let over = |pixel: u32| {
        let part = |shift: u32| (pixel >> shift & 255) as f32;
        match pixel >> 24 {
            255 => [part(0), part(8), part(16)],
            alpha => {
                let alpha = alpha as f32 / 255.0;
                let mix = |i: usize, shift| part(shift) * alpha + colors.behind[i] * (1.0 - alpha);
                [mix(0, 0), mix(1, 8), mix(2, 16)]
            }
        }
    };
    sample(picture, place, area, true, over, |x, y, color| {
        let [b, g, r] = color.map(|v| v.round().clamp(0.0, 255.0) as u32);
        window.pixels[y as usize * stride + x as usize] = 0xFF00_0000 | r << 16 | g << 8 | b;
    });
}

/// Gives the pixels of an area where a picture is shown at `place`. `read` takes one of the picture apart, and `put`
/// gets what they are together. `sharp` shows the pixels themselves when it is much larger.
pub fn sample<const N: usize>(picture: &Image, place: Rect, area: Rect, sharp: bool, read: impl Fn(u32) -> [f32; N], mut put: impl FnMut(i32, i32, [f32; N])) {
    let area = area.intersect(place);
    if area.is_empty() || picture.width < 1 || picture.height < 1 {
        return;
    }
    let across = shares(picture.width, place.x, place.w, area.x..area.right(), sharp);
    let down = shares(picture.height, place.y, place.h, area.y..area.bottom(), sharp);
    // Rows that are already as wide as they are shown. The next row needs most of them again.
    let mut rows: VecDeque<Vec<[f32; N]>> = VecDeque::new();
    let mut first = 0;
    for ((from, parts), y) in down.iter().zip(area.y..) {
        while first < *from && !rows.is_empty() {
            rows.pop_front();
            first += 1;
        }
        if rows.is_empty() {
            first = *from;
        }
        while first + rows.len() < from + parts.len() {
            let start = (first + rows.len()) * picture.width as usize;
            let row = &picture.pixels[start..start + picture.width as usize];
            rows.push_back(across.iter().map(|(from, parts)| sum(row[*from..].iter().zip(parts).map(|(pixel, part)| (read(*pixel), *part)))).collect());
        }
        for (i, x) in (area.x..area.right()).enumerate() {
            put(x, y, sum(rows.iter().zip(parts).map(|(row, part)| (row[i], *part))));
        }
    }
}

/// A picture that can be see-through over what is there already. `is_multiplied` when its colors are multiplied by its
/// alpha, and `opacity` goes to 1.
pub fn put(to: &mut Canvas, picture: &Image, is_multiplied: bool, place: Rect, clip: Rect, opacity: f32) {
    let area = clip.intersect(place);
    if area.is_empty() {
        return;
    }
    let mut colors = Vec::with_capacity(area.w as usize * area.h as usize);
    let read = |pixel: u32| {
        let alpha = (pixel >> 24) as f32;
        let part = |shift: u32| (pixel >> shift & 255) as f32 * if is_multiplied { 1.0 } else { alpha / 255.0 };
        [part(0), part(8), part(16), alpha]
    };
    sample(picture, place, area, false, read, |_, _, [b, g, r, a]| {
        let part = |v: f32| if a > 0.0 { (v * 255.0 / a).round().clamp(0.0, 255.0) as u8 } else { 0 };
        colors.push(Color::argb((a * opacity).round().clamp(0.0, 255.0) as u8, part(r), part(g), part(b)));
    });
    to.fill_round_with(area, 0.0, |x, y| colors[((y - area.y) * area.w + x - area.x) as usize]);
}

/// Squares behind what is see-through.
pub fn checkerboard(to: &mut Canvas, area: Rect, square: i32, squares: [Color; 2]) {
    to.fill_round_with(area, 0.0, |x, y| squares[((x / square + y / square) % 2) as usize]);
}

fn sum<const N: usize>(parts: impl Iterator<Item = ([f32; N], f32)>) -> [f32; N] {
    parts.fold([0.0; N], |mut all, (color, part)| {
        all.iter_mut().zip(color).for_each(|(all, color)| *all += color * part);
        all
    })
}

/// For each pixel of the window the first one of the picture it shows, and how much of each from there on.
fn shares(size: i32, start: i32, shown: i32, pixels: std::ops::Range<i32>, sharp: bool) -> Vec<(usize, Vec<f32>)> {
    let step = size as f32 / shown.max(1) as f32;
    let share = |x: i32| {
        let middle = (x - start) as f32 * step + step / 2.0;
        if step == 1.0 || sharp && step <= 1.0 / SHARP_FROM {
            return ((middle as i32).clamp(0, size - 1) as usize, vec![1.0]);
        }
        let (reach, wide) = if step > 1.0 { (2.0 * step, step) } else { (1.0, 1.0) };
        let weight = |distance: f32| if step > 1.0 { cubic(distance) } else { (1.0 - distance.abs()).max(0.0) };
        let (low, high) = ((middle - reach - 0.5).ceil() as i32, (middle + reach - 0.5).floor() as i32);
        let first = low.clamp(0, size - 1);
        let mut parts = vec![0.0; (high.clamp(0, size - 1) - first + 1) as usize];
        // What reaches beyond the edge counts for the last pixel.
        for i in low..=high {
            parts[(i.clamp(0, size - 1) - first) as usize] += weight((i as f32 + 0.5 - middle) / wide);
        }
        let all: f32 = parts.iter().sum();
        parts.iter_mut().for_each(|part| *part /= all);
        (first as usize, parts)
    };
    pixels.map(share).collect()
}

fn cubic(x: f32) -> f32 {
    match x.abs() {
        x if x < 1.0 => (1.5 * x - 2.5) * x * x + 1.0,
        x if x < 2.0 => ((-0.5 * x + 2.5) * x - 4.0) * x + 2.0,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::look::Color;

    fn noise(width: i32, height: i32) -> Image {
        let mut number = 7u32;
        let mut next = || {
            number = number.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            number
        };
        Image { pixels: (0..width * height).map(|_| next()).collect(), width, height }
    }

    #[test]
    fn a_part_is_the_same_as_everything() {
        let (picture, look) = (noise(60, 40), Look::new(true, Color::rgb(0, 0, 0), 1.0));
        let colors = Colors::new(&look, true);
        for place in [Rect::new(20, 10, 60, 40), Rect::new(-15, 5, 200, 133), Rect::new(9, 9, 23, 15), Rect::new(-40, -3, 77, 51)] {
            let empty = Image { pixels: vec![0; 100 * 80], width: 100, height: 80 };
            let mut all = empty.clone();
            renew(&mut all, Rect::new(0, 0, 100, 80), &picture, place, &look, &colors);
            let mut parts = empty;
            for y in (0..80).step_by(11) {
                for x in (0..100).step_by(17) {
                    renew(&mut parts, Rect::new(x, y, 17, 11), &picture, place, &look, &colors);
                }
            }
            assert!(all == parts, "{place:?}");
        }
    }

    #[test]
    fn at_its_real_size_nothing_changes() {
        let mut picture = noise(30, 20);
        picture.pixels.iter_mut().for_each(|pixel| *pixel |= 0xFF00_0000);
        let look = Look::new(false, Color::rgb(0, 0, 0), 1.0);
        let mut window = Image { pixels: vec![0; 50 * 40], width: 50, height: 40 };
        renew(&mut window, Rect::new(0, 0, 50, 40), &picture, Rect::new(10, 10, 30, 20), &look, &Colors::new(&look, false));
        assert_eq!(crate::pictures::part(&window, Rect::new(10, 10, 30, 20)), picture);
        assert_eq!((window.pixels[0], window.pixels[8]), (0xFFDE_DEDE, 0xFFF0_F0F0));
    }
}
