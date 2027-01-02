//! Makes pictures larger or smaller exactly like the best way of GDI+, which the C# app uses. The models see the same
//! pixels then, and stickers have the same edges.

/// What is outside of the picture.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outside {
    Mirror,
    Nothing,
}

/// Steps from one pixel to the next on the curve.
const STEPS: i32 = 128;

/// How much of each old pixel is in a new one, for every new pixel.
fn parts(from: usize, to: usize, outside: Outside, nudge: f64) -> Vec<Vec<(usize, f32)>> {
    let ratio = from as f64 / to as f64;
    let step = ratio.max(1.0) / f64::from(STEPS);
    // Positions go in parts of 65536.
    let advance = (ratio * 65536.0).round() / 65536.0;
    let start = ratio / 2.0 + nudge;
    let curve: Vec<f64> = (-2 * STEPS..=2 * STEPS)
        .map(|i| {
            let x = f64::from(i.abs()) / f64::from(STEPS);
            let y = if x <= 1.0 { x * x * x - 2.0 * x * x + 1.0 } else { -x * x * x + 5.0 * x * x - 8.0 * x + 4.0 };
            y / f64::from(STEPS)
        })
        .collect();
    (0..to)
        .map(|i| {
            let middle = start + i as f64 * advance;
            let mut parts: Vec<(usize, f64)> = Vec::new();
            for (k, share) in (-2 * STEPS..).zip(&curve) {
                let at = (middle + f64::from(k) * step).floor() as i64;
                let at = match outside {
                    Outside::Nothing if !(0..from as i64).contains(&at) => continue,
                    Outside::Nothing => at as usize,
                    Outside::Mirror => {
                        let at = at.rem_euclid(from as i64 * 2) as usize;
                        at.min(from * 2 - 1 - at)
                    }
                };
                match parts.last_mut() {
                    Some((last, sum)) if *last == at => *sum += share,
                    _ => parts.push((at, *share)),
                }
            }
            parts.into_iter().map(|(at, share)| (at, share as f32)).collect()
        })
        .collect()
}

/// `N` numbers for a pixel. With four the last one is the alpha, and the others are multiplied by it.
pub fn scale<const N: usize>(pixels: &[[u8; N]], size: (usize, usize), to: (usize, usize), outside: Outside) -> Vec<[u8; N]> {
    if size == to {
        return pixels.to_vec();
    }
    // When a new pixel starts exactly on a step, GDI+ takes one of the two by how its numbers happen to round.
    let ratio = size.0 as f64 / to.0 as f64;
    let nudge = if ratio.log2().fract() != 0.0 { 1e-7 } else { -1e-7 };
    let across = parts(size.0, to.0, outside, nudge);
    let down = parts(size.1, to.1, outside, -1e-7);

    let whole = |sums: [f32; N]| {
        let mut pixel = sums.map(|sum| (sum + 0.5) as u8);
        if N == 4 {
            pixel = pixel.map(|color| color.min(pixel[3]));
        }
        pixel
    };
    let mut wide = Vec::with_capacity(to.0 * size.1);
    for row in pixels.chunks_exact(size.0) {
        wide.extend(across.iter().map(|parts| {
            let mut sums = [0f32; N];
            for (x, share) in parts {
                sums.iter_mut().zip(row[*x]).for_each(|(sum, color)| *sum += f32::from(color) * share);
            }
            whole(sums)
        }));
    }
    let mut result = Vec::with_capacity(to.0 * to.1);
    let mut sums = vec![[0f32; N]; to.0];
    for parts in &down {
        sums.fill([0.0; N]);
        for (y, share) in parts {
            for (sums, pixel) in sums.iter_mut().zip(&wide[y * to.0..]) {
                sums.iter_mut().zip(pixel).for_each(|(sum, color)| *sum += f32::from(*color) * share);
            }
        }
        result.extend(sums.iter().map(|sums| whole(*sums)));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(from: usize, to: usize) -> Vec<u8> {
        let dot: Vec<[u8; 1]> = (0..from * 4).map(|i| [if i % from == from / 2 { 255 } else { 128 }]).collect();
        scale(&dot, (from, 4), (to, 4), Outside::Mirror)[to..to * 2].iter().map(|pixel| pixel[0]).collect()
    }

    /// The numbers are from GDI+.
    #[test]
    fn a_dot_becomes_what_gdi_makes_of_it() {
        assert_eq!(row(16, 32)[11..21], [128, 127, 120, 122, 168, 228, 228, 169, 123, 120]);
        assert_eq!(row(32, 16)[5..11], [128, 125, 147, 183, 121, 128]);
        assert_eq!(row(16, 24)[8..18], [128, 127, 117, 158, 233, 202, 127, 122, 128, 128]);
        assert_eq!(row(17, 16)[5..11], [128, 117, 199, 199, 117, 128]);
    }

    #[test]
    fn edges_fade_only_without_a_mirror() {
        let full = vec![[255; 4]; 256];
        let edge = |to, outside| scale(&full, (16, 16), (to, to), outside)[to * (to / 2)][3];
        assert_eq!([32, 8, 24].map(|to| edge(to, Outside::Nothing)), [188, 237, 207]);
        assert_eq!([32, 8, 24, 16].map(|to| edge(to, Outside::Mirror)), [255; 4]);
        assert_eq!(edge(16, Outside::Nothing), 255);
    }
}
