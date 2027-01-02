//! The small picture of a sound on the settings page. Its bars take the accent color from left to right while it plays,
//! and move when another sound is chosen. It is never turned for languages that are read from right to left.

use crate::Sound;
use std::time::Duration;

pub const BARS: usize = 24;
pub const BAR_WIDTH: f64 = 2.0;
pub const GAP: f64 = 2.0;
/// The height of the picture. Bars stand in the middle of it, with round ends.
pub const TALLEST: f64 = 20.0;
pub const WIDTH: f64 = BARS as f64 * (BAR_WIDTH + GAP) - GAP;

// Most of the sounds are over in a tenth of a second, which nobody could follow.
const SHORTEST: Duration = Duration::from_millis(500);
pub const CHANGE: Duration = Duration::from_millis(220);
const FADE: Duration = Duration::from_millis(260);

/// A new volume is saved and heard once the slider rests for this long, or without a sound when the window closes.
pub const VOLUME_RESTS: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bar {
    pub height: f64,
    /// How much of the accent color covers the quiet color, from 0 to 1.
    pub heard: f64,
}

/// Times are given as how long ago something was. `None` means it is over, as always without animations.
#[derive(Clone, Debug, Default)]
pub struct Wave {
    before: [f64; BARS],
    levels: [f64; BARS],
    length: Duration,
}

fn between(from: f64, to: f64, share: f64) -> f64 {
    from + (to - from) * share
}

/// Fast at first, slow at the end.
fn change(shown: Option<Duration>) -> f64 {
    let left = 1.0 - shown.map_or(1.0, |shown| shown.as_secs_f64() / CHANGE.as_secs_f64()).min(1.0);
    1.0 - left.powi(3)
}

impl Wave {
    /// Another sound. `shown` is for the one before: its bars move on from where they are.
    pub fn show(&mut self, sound: &Sound, shown: Option<Duration>) {
        let changed = change(shown);
        for (before, level) in self.before.iter_mut().zip(self.levels) {
            *before = between(*before, level, changed);
        }
        self.levels.copy_from_slice(&sound.levels(BARS));
    }

    /// Returns how long the picture moves from now on.
    pub fn play(&mut self, sound: &Sound) -> Duration {
        self.length = sound.length().max(SHORTEST);
        self.length + FADE
    }

    pub fn bars(&self, shown: Option<Duration>, playing: Option<Duration>) -> [Bar; BARS] {
        let changed = change(shown);
        let (played, glow) = match playing {
            Some(time) if !self.length.is_zero() => {
                let (time, length) = (time.as_secs_f64(), self.length.as_secs_f64());
                let played = (time / length).min(1.0) * (BARS + 1) as f64;
                (played, (1.0 - (time - length) / FADE.as_secs_f64()).clamp(0.0, 1.0))
            }
            _ => (0.0, 0.0),
        };
        std::array::from_fn(|i| {
            // The bar that is heard right now jumps a little.
            let jump = glow * (1.0 - (played - i as f64 - 1.0).abs() / 2.0).max(0.0) * 0.25;
            let level = between(self.before[i], self.levels[i], changed);
            Bar {
                height: (level * (1.0 + jump) * TALLEST).clamp(BAR_WIDTH, TALLEST),
                heard: glow * (played - i as f64).clamp(0.0, 1.0),
            }
        })
    }
}
