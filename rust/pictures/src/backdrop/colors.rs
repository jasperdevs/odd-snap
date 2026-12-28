//! Paints the colors behind a screenshot. Colors are mixed in OKLab, where halfway between two colors also looks
//! halfway, so orange and violet do not turn gray in between. A little noise hides the steps between shades.

use crate::paint::{channel, in_parts};
use oddsnap_core::image::Image;
use std::f32::consts::PI;
use std::ops::{Add, Mul};

/// Light values on a small grid. They are so smooth that everything in between can be worked out.
pub struct Grid {
    pub values: Vec<[f32; 3]>,
    pub columns: usize,
    pub rows: usize,
}

const GRID_SIZE: usize = 96;

/// Where the colors of a blend sit, as shares of the width and height, and how far each one reaches.
const LAYOUTS: [[(f32, f32, f32); 5]; 3] = [
    [(0.05, 0.05, 0.55), (0.95, 0.15, 0.50), (0.20, 0.95, 0.50), (0.90, 0.95, 0.60), (0.50, 0.45, 0.30)],
    [(0.00, 0.30, 0.50), (0.60, 0.00, 0.45), (1.00, 0.55, 0.50), (0.35, 1.00, 0.60), (0.55, 0.60, 0.28)],
    [(0.10, 0.00, 0.60), (1.00, 0.00, 0.45), (0.75, 0.70, 0.40), (0.00, 1.00, 0.60), (0.35, 0.50, 0.30)],
];

#[derive(Clone, Copy, Default)]
pub struct Lab {
    pub l: f32,
    pub a: f32,
    pub b: f32,
}

impl Add for Lab {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self { l: self.l + other.l, a: self.a + other.a, b: self.b + other.b }
    }
}

impl Mul<f32> for Lab {
    type Output = Self;
    fn mul(self, by: f32) -> Self {
        Self { l: self.l * by, a: self.a * by, b: self.b * by }
    }
}

