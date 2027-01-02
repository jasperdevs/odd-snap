//! Shapes with smooth edges on a picture, as GDI+ draws them.

use oddsnap_core::at_once::{rows, threads_for};
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;
pub use oddsnap_core::shape::P;
use oddsnap_core::shape::spans;
use std::f32::consts::PI;

/// Left, top, width and height.
pub type Area = (f32, f32, f32, f32);
pub type Figure = Vec<P>;

/// A pixel is as covered as many of this many points in it are. The first is its top left corner, as in GDI+.
const ACROSS: usize = 8;
const DOWN: usize = 4;

/// None when there is not enough memory for it.
pub fn blank(width: i32, height: i32, color: u32) -> Option<Image> {
    let size = usize::try_from(width).ok()?.checked_mul(usize::try_from(height).ok()?)?;
    let mut pixels = Vec::new();
    pixels.try_reserve_exact(size).ok()?;
    pixels.resize(size, color);
    Some(Image { pixels, width, height })
}

/// Calls for a few rows at a time, on several threads: with the number of the first row, and the pixels.
pub fn in_parts(image: &mut Image, paint: impl Fn(usize, &mut [u32]) + Sync) {
    let threads = threads_for(image.pixels.len());
    rows(&mut image.pixels, image.width as usize, threads, paint);
}

pub fn channel(pixel: u32, shift: u32) -> u32 {
    pixel >> shift & 255
}

pub fn with_alpha(alpha: u32, color: u32) -> u32 {
    alpha << 24 | color & 0xFF_FFFF
}

/// One color over another. Both can be see-through. `cover` is out of 255.
pub fn over(under: u32, color: u32, cover: u32) -> u32 {
    let alpha = ((color >> 24) * cover + 127) / 255;
    if alpha == 0 {
        return under;
    }
    if alpha == 255 {
        return 0xFF00_0000 | color;
    }
    // In parts of 255 * 255.
    let (top, rest) = (alpha * 255, (under >> 24) * (255 - alpha));
    let all = top + rest;
    let part = |shift| ((channel(under, shift) * rest + channel(color, shift) * top + all / 2) / all) << shift;
    ((all + 127) / 255) << 24 | part(16) | part(8) | part(0)
}

/// `to` gets what `from` shows, both of one size.
pub fn put_over(to: &mut Image, from: &Image) {
    let width = from.width as usize;
    in_parts(to, |first, pixels| {
        for (to, from) in pixels.iter_mut().zip(&from.pixels[first * width..]) {
            *to = over(*to, *from, 255);
        }
    });
}

/// Every pixel as it is, also what is see-through.
pub fn copy(from: &Image, area: Rect, to: &mut Image, x: i32, y: i32) {
    for row in 0..area.h {
        let start = ((area.y + row) * from.width + area.x) as usize;
        let at = ((y + row) * to.width + x) as usize;
        to.pixels[at..at + area.w as usize].copy_from_slice(&from.pixels[start..start + area.w as usize]);
    }
}

pub fn cut(from: &Image, area: Rect) -> Image {
    let mut part = Image { pixels: vec![0; area.w as usize * area.h as usize], width: area.w, height: area.h };
    copy(from, area, &mut part, 0, 0);
    part
}

pub enum Inside {
    /// Where figures lie on each other is outside again.
    Odd,
    /// Inside of any of them.
    Any,
}

pub fn fill(to: &mut Image, figures: &[Figure], inside: Inside, color: u32) {
    fill_with(to, figures, inside, Rect::new(0, 0, to.width, to.height), |_, _| color);
}

pub fn fill_with(to: &mut Image, figures: &[Figure], inside: Inside, clip: Rect, color: impl Fn(i32, i32) -> u32 + Sync) {
    let clip = clip.intersect(Rect::new(0, 0, to.width, to.height));
    let points = || figures.iter().flatten();
    let top = points().map(|p| p.1).fold(f32::MAX, f32::min).floor().max(clip.y as f32) as i32;
    let bottom = points().map(|p| p.1).fold(f32::MIN, f32::max).ceil().min(clip.bottom() as f32) as i32;
    // `spans` looks at the middle of what it takes for pixels, so half of one is added.
    let fine = |p: &P| (p.0 * ACROSS as f32 + 0.5, p.1 * DOWN as f32);
    let fine: Vec<Figure> = figures.iter().map(|figure| figure.iter().map(fine).collect()).collect();
    let even_odd = matches!(inside, Inside::Odd);
    if top >= bottom || clip.is_empty() {
        return;
    }
    let width = to.width as usize;
    let here = &mut to.pixels[top as usize * width..bottom as usize * width];
    let threads = threads_for((bottom - top) as usize * clip.w as usize);
    rows(here, width, threads, |first, pixels| {
        // How much more is covered in each pixel than in the one before it. This way long runs cost nothing.
        let mut change = vec![0i32; clip.w as usize + 2];
        let mut runs = Vec::new();
        for (y, line) in (top + first as i32..).zip(pixels.chunks_exact_mut(width)) {
            change.fill(0);
            for i in 0..DOWN {
                spans(&fine, (y as usize * DOWN + i) as f32, even_odd, &mut runs);
                for (from, to) in &runs {
                    for (at, sign) in [(*from, 1), (*to, -1)] {
                        let at = (at - clip.x * ACROSS as i32).clamp(0, clip.w * ACROSS as i32) as usize;
                        let (pixel, part) = (at / ACROSS, (at % ACROSS) as i32);
                        change[pixel] += sign * (ACROSS as i32 - part);
                        change[pixel + 1] += sign * part;
                    }
                }
            }
            let mut covered = 0;
            for (x, pixel) in (clip.x..).zip(&mut line[clip.x as usize..clip.right() as usize]) {
                covered += change[(x - clip.x) as usize];
                if covered > 0 {
                    let all = (ACROSS * DOWN) as u32;
                    *pixel = over(*pixel, color(x, y), (covered as u32 * 255 + all / 2) / all);
                }
            }
        }
    });
}

