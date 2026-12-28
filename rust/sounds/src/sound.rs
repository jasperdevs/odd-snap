//! A sound in memory.

use crate::{Error, Result};
use std::sync::Arc;
use std::time::Duration;

/// The rate of every sound that is made here.
pub const RATE: u32 = 44_100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sound {
    pub rate: u32,
    /// 1 or 2.
    pub channels: u16,
    /// Left and right take turns.
    pub samples: Vec<i16>,
}

impl Sound {
    pub fn frames(&self) -> usize {
        self.samples.len() / usize::from(self.channels.max(1))
    }

    pub fn length(&self) -> Duration {
        Duration::from_secs_f64(self.frames() as f64 / f64::from(self.rate.max(1)))
    }

    /// From 0 to 100.
    pub fn at_volume(self: Arc<Self>, volume: u8) -> Arc<Self> {
        if volume >= 100 {
            return self;
        }
        // As ears hear it: half as strong is not half as loud.
        let strength = (f64::from(volume) / 100.0).powi(2);
        let samples = self.samples.iter().map(|sample| (f64::from(*sample) * strength) as i16).collect();
        Arc::new(Self { samples, ..*self })
    }

    /// How loud it is in each of so many parts, from 0 to 1 for the loudest.
    pub fn levels(&self, parts: usize) -> Vec<f64> {
        let mut levels = vec![0.0f64; parts];
        for (i, sample) in self.samples.iter().enumerate() {
            let level = &mut levels[i * parts / self.samples.len()];
            *level = level.max(f64::from(*sample).abs());
        }
        let loudest = levels.iter().copied().fold(0.0, f64::max);
        if loudest > 0.0 {
            // As ears hear it, as above.
            levels.iter_mut().for_each(|level| *level = (*level / loudest).powf(0.7));
        }
        levels
    }

    /// A WAV file with 16-bit samples, the only kind that needs no decoding.
    pub fn from_wav(file: &[u8]) -> Result<Self> {
        let bad = || Error::new("This is not a WAV file with 16-bit samples.");
        let short = |bytes: &[u8], at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        if file.len() < 12 || &file[..4] != b"RIFF" || &file[8..12] != b"WAVE" {
            return Err(bad());
        }
        let (mut rest, mut format) = (&file[12..], None);
        while rest.len() >= 8 {
            let size = u32::from_le_bytes([rest[4], rest[5], rest[6], rest[7]]) as usize;
            let part = &rest[8..rest.len().min(8usize.saturating_add(size))];
            match &rest[..4] {
                b"fmt " if part.len() >= 16 => {
                    let (kind, channels, bits) = (short(part, 0), short(part, 2), short(part, 14));
                    let rate = u32::from_le_bytes([part[4], part[5], part[6], part[7]]);
                    if kind != 1 || bits != 16 || !(1..=2).contains(&channels) || rate == 0 {
                        return Err(bad());
                    }
                    format = Some((rate, channels));
                }
                b"data" => {
                    let (rate, channels) = format.ok_or_else(bad)?;
                    let frame = 2 * usize::from(channels);
                    let whole = &part[..part.len() / frame * frame];
                    return Ok(Self { rate, channels, samples: whole.chunks_exact(2).map(|two| short(two, 0) as i16).collect() });
                }
                _ => {}
            }
            // Parts start at even places.
            rest = rest.get(8usize.saturating_add(size).saturating_add(size % 2)..).unwrap_or_default();
        }
        Err(bad())
    }

    pub fn to_wav(&self) -> Vec<u8> {
        let size = self.samples.len() as u32 * 2;
        let frame = self.channels * 2;
        let mut file = Vec::with_capacity(44 + size as usize);
        file.extend(b"RIFF");
        file.extend((36 + size).to_le_bytes());
        file.extend(b"WAVEfmt ");
        file.extend(16u32.to_le_bytes());
        file.extend(1u16.to_le_bytes());
        file.extend(self.channels.to_le_bytes());
        file.extend(self.rate.to_le_bytes());
        file.extend((self.rate * u32::from(frame)).to_le_bytes());
        file.extend(frame.to_le_bytes());
        file.extend(16u16.to_le_bytes());
        file.extend(b"data");
        file.extend(size.to_le_bytes());
        file.extend(self.samples.iter().flat_map(|sample| sample.to_le_bytes()));
        file
    }
}
