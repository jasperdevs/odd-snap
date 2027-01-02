//! Pictures as encoders work with them: first how bright each pixel is, then the colors at half the size. The graphics
//! card makes them where it can. This is for the few pixels under the pointer, and for when it cannot.

use crate::Size;
use oddsnap_core::geometry::Rect;

// The sums of the graphics card in whole numbers. Colors are eight pixels added up.
const LIGHT_BITS: u32 = 20;
const COLOR_BITS: u32 = 21;
const RED: f64 = 0.2126;
const GREEN: f64 = 0.7152;
const BLUE: f64 = 0.0722;
const LIGHT: f64 = 219.0 / 255.0 * (1 << LIGHT_BITS) as f64;
const TO_BLUE: f64 = 224.0 / 255.0 / 1.8556 * (1 << (COLOR_BITS - 3)) as f64;
const TO_RED: f64 = 224.0 / 255.0 / 1.5748 * (1 << (COLOR_BITS - 3)) as f64;

const fn whole(n: f64) -> i32 {
    (n + 0.5) as i32
}

const LIGHT_OF: [i32; 3] = [whole(LIGHT * BLUE), whole(LIGHT * GREEN), whole(LIGHT * RED)];
const BLUE_LESS: [i32; 2] = [whole(TO_BLUE * GREEN), whole(TO_BLUE * RED)];
const RED_LESS: [i32; 2] = [whole(TO_RED * BLUE), whole(TO_RED * GREEN)];
const LIGHT_START: i32 = (16 << LIGHT_BITS) + (1 << (LIGHT_BITS - 1));
const COLOR_START: i32 = (128 << COLOR_BITS) + (1 << (COLOR_BITS - 1));

/// How many bytes a picture has.
pub fn length(size: Size) -> usize {
    size.pixels() * 3 / 2
}

pub fn is_even(size: Size) -> bool {
    !size.is_empty() && size.w % 2 == 0 && size.h % 2 == 0
}

/// What to convert again: apart from each other, and with even edges like the colors. `areas` is what was drawn on.
pub fn even_areas(areas: Vec<Rect>, size: Size) -> Vec<Rect> {
    let mut apart: Vec<Rect> = Vec::new();
    for area in areas {
        let mut area = Rect::edges(area.x & !1, area.y & !1, (area.right() + 1) & !1, (area.bottom() + 1) & !1).intersect(Rect::new(0, 0, size.w, size.h));
        if area.is_empty() {
            continue;
        }
        while let Some(i) = apart.iter().position(|other| !with_edge(*other, size).intersect(area).is_empty()) {
            area = area.union(apart.swap_remove(i));
        }
        apart.push(area);
    }
    apart
}

/// With the pixels next to it, which its colors at the edge are mixed with.
pub fn with_edge(area: Rect, size: Size) -> Rect {
    Rect::new(area.x - 2, area.y, area.w + 4, area.h).intersect(Rect::new(0, 0, size.w, size.h))
}

fn parts(pixel: u32) -> [i32; 3] {
    [pixel & 255, pixel >> 8 & 255, pixel >> 16 & 255].map(|part| part as i32)
}

/// Converts a part with even edges. `pixels` and `nv12` are the whole picture. It takes in the pixels right next to
/// the part.
pub fn convert(pixels: &[u32], size: Size, part: Rect, nv12: &mut [u8]) {
    assert!(is_even(size) && (part.x | part.y | part.w | part.h) & 1 == 0 && part == part.intersect(Rect::new(0, 0, size.w, size.h)));
    let (width, w, left) = (size.w as usize, part.w as usize, part.x as usize);
    let (light, colors) = nv12.split_at_mut(size.pixels());
    for y in (part.y as usize..part.bottom() as usize).step_by(2) {
        let rows = [&pixels[y * width..][..width], &pixels[(y + 1) * width..][..width]];
        let (upper, lower) = light[y * width..][..width * 2].split_at_mut(width);
        convert_rows(rows, left, [&mut upper[left..][..w], &mut lower[left..][..w]], &mut colors[y / 2 * width + left..][..w]);
    }
}

/// Converts a whole picture, without the last column and row where its sides are odd. `nv12` has room for just that.
/// Large ones are done on several threads.
pub fn convert_all(pixels: &[u32], size: Size, nv12: &mut [u8]) {
    let (width, even) = (size.w as usize, even(size));
    let (w, h) = (even.w as usize, even.h as usize);
    assert!(is_even(even) && pixels.len() == size.pixels() && nv12.len() == length(even));
    let (light, colors) = nv12.split_at_mut(even.pixels());
    let rows = pixels[..width * h].chunks_exact(width * 2).zip(light.chunks_exact_mut(w * 2)).zip(colors.chunks_exact_mut(w));
    let convert = |((pixels, light), colors): ((&[u32], &mut [u8]), &mut [u8])| {
        let (upper, lower) = light.split_at_mut(w);
        // One more on the right is never looked at.
        convert_rows([&pixels[..w], &pixels[width..][..w]], 0, [upper, lower], colors);
    };
    let threads = (even.pixels() / 1_500_000).clamp(1, 4);
    if threads == 1 {
        return rows.for_each(convert);
    }
    let at_once = (h / 2).div_ceil(threads);
    let rows = pixels[..width * h].chunks(width * 2 * at_once).zip(light.chunks_mut(w * 2 * at_once)).zip(colors.chunks_mut(w * at_once));
    std::thread::scope(|scope| {
        for ((pixels, light), colors) in rows {
            scope.spawn(move || pixels.chunks_exact(width * 2).zip(light.chunks_exact_mut(w * 2)).zip(colors.chunks_exact_mut(w)).for_each(convert));
        }
    });
}

