//! The sound of a recording, kept in step with its picture.

use std::fs::File;
use std::io::{BufWriter, Error, Result, Seek, SeekFrom, Write};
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
const HEADER: usize = 46;

/// Windows sends nothing while a computer is silent, so gaps are filled, or all sound after one would play too early.
pub struct RecordedSound<W: Write + Seek> {
    output: W,
    format: SoundFormat,
    written: u64,
}

impl RecordedSound<BufWriter<File>> {
    pub fn create(path: &Path, format: SoundFormat) -> Result<Self> {
        Self::new(BufWriter::with_capacity(1 << 16, File::create(path)?), format)
    }
}

impl<W: Write + Seek> RecordedSound<W> {
    pub fn new(mut output: W, format: SoundFormat) -> Result<Self> {
        output.write_all(&header(format, 0))?;
        Ok(Self { output, format, written: 0 })
    }

    /// `recorded` is how long the recording is at the end of this piece.
    pub fn write(&mut self, piece: &[u8], recorded: Duration) -> Result<()> {
        let mut missing = missing_bytes(self.written, piece.len(), recorded, self.format);
        if self.written + missing + piece.len() as u64 > u64::from(u32::MAX) - HEADER as u64 {
            return Err(Error::other("A sound file can't be larger than 4 GB."));
        }
        let silence = [0; 1 << 12];
        while missing > 0 {
            let part = missing.min(silence.len() as u64);
            self.output.write_all(&silence[..part as usize])?;
            self.written += part;
            missing -= part;
        }
        self.output.write_all(piece)?;
        self.written += piece.len() as u64;
        Ok(())
    }

    pub fn finish(mut self) -> Result<W> {
        self.output.seek(SeekFrom::Start(0))?;
        self.output.write_all(&header(self.format, self.written as u32))?;
        self.output.flush()?;
        Ok(self.output)
    }
}

pub(crate) fn missing_bytes(written: u64, count: usize, recorded: Duration, format: SoundFormat) -> u64 {
    let second = f64::from(format.bytes_per_second());
    let missing = (recorded.as_secs_f64() * second) as i64 - written as i64 - count as i64;
    // A device begins a moment after the picture. Its first piece holds everything since then, so what is missing before
    // it is known exactly.
    let is_missing = missing > 0 && (written == 0 || missing as f64 > TOLERANCE * second);
    if is_missing { missing as u64 / u64::from(format.block()) * u64::from(format.block()) } else { 0 }
}

fn header(format: SoundFormat, bytes: u32) -> Vec<u8> {
    let mut header = Vec::with_capacity(HEADER);
    header.extend(b"RIFF");
    header.extend((bytes + HEADER as u32 - 8).to_le_bytes());
    header.extend(b"WAVEfmt ");
    header.extend(18u32.to_le_bytes());
    header.extend(1u16.to_le_bytes());
    header.extend(format.channels.to_le_bytes());
    header.extend(format.rate.to_le_bytes());
    header.extend(format.bytes_per_second().to_le_bytes());
    header.extend((format.block() as u16).to_le_bytes());
    header.extend(16u16.to_le_bytes());
    header.extend(0u16.to_le_bytes());
    header.extend(b"data");
    header.extend(bytes.to_le_bytes());
    header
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
    use std::io::Cursor;

    const SECOND: usize = 192_000;

    #[test]
    fn sound_after_a_silence_is_not_moved_forward() {
        let mut sound = RecordedSound::new(Cursor::new(Vec::new()), DESKTOP).unwrap();
        let piece = [1; SECOND / 10];
        sound.write(&piece, Duration::from_millis(100)).unwrap();
        sound.write(&piece, Duration::from_secs(5)).unwrap(); // nothing played in between
        let file = sound.finish().unwrap().into_inner();
        assert_eq!(u32::from_le_bytes(file[42..46].try_into().unwrap()) as usize, SECOND * 5);
        assert_eq!(u32::from_le_bytes(file[4..8].try_into().unwrap()) as usize, file.len() - 8);
        let samples = &file[HEADER..];
        assert_eq!((samples.len(), samples[0], samples[SECOND * 2], samples[SECOND * 5 - 1]), (SECOND * 5, 1, 0, 1));
    }

    #[test]
    fn steady_sound_is_left_alone() {
        for recorded in [1.0, 1.1, 0.9] {
            let missing = missing_bytes(SECOND as u64 * 9 / 10, SECOND / 10, Duration::from_secs_f64(recorded), DESKTOP);
            assert_eq!(missing, 0);
        }
    }

    #[test]
    fn a_late_start_is_filled_exactly() {
        let tenth = SECOND / 10;
        assert_eq!(missing_bytes(0, tenth, Duration::from_millis(200), DESKTOP), tenth as u64);
        assert_eq!(missing_bytes(tenth as u64, tenth, Duration::from_millis(300), DESKTOP), 0); // a little late is normal later on
    }
}
