//! The picture in the window of the editor, larger or smaller than it is, with squares around it.

use oddsnap_core::at_once;
use oddsnap_core::canvas::Canvas;
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, Look};
use std::collections::VecDeque;
use std::ops::Range;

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
/// renewed with. `known` saves time when the picture stays where it is.
pub fn renew(window: &mut Image, area: Rect, picture: &Image, place: Rect, look: &Look, colors: &Colors, known: &mut Option<Shares>) {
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
            255 => [part(0), part(8), part(16), 255.0],
            alpha => {
                let alpha = alpha as f32 / 255.0;
                let mix = |i: usize, shift| part(shift) * alpha + colors.behind[i] * (1.0 - alpha);
                [mix(0, 0), mix(1, 8), mix(2, 16), 255.0]
            }
        }
    };
    let all = Rect::new(0, 0, window.width, window.height);
    let shares = Shares::known(known, picture, place, all, true);
    let threads = at_once::threads_for(area.w as usize * area.h as usize);
    let rows = &mut window.pixels[area.y as usize * stride..area.bottom() as usize * stride];
    at_once::rows(rows, stride, threads, |first, rows| {
        let part = Rect::new(area.x, area.y + first as i32, area.w, (rows.len() / stride) as i32);
        shares.sample(picture, part, over, |y, colors| {
            let row = &mut rows[(y - part.y) as usize * stride + part.x as usize..][..part.w as usize];
            row.iter_mut().zip(colors).for_each(|(pixel, color)| {
                let [b, g, r, _] = color.map(whole);
                *pixel = 0xFF00_0000 | r << 16 | g << 8 | b;
            });
        });
    });
}

/// Rounded, and not more than a color can be. The same as `round` and `clamp`, which are slow.
fn whole(v: f32) -> u32 {
    let down = v as i32;
    (down + i32::from(v - down as f32 >= 0.5)).clamp(0, 255) as u32
}

/// Gives the pixels of an area where a picture is shown at `place`. `read` takes one of the picture apart, and `put`
/// gets what they are together. `sharp` shows the pixels themselves when it is much larger.
pub fn sample(picture: &Image, place: Rect, area: Rect, sharp: bool, read: impl Fn(u32) -> [f32; 4], mut put: impl FnMut(i32, i32, [f32; 4])) {
    let area = area.intersect(place);
    if area.is_empty() || picture.width < 1 || picture.height < 1 {
        return;
    }
    Shares::new(picture, place, area, sharp).sample(picture, area, read, |y, colors| (area.x..).zip(colors).for_each(|(x, color)| put(x, y, *color)));
}

/// Which pixels of a picture each pixel of a window shows.
pub struct Shares {
    size: (i32, i32),
    place: Rect,
    window: Rect,
    sharp: bool,
    across: Line,
    down: Line,
}

/// The same in one direction.
struct Line {
    start: i32,
    /// For each pixel the first one of the picture, and where its parts are. One more at the end.
    firsts: Vec<(usize, usize)>,
    /// How much of each from there on.
    parts: Vec<f32>,
    /// Each pixel is one of the picture.
    single: bool,
}

impl Line {
    fn new(size: i32, start: i32, shown: i32, pixels: Range<i32>, sharp: bool) -> Self {
        let mut line = Self { start: pixels.start, firsts: Vec::with_capacity(pixels.len() + 1), parts: Vec::new(), single: true };
        for (first, parts) in shares(size, start, shown, pixels, sharp) {
            line.firsts.push((first, line.parts.len()));
            line.single &= parts == [1.0];
            line.parts.extend(parts);
        }
        line.firsts.push((0, line.parts.len()));
        line
    }

    fn at(&self, pixel: i32) -> (usize, &[f32]) {
        let i = (pixel - self.start) as usize;
        let (first, from) = self.firsts[i];
        (first, &self.parts[from..self.firsts[i + 1].1])
    }
}

impl Shares {
    fn new(picture: &Image, place: Rect, window: Rect, sharp: bool) -> Self {
        let seen = window.intersect(place);
        Self {
            size: (picture.width, picture.height),
            place,
            window,
            sharp,
            across: Line::new(picture.width, place.x, place.w, seen.x..seen.right(), sharp),
            down: Line::new(picture.height, place.y, place.h, seen.y..seen.bottom(), sharp),
        }
    }