/// Without the last column and row where the sides are odd. Videos can't have those.
pub fn even(size: Size) -> Size {
    Size::new(size.w & !1, size.h & !1)
}

/// Two rows from `left` on, which become two of brightness and one of colors.
fn convert_rows(rows: [&[u32]; 2], left: usize, light: [&mut [u8]; 2], colors: &mut [u8]) {
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") {
        // SAFETY: this processor has what it was compiled for.
        return unsafe { convert_rows_fast(rows, left, light, colors) };
    }
    convert_rows_as_written(rows, left, light, colors);
}

/// The same code, for processors that do eight pixels at once.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn convert_rows_fast(rows: [&[u32]; 2], left: usize, light: [&mut [u8]; 2], colors: &mut [u8]) {
    convert_rows_as_written(rows, left, light, colors);
}

#[inline(always)]
fn convert_rows_as_written(rows: [&[u32]; 2], left: usize, light: [&mut [u8]; 2], colors: &mut [u8]) {
    let w = colors.len();
    for (from, to) in rows.into_iter().zip(light) {
        for (to, pixel) in to.iter_mut().zip(&from[left..][..w]) {
            let [b, g, r] = parts(*pixel);
            *to = ((b * LIGHT_OF[0] + g * LIGHT_OF[1] + r * LIGHT_OF[2] + LIGHT_START) >> LIGHT_BITS) as u8;
        }
    }
    // In pieces, with the sums of both rows first: that is what a compiler makes fast code of.
    const AT_ONCE: usize = 64;
    // Players expect each color to lie on the left pixel of its pair, so both next to that count half.
    let (mut sums, mut start) = ([[0i32; 3]; 2 * AT_ONCE + 1], left);
    for to in colors.chunks_mut(2 * AT_ONCE) {
        let first = start.saturating_sub(1);
        let add = |x: usize| {
            let (upper, lower) = (parts(rows[0][x]), parts(rows[1][x]));
            [upper[0] + lower[0], upper[1] + lower[1], upper[2] + lower[2]]
        };
        sums[0] = add(first);
        for (i, sum) in sums[1..=to.len()].iter_mut().enumerate() {
            *sum = add(start + i);
        }
        for (to, near) in to.chunks_exact_mut(2).zip(sums.windows(3).step_by(2)) {
            let [b, g, r] = [0, 1, 2].map(|c| near[0][c] + 2 * near[1][c] + near[2][c]);
            to[0] = ((b * (BLUE_LESS[0] + BLUE_LESS[1]) - g * BLUE_LESS[0] - r * BLUE_LESS[1] + COLOR_START) >> COLOR_BITS) as u8;
            to[1] = ((r * (RED_LESS[0] + RED_LESS[1]) - b * RED_LESS[0] - g * RED_LESS[1] + COLOR_START) >> COLOR_BITS) as u8;
        }
        start += to.len();
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// By the book, one pixel at a time.
    pub fn exactly(pixels: &[u32], size: Size) -> Vec<u8> {
        let pixel = |x: i32, y: i32| parts(pixels[(y * size.w + x.max(0)) as usize]).map(|part| f64::from(part) / 255.0);
        let light = |[b, g, r]: [f64; 3]| BLUE * b + GREEN * g + RED * r;
        let mut nv12 = Vec::new();
        for y in 0..size.h {
            nv12.extend((0..size.w).map(|x| (16.0 + 219.0 * light(pixel(x, y))).round() as u8));
        }
        for y in (0..size.h).step_by(2) {
            for x in (0..size.w).step_by(2) {
                let mut sum = [0.0; 3];
                for (dx, weight) in [(-1, 1.0), (0, 2.0), (1, 1.0)] {
                    for dy in 0..2 {
                        let near = pixel(x + dx, y + dy);
                        (0..3).for_each(|c| sum[c] += near[c] * weight / 8.0);
                    }
                }
                let bright = light(sum);
                nv12.push((128.0 + 224.0 * (sum[0] - bright) / 1.8556).round() as u8);
                nv12.push((128.0 + 224.0 * (sum[2] - bright) / 1.5748).round() as u8);
            }
        }
        nv12
    }

    pub fn noise(size: Size, seed: u32) -> Vec<u32> {
        let mut n = seed.wrapping_mul(0x9E37_79B9) | 1;
        let mut next = || {
            n ^= n << 13;
            n ^= n >> 17;
            n ^= n << 5;
            0xFF00_0000 | n >> 4
        };
        (0..size.pixels()).map(|_| next()).collect()
    }

    /// Only what is halfway may fall to the other side.
    #[track_caller]
    pub fn assert_near(expected: &[u8], actual: &[u8]) {
        assert_eq!(expected.len(), actual.len());
        let (mut others, mut most) = (0, 0);
        for (a, b) in expected.iter().zip(actual) {
            others += usize::from(a != b);
            most = most.max(a.abs_diff(*b));
        }
        assert!(most <= 1 && others <= expected.len() / 50, "{others} of {} differ, by up to {most}", expected.len());
    }

    fn whole_picture(pixels: &[u32], size: Size) -> Vec<u8> {
        let mut nv12 = vec![0; length(size)];
        convert(pixels, size, Rect::new(0, 0, size.w, size.h), &mut nv12);
        nv12
    }

    #[test]
    fn the_colors_are_those_of_the_book() {
        for (w, h) in [(2, 2), (18, 6), (642, 358)] {
            let size = Size::new(w, h);
            let pixels = noise(size, 3);
            assert_near(&exactly(&pixels, size), &whole_picture(&pixels, size));
        }
    }

    #[test]
    fn white_black_red_and_blue_are_what_players_expect() {
        let size = Size::new(16, 2);
        for (color, y, u, v) in [(0xFFFF_FFFF, 235, 128, 128), (0xFF00_0000, 16, 128, 128), (0xFFFF_0000, 63, 102, 240), (0xFF00_00FF, 32, 240, 118)] {
            let nv12 = whole_picture(&[color; 32], size);
            assert_eq!(nv12, [vec![y; 32], [u, v].repeat(8)].concat());
        }
    }

    /// Not one at a time, but still every one the same.
    #[test]
    fn a_whole_picture_is_as_its_parts() {
        for (w, h) in [(2, 2), (131, 7), (130, 6), (642, 359), (2561, 1801)] {
            let (size, smaller) = (Size::new(w, h), Size::new(w & !1, h & !1));
            let pixels = noise(size, 9);
            let inside: Vec<u32> = pixels.chunks_exact(w as usize).take(smaller.h as usize).flat_map(|row| row[..smaller.w as usize].to_vec()).collect();
            let mut nv12 = vec![0; length(smaller)];
            convert_all(&pixels, size, &mut nv12);
            assert!(nv12 == whole_picture(&inside, smaller), "{w} {h}");
            assert_near(&exactly(&inside, smaller), &nv12);
        }
    }

    /// How long it takes, for changes to it: `cargo test --release -- --ignored --nocapture how_fast`.
    #[test]
    #[ignore]
    fn how_fast_it_is() {
        for size in [Size::new(2560, 1440), Size::new(3840, 2160)] {
            let (pixels, mut nv12) = (noise(size, 1), vec![0; length(size)]);
            for name in ["one thread", "all"] {
                let times = (0..30).map(|_| {
                    let start = std::time::Instant::now();
                    if name == "all" { convert_all(&pixels, size, &mut nv12) } else { convert(&pixels, size, Rect::new(0, 0, size.w, size.h), &mut nv12) }
                    start.elapsed()
                });
                println!("{size:?} {name}: {:?}", times.min().unwrap());
            }
        }
    }

    #[test]
    fn a_part_changes_nothing_else() {
        let size = Size::new(40, 20);
        let (before, after) = (noise(size, 1), noise(size, 2));
        let mut nv12 = whole_picture(&before, size);
        let (old, new) = (nv12.clone(), whole_picture(&after, size));
        let part = Rect::new(6, 4, 10, 8);
        convert(&after, size, part, &mut nv12);
        for (i, value) in nv12.iter().enumerate() {
            let (x, y) = (i as i32 % 40, i as i32 / 40);
            let is_in = if y < 20 { part.contains(oddsnap_core::geometry::Point { x, y }) } else { (6..16).contains(&x) && (2..6).contains(&(y - 20)) };
            assert_eq!(*value, if is_in { new[i] } else { old[i] }, "{x} {y}");
        }
    }

    #[test]
    fn areas_are_even_and_apart() {
        let size = Size::new(100, 60);
        let areas = vec![Rect::new(-5, 3, 10, 4), Rect::new(200, 0, 5, 5), Rect::new(40, 10, 10, 10), Rect::new(51, 15, 9, 40), Rect::new(90, 50, 20, 20)];
        assert_eq!(even_areas(areas, size), [Rect::new(0, 2, 6, 6), Rect::new(40, 10, 20, 46), Rect::new(90, 50, 10, 10)]);
        assert_eq!(with_edge(Rect::new(0, 2, 6, 6), size), Rect::new(0, 2, 8, 6));
        assert!(even_areas(vec![Rect::default()], size).is_empty());
    }
}
