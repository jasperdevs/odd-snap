//! Makes pictures larger and smaller, smoothly.

use crate::paint::{in_parts, Area};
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
    in_parts(&mut result, |first, pixels| {
        // The rows that are needed again for the next one, already as wide as asked.
        let mut rows: VecDeque<(usize, Vec<Sum>)> = VecDeque::new();
        let mut sums = vec![[0f32; 4]; width as usize];
        for (parts, pixels) in down[first..].iter().zip(pixels.chunks_exact_mut(width as usize)) {
            rows.retain(|(y, _)| parts.iter().any(|part| part.0 == *y));
            sums.fill([0.0; 4]);
            for (y, share) in parts {
                if !rows.iter().any(|row| row.0 == *y) {
                    let from = &image.pixels[y * image.width as usize..][..image.width as usize];
                    rows.push_back((*y, across.iter().map(|parts| add_up(from, parts)).collect()));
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

fn add_up(row: &[u32], parts: &Parts) -> Sum {
    let mut sum = [0f32; 4];
    for (x, share) in parts {
        let pixel = row[*x];
        let alpha = (pixel >> 24) as f32 * share;
        for (i, sum) in sum[..3].iter_mut().enumerate() {
            *sum += (pixel >> (i * 8) & 255) as f32 * alpha;
        }
        sum[3] += alpha;
    }
    sum
}

fn to_pixel(sum: &Sum) -> u32 {
    let alpha = (sum[3] + 0.5).clamp(0.0, 255.0) as u32;
    if alpha == 0 {
        return 0;
    }
    let channel = |i: usize| ((sum[i] / sum[3] + 0.5).clamp(0.0, 255.0) as u32) << (i * 8);
    alpha << 24 | channel(2) | channel(1) | channel(0)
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
