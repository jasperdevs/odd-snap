//! A stereo sound being built up.

use crate::random::Random;
use crate::sound::{Sound, RATE};
use std::f64::consts::PI;

const SECOND: f64 = RATE as f64;

/// One way an object rings: how high, how loud, and how many seconds until it fades to a third.
pub struct Mode(pub f64, pub f64, pub f64);

pub struct Track {
    pub sides: Sides,
    random: Random,
}

/// Left and right.
pub struct Sides([Vec<f64>; 2]);

impl Sides {
    /// `sample_at` gets the time since the start, and the side: -1 left, 1 right. The left side is made first.
    pub fn add(&mut self, start: f64, seconds: f64, sample_at: impl FnMut(f64, f64) -> f64) {
        self.build(start, seconds, false, sample_at);
    }

    /// Cuts off what was playing, for an instrument with a single voice.
    pub fn take_over(&mut self, start: f64, seconds: f64, sample_at: impl FnMut(f64, f64) -> f64) {
        self.build(start, seconds, true, sample_at);
    }

    fn build(&mut self, start: f64, seconds: f64, choke: bool, mut sample_at: impl FnMut(f64, f64) -> f64) {
        let first = (start * SECOND) as usize;
        for (samples, side) in self.0.iter_mut().zip([-1.0, 1.0]) {
            let Some(samples) = samples.get_mut(first..) else { return };
            let count = ((seconds * SECOND) as usize).min(samples.len());
            for (i, sample) in samples[..count].iter_mut().enumerate() {
                let t = i as f64 / SECOND;
                let ending = ((seconds - t) / 0.01).min(1.0);
                let before = if choke { *sample * (1.0 - t / 0.002).max(0.0) } else { *sample };
                *sample = before + sample_at(t, side) * ending;
            }
            if choke {
                samples[count..].fill(0.0);
            }
        }
    }
}

/// How far a sound has come in, `t` seconds after its start.
pub fn fade(t: f64, attack: f64) -> f64 {
    if t >= attack {
        1.0
    } else {
        0.5 - 0.5 * (PI * t / attack).cos()
    }
}

/// How much a simple filter takes over with every sample, to keep what is below this frequency.
fn share(frequency: f64) -> f64 {
    1.0 - (-2.0 * PI * frequency / SECOND).exp()
}

impl Track {
    pub fn new(seconds: f64) -> Self {
        let length = (seconds * SECOND) as usize;
        // The same noise every time.
        Self { sides: Sides([vec![0.0; length], vec![0.0; length]]), random: Random::new(20) }
    }

    /// A recording, with its sharpest treble turned down a little: a camera at arm's length, not at the ear.
    pub fn recording(&mut self, recording: &[f32], start: f64, speed: f64, force: f64) {
        let (keep, mut low) = (share(4500.0), 0.0);
        self.sides.add(start, (recording.len() - 1) as f64 / speed / SECOND, |t, _| {
            if t == 0.0 {
                low = 0.0;
            }
            let at = t * SECOND * speed;
            let i = (at as usize).min(recording.len() - 2);
            let sample = f64::from(recording[i]) + f64::from(recording[i + 1] - recording[i]) * (at - i as f64);
            low += (sample - low) * keep;
            force * fade(t, 0.0005) * (low + (sample - low) * 0.4)
        });
    }

    /// `width` is how far apart the modes sit between left and right. `punch` is how much higher the first few
    /// milliseconds are: what is struck hard gives a little, then settles.
    pub fn ring(&mut self, start: f64, force: f64, attack: f64, width: f64, punch: f64, modes: &[Mode]) {
        for (m, Mode(frequency, level, decay)) in modes.iter().enumerate() {
            let balance = if m % 2 == 0 { 1.0 } else { -1.0 } * width * m.min(2) as f64 / 2.0;
            self.sides.add(start, (decay * 8.0 + 0.01).min(0.6), |t, side| {
                let bent = t + punch * 0.006 * (1.0 - (-t / 0.006).exp());
                force * level * (1.0 + balance * side) * fade(t, attack) * (-t / decay).exp() * (2.0 * PI * frequency * bent).sin()
            });
        }
    }