    /// The same one again when nothing moved.
    fn known<'a>(known: &'a mut Option<Self>, picture: &Image, place: Rect, window: Rect, sharp: bool) -> &'a Self {
        let is_same = |old: &Self| (old.size, old.place, old.window, old.sharp) == ((picture.width, picture.height), place, window, sharp);
        if !known.as_ref().is_some_and(is_same) {
            *known = None;
        }
        known.get_or_insert_with(|| Self::new(picture, place, window, sharp))
    }

    /// `put` gets one row of the area after the other.
    fn sample(&self, picture: &Image, area: Rect, read: impl Fn(u32) -> [f32; 4], mut put: impl FnMut(i32, &[[f32; 4]])) {
        let width = picture.width as usize;
        let columns: Vec<(usize, &[f32])> = (area.x..area.right()).map(|x| self.across.at(x)).collect();
        // The pixels of the picture that are needed of a row.
        let from = columns.iter().map(|(first, _)| *first).min().unwrap_or(0);
        let to = columns.iter().map(|(first, parts)| first + parts.len()).max().unwrap_or(0);
        let mut apart = vec![[0f32; 4]; to - from];
        let mut read_row = |y: usize, into: &mut Vec<[f32; 4]>| {
            let row = &picture.pixels[y * width + from..y * width + to];
            into.clear();
            if self.across.single {
                return into.extend(columns.iter().map(|(first, _)| read(row[first - from])));
            }
            apart.iter_mut().zip(row).for_each(|(to, pixel)| *to = read(*pixel));
            into.extend(columns.iter().map(|(first, parts)| {
                let mut sum = [0f32; 4];
                for (color, part) in apart[first - from..].iter().zip(*parts) {
                    for (sum, color) in sum.iter_mut().zip(color) {
                        *sum += color * part;
                    }
                }
                sum
            }));
        };

        // Rows that are already as wide as they are shown. The next row needs most of them again.
        let mut rows: VecDeque<Vec<[f32; 4]>> = VecDeque::new();
        let mut spare: Vec<Vec<[f32; 4]>> = Vec::new();
        let mut first = 0;
        let mut line = vec![[0f32; 4]; area.w as usize];
        for y in area.y..area.bottom() {
            let (from, parts) = self.down.at(y);
            while first < from && !rows.is_empty() {
                spare.extend(rows.pop_front());
                first += 1;
            }
            if rows.is_empty() {
                first = from;
            }
            while first + rows.len() < from + parts.len() {
                let mut row = spare.pop().unwrap_or_default();
                read_row(first + rows.len(), &mut row);
                rows.push_back(row);
            }
            if self.down.single {
                put(y, &rows[0]);
                continue;
            }
            line.fill([0.0; 4]);
            for (row, part) in rows.iter().zip(parts) {
                for (sum, color) in line.as_flattened_mut().iter_mut().zip(row.as_flattened()) {
                    *sum += color * part;
                }
            }
            put(y, &line);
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

/// For each pixel of the window the first one of the picture it shows, and how much of each from there on.
fn shares(size: i32, start: i32, shown: i32, pixels: Range<i32>, sharp: bool) -> Vec<(usize, Vec<f32>)> {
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
            renew(&mut all, Rect::new(0, 0, 100, 80), &picture, place, &look, &colors, &mut None);
            let (mut known, mut parts) = (None, empty);
            for y in (0..80).step_by(11) {
                for x in (0..100).step_by(17) {
                    renew(&mut parts, Rect::new(x, y, 17, 11), &picture, place, &look, &colors, &mut known);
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
        renew(&mut window, Rect::new(0, 0, 50, 40), &picture, Rect::new(10, 10, 30, 20), &look, &Colors::new(&look, false), &mut None);
        assert_eq!(crate::pictures::part(&window, Rect::new(10, 10, 30, 20)), picture);
        assert_eq!((window.pixels[0], window.pixels[8]), (0xFFDE_DEDE, 0xFFF0_F0F0));
    }

    /// Pixel by pixel, as it is written down.
    #[test]
    fn fast_is_the_same_as_simple() {
        let (mut picture, look) = (noise(90, 70), Look::new(true, Color::rgb(0, 0, 0), 1.0));
        picture.pixels[..3000].iter_mut().for_each(|pixel| *pixel |= 0xFF00_0000);
        let colors = Colors::new(&look, false);
        for place in [Rect::new(5, 5, 90, 70), Rect::new(3, -20, 61, 47), Rect::new(-30, 2, 131, 102), Rect::new(-9, -9, 270, 210), Rect::new(8, 1, 9, 7)] {
            let all = Rect::new(0, 0, 100, 80);
            let mut window = Image { pixels: vec![0; 100 * 80], width: 100, height: 80 };
            renew(&mut window, all, &picture, place, &look, &colors, &mut None);
            let seen = place.intersect(all);
            let across = shares(90, place.x, place.w, seen.x..seen.right(), true);
            let down = shares(70, place.y, place.h, seen.y..seen.bottom(), true);
            let over = |pixel: u32| {
                let alpha = (pixel >> 24) as f32 / 255.0;
                [0, 8, 16].map(|shift| (pixel >> shift & 255) as f32).map(|v| if alpha == 1.0 { v } else { v * alpha + colors.behind[0] * (1.0 - alpha) })
            };
            for ((top, rows), y) in down.iter().zip(seen.y..) {
                for ((left, columns), x) in across.iter().zip(seen.x..) {
                    let mut sum = [0f32; 3];
                    for (i, row) in rows.iter().enumerate() {
                        let mut line = [0f32; 3];
                        for (j, column) in columns.iter().enumerate() {
                            let color = over(picture.pixels[(top + i) * 90 + left + j]);
                            (0..3).for_each(|c| line[c] += color[c] * column);
                        }
                        (0..3).for_each(|c| sum[c] += line[c] * row);
                    }
                    let [b, g, r] = sum.map(|v| v.round().clamp(0.0, 255.0) as u32);
                    assert_eq!(window.pixels[(y * 100 + x) as usize], 0xFF00_0000 | r << 16 | g << 8 | b, "{x} {y} {place:?}");
                }
            }
        }
    }
}
