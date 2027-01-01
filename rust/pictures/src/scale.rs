//! Makes pictures larger and smaller, smoothly.

use crate::paint::Area;
use oddsnap_core::at_once::{rows, threads_for};
use oddsnap_core::image::Image;
use std::collections::VecDeque;

/// Which pixels one new pixel is made of, and how much of each.
type Parts = Vec<(usize, f32)>;

/// Blue, green, red and alpha. Colors are multiplied by the alpha, so hidden ones never show at an edge.
type Sum = [f32; 4];

/// How much of a cubic curve lies left of `x`. The curve and its strength are those of GDI+ at its best quality.
fn left_of(x: f32) -> f32 {
    let far = x.abs().min(2.0);
    let half = if far < 1.0 {
        ((far / 4.0 - 2.0 / 3.0) * far * far + 1.0) * far
    } else {
        (((-far / 4.0 + 5.0 / 3.0) * far - 4.0) * far + 4.0) * far - 5.0 / 6.0
    };
    0.5 + half.copysign(x)
}

/// `size` pixels are shown from `start` on, `length` long. At the edges the picture goes on mirrored.
fn parts(size: i32, start: f32, length: f32, count: i32) -> Vec<Parts> {
    let step = size as f32 / length;
    let wide = step.max(1.0);
    (0..count)
        .map(|i| {
            let middle = (i as f32 + 0.5 - start) * step - 0.5;
            let reach = wide * 2.0 + 0.5;
            let (from, to) = ((middle - reach).ceil() as i32, (middle + reach).floor() as i32);
            let mut parts: Parts = Vec::with_capacity((to - from + 1).max(0) as usize);
            for x in from..=to {
                let off = x as f32 - middle;
                let share = left_of((off + 0.5) / wide) - left_of((off - 0.5) / wide);
                let inside = x.rem_euclid(size * 2);
                let inside = inside.min(size * 2 - 1 - inside) as usize;
                match parts.iter_mut().find(|part| part.0 == inside && (x < 0 || x >= size)) {
                    Some(part) => part.1 += share,
                    None => parts.push((inside, share)),
                }
            }
            let all: f32 = parts.iter().map(|part| part.1).sum();
            parts.iter_mut().for_each(|part| part.1 /= all);
            parts
        })
        .collect()
}

/// A picture as large as asked that shows the whole of `image`.
pub fn resized(image: &Image, width: i32, height: i32) -> Image {
    if (width, height) == (image.width, image.height) {
        return image.clone();
    }
    stretched(image, (0.0, 0.0, width as f32, height as f32), width, height)
}

/// A picture as large as asked with `image` in an area of it, which can be larger.
pub fn stretched(image: &Image, area: Area, width: i32, height: i32) -> Image {
    let across = parts(image.width, area.0, area.2, width);
    let down = parts(image.height, area.1, area.3, height);
    let mut result = Image { pixels: vec![0; width as usize * height as usize], width, height };
    // Most of the work can be with what is read, or with what is made.
    let threads = threads_for(result.pixels.len().max(image.pixels.len()));
    rows(&mut result.pixels, width as usize, threads, |first, pixels| {
        // The rows that are needed again for the next one, already as wide as asked.
        let mut rows: VecDeque<(usize, Vec<Sum>)> = VecDeque::new();
        let mut split = Vec::new();
        let mut sums = vec![[0f32; 4]; width as usize];
        for (parts, pixels) in down[first..].iter().zip(pixels.chunks_exact_mut(width as usize)) {
            let mut free = Vec::new();
            rows.retain_mut(|(y, row)| {
                let is_needed = parts.iter().any(|part| part.0 == *y);
                if !is_needed {
                    free.push(std::mem::take(row));
                }
                is_needed
            });
            sums.fill([0.0; 4]);
            for (y, share) in parts {
                if !rows.iter().any(|row| row.0 == *y) {
                    let from = &image.pixels[y * image.width as usize..][..image.width as usize];
                    split.clear();
                    split.extend(from.iter().map(|pixel| split_up(*pixel)));
                    let mut row = free.pop().unwrap_or_default();
                    row.clear();
                    row.extend(across.iter().map(|parts| add_up(&split, parts)));
                    rows.push_back((*y, row));
                }
                let row = rows.iter().find(|row| row.0 == *y).map_or(&[][..], |row| &row.1);
                for (sum, value) in sums.iter_mut().zip(row) {
                    for i in 0..4 {
                        sum[i] += value[i] * share;
                    }
                }
            }
            for (pixel, sum) in pixels.iter_mut().zip(&sums) {
                *pixel = to_pixel(sum);
            }
        }
    });
    result
}

/// The three colors and a one, and how solid it is. So the processor does all four at once.
fn split_up(pixel: u32) -> (Sum, f32) {
    let [blue, green, red, alpha] = pixel.to_le_bytes().map(f32::from);
    ([blue, green, red, 1.0], alpha)
}

fn add_up(row: &[(Sum, f32)], parts: &Parts) -> Sum {
    let mut sum = [0f32; 4];
    for (x, share) in parts {
        let (value, alpha) = &row[*x];
        let alpha = alpha * share;
        for i in 0..4 {
            sum[i] += value[i] * alpha;
        }
    }
    sum
}

fn to_pixel(sum: &Sum) -> u32 {
    // All four at once, which is why a color is also divided when nothing of it is seen.
    let by = [sum[3], sum[3], sum[3], 1.0];
    let mut parts = [0i32; 4];
    for i in 0..4 {
        // Also 0 / 0 becomes a number here, which `clamp` would leave as it is.
        #[allow(clippy::manual_clamp)]
        let part = (sum[i] / by[i] + 0.5).max(0.0).min(255.0);
        // SAFETY: it is from 0 to 255.
        parts[i] = unsafe { part.to_int_unchecked() };
    }
    let pixel = u32::from_le_bytes(parts.map(|part| part as u8));
    if parts[3] == 0 { 0 } else { pixel }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_color_stays_that_color() {
        let plain = Image { pixels: vec![0x80AA_5511; 70 * 30], width: 70, height: 30 };
        for (w, h) in [(7, 3), (69, 30), (300, 11), (1, 1)] {
            assert!(resized(&plain, w, h).pixels.iter().all(|p| *p == 0x80AA_5511), "{w} {h}");
        }
    }

    #[test]
    fn hidden_colors_do_not_show() {
        // White that cannot be seen, beside black.
        let pixels = (0..64).map(|i| if i % 8 < 4 { 0x00FF_FFFF } else { 0xFF00_0000 }).collect();
        let small = resized(&Image { pixels, width: 8, height: 8 }, 3, 3);
        assert!(small.pixels.iter().all(|p| p & 0xFF_FFFF == 0), "{:x?}", small.pixels);
    }

    #[test]
    fn an_edge_stays_where_it_is() {
        let pixels = (0..100).map(|i| if i % 10 < 5 { 0xFF00_0000 } else { 0xFFFF_FFFF }).collect();
        let large = resized(&Image { pixels, width: 10, height: 10 }, 40, 40);
        assert_eq!((large.pixels[0], large.pixels[39]), (0xFF00_0000, 0xFFFF_FFFF));
        assert!(large.pixels[18] & 255 < 128 && large.pixels[21] & 255 > 128);
    }
}