    /// A short burst of contact noise between two frequencies.
    pub fn noise(&mut self, start: f64, force: f64, decay: f64, low: f64, high: f64) {
        let (high_pass, low_pass) = (share(low), share(high));
        let (mut rumble, mut smooth, mut smoother) = (0.0, 0.0, 0.0);
        let random = &mut self.random;
        self.sides.add(start, decay * 8.0 + 0.01, |t, _| {
            if t == 0.0 {
                (rumble, smooth, smoother) = (0.0, 0.0, 0.0);
            }
            smooth += (random.either_side() - smooth) * low_pass;
            smoother += (smooth - smoother) * low_pass;
            rumble += (smoother - rumble) * high_pass;
            force * 2.0 * fade(t, 0.0004) * (-t / decay).exp() * (smoother - rumble)
        });
    }

    /// A small room: echoes too close together to hear apart, darker the longer they last.
    pub fn room(&mut self, amount: f64) {
        if amount <= 0.0 {
            return;
        }
        let [left, right] = &self.sides.0;
        let dry: Vec<f64> = left.iter().zip(right).map(|(left, right)| (left + right) / 2.0).collect();
        for (side, samples) in self.sides.0.iter_mut().enumerate() {
            let mut wet = vec![0.0; dry.len()];
            for delay in [487, 577, 673, 757, 853, 967, 1069, 1201] {
                echo(&dry, &mut wet, delay + side * 29);
            }
            for delay in [337, 241, 149, 83] {
                blur(&mut wet, delay + side * 11);
            }
            for (sample, wet) in samples.iter_mut().zip(wet) {
                *sample += wet * amount;
            }
        }
    }

    /// Evens out how loud packs and events sound, and ends in silence.
    pub fn finish(self, loudness: f64) -> Sound {
        const LEVEL: f64 = 0.030;
        const HIGHEST: f64 = 0.5;
        // Ears add up about a fifth of a second.
        let window = RATE as usize / 5;
        let [left, right] = &self.sides.0;
        let length = left.len();
        let (heard_left, heard_right) = (as_heard(left), as_heard(right));
        let (mut peak, mut energy, mut loudest) = (1e-9f64, 0.0, 1e-9f64);
        for i in 0..length {
            peak = peak.max(left[i].abs()).max(right[i].abs());
            energy += heard_left[i] * heard_left[i] + heard_right[i] * heard_right[i];
            if i >= window {
                let old = i - window;
                energy -= heard_left[old] * heard_left[old] + heard_right[old] * heard_right[old];
            }
            loudest = loudest.max(energy);
        }

        let gain = (LEVEL * loudness / (loudest / f64::from(2 * RATE / 5)).sqrt()).min(HIGHEST / peak);
        // Long enough that the ringing dies away instead of being cut off.
        let ending = length as f64 * 0.5;
        let mut samples = Vec::with_capacity(length * 2);
        for i in 0..length {
            let left_over = ((length - 1 - i) as f64 / ending).min(1.0);
            let fade = left_over * left_over * (3.0 - 2.0 * left_over);
            for side in [left, right] {
                samples.push((f32::from(i16::MAX) * (side[i] * gain * fade) as f32) as i16);
            }
        }
        Sound { rate: RATE, channels: 2, samples }
    }
}

fn echo(input: &[f64], output: &mut [f64], delay: usize) {
    let mut line = vec![0.0; delay];
    let mut dark = 0.0;
    for (i, (input, output)) in input.iter().zip(output).enumerate() {
        let echo = line[i % delay];
        dark += (echo - dark) * 0.45;
        line[i % delay] = input + dark * 0.66;
        *output += echo * 0.75;
    }
}

fn blur(samples: &mut [f64], delay: usize) {
    let mut line = vec![0.0; delay];
    for (i, sample) in samples.iter_mut().enumerate() {
        let delayed = line[i % delay];
        let value = *sample + delayed * 0.5;
        line[i % delay] = value;
        *sample = delayed - value * 0.5;
    }
}

/// The K weighting of ITU-R BS.1770 at 44.1 kHz: treble sounds louder than it measures, bass less loud.
fn as_heard(samples: &[f64]) -> Vec<f64> {
    let treble = [1.530_841_230_049_835_5, -2.650_979_995_153_698_5, 1.169_079_079_921_068_2, -1.663_655_113_256_020_4, 0.712_595_428_073_225_4];
    let bass = [1.0, -2.0, 1.0, -1.989_169_673_629_795_7, 0.989_199_035_787_039_4];
    filter(&filter(samples, treble), bass)
}

fn filter(input: &[f64], [b0, b1, b2, a1, a2]: [f64; 5]) -> Vec<f64> {
    let (mut z1, mut z2) = (0.0, 0.0);
    let one = |x: &f64| {
        let y = b0 * x + z1;
        z1 = b1 * x - a1 * y + z2;
        z2 = b2 * x - a2 * y;
        y
    };
    input.iter().map(one).collect()
}
