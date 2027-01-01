//! The sound of a recording, kept in step with its picture.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

/// Always 16 bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundFormat {
    pub rate: u32,
    pub channels: u16,
}

pub const DESKTOP: SoundFormat = SoundFormat { rate: 48_000, channels: 2 };
pub const MICROPHONE: SoundFormat = SoundFormat { rate: 48_000, channels: 1 };

impl SoundFormat {
    pub fn block(self) -> u32 {
        u32::from(self.channels) * 2
    }

    pub fn bytes_per_second(self) -> u32 {
        self.rate * self.block()
    }
}

/// Sound arrives up to a tenth of a second late; more than that is missing.
const TOLERANCE: f64 = 0.15;
/// Nothing comes this late. Then it is silent, and who waits for sound gets that.
const SILENT: f64 = 1.0;

/// Counts what there is of a sound. Windows sends nothing while a computer is silent, so gaps are filled, or all sound
/// after one would play too early.
pub struct InStep {
    format: SoundFormat,
    pub written: u64,
    /// Nothing came right before. What comes first after that says exactly how much is missing.
    is_first: bool,
}

impl InStep {
    pub fn new(format: SoundFormat) -> Self {
        Self { format, written: 0, is_first: true }
    }

    fn bytes(&self, time: Duration) -> u64 {
        let block = u64::from(self.format.block());
        (time.as_nanos() * u128::from(self.format.bytes_per_second()) / 1_000_000_000) as u64 / block * block
    }

    /// When the next sound plays.
    pub fn time(&self) -> Duration {
        Duration::from_secs_f64(self.written as f64 / f64::from(self.format.bytes_per_second()))
    }

    /// How much silence comes before a piece with this many bytes. `recorded` is how long the recording is at its end.
    pub fn missing(&mut self, count: usize, recorded: Duration) -> u64 {
        let missing = self.bytes(recorded).saturating_sub(self.written + count as u64);
        // A device begins a moment after the picture. Its first piece holds everything since then, so what is missing
        // before it is known exactly.
        let is_missing = std::mem::take(&mut self.is_first) || missing as f64 > TOLERANCE * f64::from(self.format.bytes_per_second());
        if is_missing { missing } else { 0 }
    }

    /// How much of the very first piece is from before the recording.
    pub fn too_early(&self, count: usize, recorded: Duration) -> usize {
        if self.written > 0 { 0 } else { count.saturating_sub(self.bytes(recorded) as usize) }
    }

    /// How much silence there is for sure, when nothing came for long.
    pub fn silence(&mut self, recorded: Duration) -> u64 {
        let missing = self.bytes(recorded).saturating_sub(self.written);
        if missing as f64 <= SILENT * f64::from(self.format.bytes_per_second()) {
            return 0;
        }
        self.is_first = true;
        missing - self.bytes(Duration::from_secs_f64(SILENT / 2.0))
    }

    /// What is missing at the very end.
    pub fn rest(&self, recorded: Duration) -> u64 {
        self.bytes(recorded).saturating_sub(self.written)
    }
}

/// Where a preview reads the sound from. It can be played from anywhere.
pub fn preview_arguments(recording: &Path, output: &Path) -> crate::ffmpeg::Args {
    crate::ffmpeg::Args::new("-y -i").one(recording).words("-map 0:a:0 -ac 2 -ar 44100 -c:a pcm_s16le").one(output)
}

/// Waits until the sound for a preview is written.
pub fn make_preview(ffmpeg: &Path, recording: &Path, output: &Path, cancel: &AtomicBool) -> crate::Result<()> {
    crate::ffmpeg::run_quietly(ffmpeg, &preview_arguments(recording, output), None, cancel, |_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: usize = 192_000;

    fn s(seconds: f64) -> Duration {
        Duration::from_secs_f64(seconds)
    }

    /// Where it starts after a second of sound.
    fn after_a_second() -> InStep {
        let mut sound = InStep::new(DESKTOP);
        assert_eq!(sound.missing(SECOND, s(1.0)), 0);
        sound.written += SECOND as u64;
        sound
    }

    #[test]
    fn sound_after_a_silence_is_not_moved_forward() {
        let mut sound = after_a_second();
        assert_eq!(sound.missing(SECOND / 10, s(5.0)), SECOND as u64 * 39 / 10); // nothing played in between
        assert_eq!(sound.time(), s(1.0));
    }

    #[test]
    fn steady_sound_is_left_alone() {
        for recorded in [1.1, 1.2, 1.0] {
            assert_eq!(after_a_second().missing(SECOND / 10, s(recorded)), 0);
        }
    }

    #[test]
    fn a_late_start_is_filled_exactly() {
        let tenth = SECOND / 10;
        let mut sound = InStep::new(DESKTOP);
        assert_eq!((sound.too_early(tenth, s(0.02)), sound.too_early(tenth, s(0.2))), (tenth * 4 / 5, 0));
        assert_eq!(sound.missing(tenth, s(0.2)), tenth as u64);
        sound.written += 2 * tenth as u64;
        assert_eq!(sound.missing(tenth, s(0.4)), 0); // a little late is normal later on
    }

    #[test]
    fn nobody_waits_for_sound_that_does_not_come() {
        let mut sound = after_a_second();
        assert_eq!(sound.silence(s(2.0)), 0);
        let filled = sound.silence(s(2.5));
        assert_eq!(filled, SECOND as u64);
        sound.written += filled;
        // What comes now is put exactly where it belongs, as at the start.
        assert_eq!(sound.missing(SECOND / 100, s(2.6)), SECOND as u64 * 59 / 100);
        assert_eq!(sound.rest(s(3.0)), SECOND as u64);
    }
}