pub fn area(rect: Rect) -> Area {
    (rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32)
}

pub fn grow(area: Area, by: f32) -> Area {
    (area.0 - by, area.1 - by, area.2 + by * 2.0, area.3 + by * 2.0)
}

pub fn rectangle(area: Area) -> Figure {
    let (x, y, w, h) = area;
    vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
}

pub fn rounded(area: Area, radius: f32) -> Figure {
    let (x, y, w, h) = area;
    let r = radius.max(0.1);
    let mut points = arc((x + r, y + r), (r, r), 180.0, 90.0);
    points.extend(arc((x + w - r, y + r), (r, r), 270.0, 90.0));
    points.extend(arc((x + w - r, y + h - r), (r, r), 0.0, 90.0));
    points.extend(arc((x + r, y + h - r), (r, r), 90.0, 90.0));
    points
}

pub fn circle(middle: P, radius: f32) -> Figure {
    arc(middle, (radius, radius), 0.0, 360.0)
}

/// From a direction, in degrees, clockwise when `turn` is above zero.
pub fn arc(middle: P, radius: P, from: f32, turn: f32) -> Figure {
    let steps = (radius.0.max(radius.1).sqrt() * 6.0 * turn.abs() / 360.0).ceil().max(4.0) as usize * 2;
    (0..=steps)
        .map(|i| {
            let (sin, cos) = ((from + turn * i as f32 / steps as f32) * PI / 180.0).sin_cos();
            (middle.0 + radius.0 * cos, middle.1 + radius.1 * sin)
        })
        .collect()
}

/// A line of some width through all points. Fill it with [`Inside::Any`].
pub fn line(points: &[P], width: f32, round_ends: bool) -> Vec<Figure> {
    let mut figures: Vec<Figure> = points
        .windows(2)
        .map(|pair| {
            let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
            let length = (bx - ax).hypot(by - ay).max(1e-6);
            let (x, y) = ((by - ay) / length * width / 2.0, (ax - bx) / length * width / 2.0);
            vec![(ax + x, ay + y), (bx + x, by + y), (bx - x, by - y), (ax - x, ay - y)]
        })
        .collect();
    let dots = if round_ends { points } else { points.get(1..points.len() - 1).unwrap_or(&[]) };
    figures.extend(dots.iter().map(|p| circle(*p, width / 2.0)));
    figures
}

/// GDI+ draws a line that is hardly wider than a pixel as wide as one, which keeps it sharp.
pub fn line_width(width: f32) -> f32 {
    if width < 1.5 {
        1.0
    } else {
        width
    }
}

/// A line around an area with round corners. Fill it with [`Inside::Odd`].
pub fn rounded_line(area: Area, radius: f32, width: f32) -> Vec<Figure> {
    let half = line_width(width) / 2.0;
    vec![rounded(grow(area, half), radius + half), rounded(grow(area, -half), radius - half)]
}

pub fn moved(figure: &[P], scale: f32, x: f32, y: f32) -> Figure {
    figure.iter().map(|p| (p.0 * scale + x, p.1 * scale + y)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_covers_as_much_as_it_is_large() {
        let covered = |figures: &[Figure], inside: Inside| {
            let mut to = blank(60, 60, 0).unwrap();
            fill(&mut to, figures, inside, 0xFF00_0000);
            to.pixels.iter().map(|p| (p >> 24) as f32 / 255.0).sum::<f32>()
        };
        let near = |a: f32, b: f32| assert!((a - b).abs() < b * 0.02 + 0.3, "{a} {b}");
        near(covered(&[rectangle((3.25, 4.5, 20.5, 10.25))], Inside::Odd), 20.5 * 10.25);
        near(covered(&[circle((30.0, 30.0), 20.0)], Inside::Odd), PI * 400.0);
        near(covered(&rounded_line((10.0, 10.0, 40.0, 30.0), 8.0, 2.0), Inside::Odd), 2.0 * (24.0 + 14.0) * 2.0 + PI * 32.0);
        near(covered(&line(&[(10.0, 10.0), (40.0, 10.0), (40.0, 50.0)], 4.0, true), Inside::Any), 70.0 * 4.0 + PI * 3.0 - 1.0);
        // Beyond the edges is nothing.
        near(covered(&[rectangle((-10.0, -10.0, 100.0, 100.0))], Inside::Odd), 3600.0);
    }

    #[test]
    fn over_nothing_a_color_stays_as_it_is() {
        assert_eq!(over(0, 0x8012_3456, 255), 0x8012_3456);
        assert_eq!(over(0xFFFF_FFFF, 0xFF00_0000, 128), 0xFF7F_7F7F);
        assert_eq!(over(0x1234_5678, 0x00FF_FFFF, 255), 0x1234_5678);
    }
}