impl Lab {
    pub fn of(color: u32) -> Self {
        let linear = |shift| {
            let c = channel(color, shift) as f32 / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        let (r, g, b) = (linear(16), linear(8), linear(0));
        let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        Self {
            l: 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
            a: 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
            b: 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
        }
    }

    fn chroma(self) -> f32 {
        (self.a * self.a + self.b * self.b).sqrt()
    }

    fn hue(self) -> f32 {
        self.b.atan2(self.a)
    }

    /// Red, green and blue as light, below 0 and above 1 for what a screen cannot show.
    fn light(self) -> [f32; 3] {
        let cube = |a: f32, b: f32| {
            let v = self.l + a * self.a + b * self.b;
            v * v * v
        };
        let l = cube(0.396_337_78, 0.215_803_76);
        let m = cube(-0.105_561_346, -0.063_854_17);
        let s = cube(-0.089_484_18, -1.291_485_5);
        [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
            -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ]
    }

    /// Red, green and blue from 0 to 1, as a picture has them.
    pub fn encoded(self) -> [f32; 3] {
        self.light().map(|c| {
            let c = c.clamp(0.0, 1.0);
            if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
        })
    }

    /// A color stronger than a screen can show gets paler, instead of shifting to another hue.
    fn color(mut self) -> u32 {
        for _ in 0..12 {
            if self.light().iter().all(|c| (-0.001..=1.001).contains(c)) {
                break;
            }
            self = Self { l: self.l, a: self.a * 0.92, b: self.b * 0.92 };
        }
        let [r, g, b] = self.encoded().map(|c| (c * 255.0).round_ties_even() as u32);
        0xFF00_0000 | r << 16 | g << 8 | b
    }
}

/// `layout` picks one of a few arrangements, so looks with similar colors still differ.
pub fn paint(to: &mut Image, colors: &[u32], layout: usize) {
    if let [color] = colors {
        return to.pixels.fill(*color);
    }
    let colors: Vec<Lab> = colors.iter().map(|color| Lab::of(*color)).collect();
    fill(to, &blend(&colors, &LAYOUTS[layout % LAYOUTS.len()], to.width as f32, to.height as f32));
}

fn blend(colors: &[Lab], spots: &[(f32, f32, f32)], width: f32, height: f32) -> Grid {
    // Spots keep their shape on wide and tall pictures.
    let (wide, tall) = ((width / height).max(1.0), (height / width).max(1.0));
    let last = GRID_SIZE as f32 - 1.0;
    let value = |i: usize| {
        let (u, v) = ((i % GRID_SIZE) as f32 / last, (i / GRID_SIZE) as f32 / last);
        let (mut sum, mut total) = (Lab::default(), 0.0);
        for (i, (x, y, reach)) in spots.iter().enumerate() {
            let (dx, dy) = ((u - x) * wide / wide.max(tall), (v - y) * tall / wide.max(tall));
            let weight = (-(dx * dx + dy * dy) / (2.0 * reach * reach * 0.32)).exp() + 1e-4;
            sum = sum + colors[i % colors.len()] * weight;
            total += weight;
        }
        (sum * (1.0 / total)).encoded()
    };
    Grid { values: (0..GRID_SIZE * GRID_SIZE).map(value).collect(), columns: GRID_SIZE, rows: GRID_SIZE }
}

pub fn fill(to: &mut Image, grid: &Grid) {
    let (width, height) = (to.width as usize, to.height as f32);
    // Between which two values each pixel is, and how far from the first.
    let between = |i: usize, size: f32, count: usize| {
        let at = (i as f32 + 0.5) / size * (count - 1) as f32;
        let first = (at as usize).min(count - 2);
        (first, at - first as f32)
    };
    let across: Vec<(usize, f32)> = (0..width).map(|x| between(x, width as f32, grid.columns)).collect();
    in_parts(to, |first, pixels| {
        for (y, row) in (first..).zip(pixels.chunks_exact_mut(width)) {
            let (above, down) = between(y, height, grid.rows);
            let top = &grid.values[above * grid.columns..][..grid.columns];
            let bottom = &grid.values[(above + 1) * grid.columns..][..grid.columns];
            let mut noise = (y as u32).wrapping_mul(2_654_435_761).wrapping_add(12345);
            for (pixel, (left, right)) in row.iter_mut().zip(&across) {
                noise ^= noise << 13;
                noise ^= noise >> 17;
                noise ^= noise << 5;
                let grain = (noise & 0xFFFF) as f32 / 65536.0; // spreads the rounding, at most one step
                *pixel = 0xFF00_0000;
                for i in 0..3 {
                    let above = top[*left][i] + (top[left + 1][i] - top[*left][i]) * right;
                    let below = bottom[*left][i] + (bottom[left + 1][i] - bottom[*left][i]) * right;
                    *pixel |= (((above + (below - above) * down) * 255.0 + grain) as u32).min(255) << (16 - i * 8);
                }
            }
        }
    });
}

/// Colors that go with a screenshot: its own strongest color and neighbors of it, lighter or darker than the picture.
pub fn matching(source: &Image) -> [u32; 5] {
    let (accent, lightness) = accent(source);
    // A white page needs some color behind it to stand out; a dark one looks best on something deep, not glaring.
    let dark = lightness < 0.5;
    let (mut hue, mut chroma) = (accent.hue(), accent.chroma().clamp(0.0, if dark { 0.095 } else { 0.125 }));
    if chroma < 0.025 {
        // A picture without color gets a quiet blue gray instead of a made-up one.
        (hue, chroma) = (-1.75, 0.03);
    }
    let parts = if dark {
        [(0.60, 0.30, 1.0), (0.47, 0.0, 1.1), (0.40, -0.45, 1.0), (0.28, -0.7, 0.9), (0.52, 0.6, 0.9)]
    } else {
        [(0.91, 0.5, 0.6), (0.80, 0.1, 1.05), (0.74, -0.35, 1.1), (0.66, -0.8, 1.1), (0.85, 0.8, 0.8)]
    };
    parts.map(|(l, turn, strength): (f32, f32, f32)| {
        Lab { l, a: (hue + turn).cos() * chroma * strength, b: (hue + turn).sin() * chroma * strength }.color()
    })
}

/// The strongest color and how light the picture is.
fn accent(source: &Image) -> (Lab, f32) {
    // Colors vote for their direction on the color wheel; vivid ones count more than pale ones.
    const SLICES: usize = 24;
    let mut votes = [(Lab::default(), 0f32); SLICES];
    let (mut lightness, mut count) = (0.0, 0);
    let (width, height) = (source.width as usize, source.height as usize);
    let (step_x, step_y) = ((width / 96).max(1), (height / 96).max(1));
    for y in (step_y / 2..height).step_by(step_y) {
        for x in (step_x / 2..width).step_by(step_x) {
            let color = Lab::of(source.pixels[y * width + x]);
            lightness += color.l;
            count += 1;
            let chroma = color.chroma();
            if chroma < 0.02 || color.l < 0.15 || color.l > 0.97 {
                continue;
            }
            let weight = chroma * chroma;
            let vote = &mut votes[((color.hue() + PI) / (2.0 * PI) * SLICES as f32) as usize % SLICES];
            *vote = (vote.0 + color * weight, vote.1 + weight);
        }
    }
    let best = votes.into_iter().fold((Lab::default(), 0.0), |best, vote| if vote.1 > best.1 { vote } else { best });
    let color = if best.1 > 0.0 { best.0 * (1.0 / best.1) } else { Lab::default() };
    (color, if count > 0 { lightness / count as f32 } else { 1.0 })
}

/// Makes the colors of a small picture stronger, and keeps it from getting too dark or too white to set off a
/// screenshot.
pub fn enliven(tiny: &mut Image) {
    for pixel in &mut tiny.pixels {
        let color = Lab::of(*pixel);
        *pixel = Lab { l: 0.30 + color.l * 0.52, a: color.a * 2.6, b: color.b * 2.6 }.color();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_come_back() {
        for color in [0xFF00_0000, 0xFFFF_FFFF, 0xFFFF_8A5C, 0xFF12_34AB, 0xFF00_FF00] {
            assert_eq!(Lab::of(color).color(), color, "{color:x}");
        }
    }

    #[test]
    fn a_picture_without_color_gets_blue_gray() {
        for gray in [0xFFFF_FFFF, 0xFF20_2020] {
            let colors = matching(&Image { pixels: vec![gray; 100], width: 10, height: 10 });
            assert!(colors.iter().all(|c| channel(*c, 0) > channel(*c, 16)), "{colors:x?}");
        }
    }
}
