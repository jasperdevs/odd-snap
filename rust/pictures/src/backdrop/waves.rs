//! Backgrounds like the wallpapers of a new computer: broad folds, each lit along its edge and falling into the shade
//! of the next one.

use super::colors::{Grid, Lab};
use std::f32::consts::PI;

/// Edges are softer than one step, so this is enough for any size.
const LONGEST: f64 = 640.0;

/// What is behind the folds, and the light and dark side of each fold from back to front.
pub struct Look {
    sky: u32,
    sky_low: u32,
    folds: [(u32, u32); 4],
    /// Which way the folds run, in degrees.
    turn: f32,
    phase: f32,
    height: f32,
}

const fn look(sky: (u32, u32), folds: [(u32, u32); 4], turn: f32, phase: f32, height: f32) -> Look {
    Look { sky: sky.0, sky_low: sky.1, folds, turn, phase, height }
}

#[rustfmt::skip]
pub const ALL: [(&str, Look); 6] = [
    ("waves-1", look((0x0B1B5E, 0x3D6BFF), [(0x5B8CFF, 0x1B2FA8), (0x9A7BFF, 0x3A1FA0), (0xFF8FC8, 0x7A2BB8), (0xFFC1A0, 0xD2478F)], -18.0, 0.4, 0.30)),
    ("waves-2", look((0xFFD9A8, 0xFF9A62), [(0xFFB26B, 0xF0603C), (0xFF8A5C, 0xC9304A), (0xF25F7A, 0x7E1F5C), (0x9B3A8C, 0x2B1048)], 14.0, 2.1, 0.26)),
    ("waves-3", look((0xBFF3EA, 0x5ED3E0), [(0x7FE6DC, 0x1FA3B8), (0x3FC4D8, 0x0B6CA0), (0x2A93D5, 0x0A3E86), (0x1E5FB8, 0x071F55)], -10.0, 3.6, 0.28)),
    ("waves-4", look((0x0A0A12, 0x1B1230), [(0x5A1F3C, 0x12070F), (0xE2482D, 0x3B0A12), (0xFF9A3D, 0x7A150F), (0x3A0F24, 0x08040A)], 24.0, 5.2, 0.34)),
    ("waves-5", look((0xF4F1FA, 0xE3DDF2), [(0xFFFFFF, 0xD3CBEA), (0xFBEFF5, 0xE3BFD8), (0xF1F4FF, 0xB9C6EC), (0xFFFFFF, 0xC9C2E6)], -22.0, 1.3, 0.28)),
    ("waves-6", look((0x04060C, 0x0C1420), [(0x23364F, 0x070B14), (0x3E6E8E, 0x0A1520), (0x79B7C9, 0x123040), (0x1A2A3C, 0x04070C)], 12.0, 4.4, 0.32)),
];

pub fn paint(look: &Look, width: i32, height: i32) -> Grid {
    let shrink = (LONGEST / f64::from(width.max(height))).min(1.0);
    let small = |size: i32| ((f64::from(size) * shrink).round_ties_even() as usize).max(2);
    let (columns, rows) = (small(width), small(height));
    let (w, h) = (columns as f32, rows as f32);
    let (sky, sky_low) = (Lab::of(look.sky), Lab::of(look.sky_low));
    let folds = look.folds.map(|(light, dark)| (Lab::of(light), Lab::of(dark)));
    let turn = look.turn * PI / 180.0;
    let (sin, cos) = (turn.sin(), turn.cos());
    let longest = w.max(h);
    let depth = if sky.l > 0.93 { 0.15 } else { 0.34 }; // pale ones get murky otherwise
    // Turned folds have to reach the corners too.
    let reach = (sin.abs() * w + cos.abs() * h) / longest;

    let value = |i: usize| {
        let (px, py) = (((i % columns) as f32 - w / 2.0) / longest, ((i / columns) as f32 - h / 2.0) / longest);
        let (along, down) = (px * cos + py * sin, (py * cos - px * sin) / reach + 0.5);
        let mut color = mix(sky, sky_low, smooth(0.0, 0.8, down));
        for (n, (light, dark)) in folds.iter().enumerate() {
            let i = n as f32;
            let top = 0.16
                + i * 0.21
                + look.height
                    * 0.32
                    * ((along * (3.1 - i * 0.35) + look.phase + i * 1.7).sin()
                        + 0.35 * (along * (6.3 + i * 0.6) + look.phase * 1.9 + i * 2.6).sin());
            let inside = down - top;
            if inside < 0.0 {
                // The fold in front throws a soft shade on what is behind it.
                let shade = depth * (inside / 0.075).exp();
                color = Lab { l: color.l * (1.0 - shade), a: color.a * (1.0 - shade * 0.5), b: color.b * (1.0 - shade * 0.5) };
            }
            let covers = smooth(-0.003, 0.003, inside);
            if covers <= 0.0 {
                continue;
            }
            let deep = -inside.max(0.0);
            let lit = (deep / (0.13 + 0.05 * (along * 2.2 + i).sin())).exp();
            let rim = 0.05 * (deep / 0.012).exp();
            let fold = mix(*dark, *light, (lit * (0.75 + 0.3 * (along * 2.7 + look.phase + i * 2.2).sin())).clamp(0.0, 1.0));
            color = mix(color, Lab { l: (fold.l + rim).min(1.0), ..fold }, covers);
        }
        color.encoded()
    };
    let mut values = vec![[0.0; 3]; columns * rows];
    let part = values.len().div_ceil(std::thread::available_parallelism().map_or(1, |n| n.get()).min(8));
    std::thread::scope(|scope| {
        for (n, values) in values.chunks_mut(part).enumerate() {
            let value = &value;
            scope.spawn(move || values.iter_mut().enumerate().for_each(|(i, to)| *to = value(n * part + i)));
        }
    });
    Grid { values, columns, rows }
}

fn mix(a: Lab, b: Lab, t: f32) -> Lab {
    a * (1.0 - t) + b * t
}

fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let t = ((value - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
