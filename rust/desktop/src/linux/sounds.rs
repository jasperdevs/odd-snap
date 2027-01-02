//! Plays the sounds of OddSnap.

use super::own_folder;
use super::pulse::{Direction, Format, Stream};
use oddsnap_recording::ffmpeg::{Args, Finder};
use oddsnap_sounds::{is_silent, sound::RATE, Error, Result, Sound, System};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

pub struct SystemSounds;

impl System for SystemSounds {
    fn play(&self, sound: &Sound, enough: &dyn Fn(Duration) -> bool) -> Result<()> {
        if cfg!(test) || is_silent() || sound.samples.is_empty() {
            return Ok(());
        }
        let mut stream = Stream::open(Direction::Play, Format { rate: sound.rate, channels: sound.channels }, None).map_err(Error::new)?;
        let each = (sound.rate as usize / 50).max(1) * usize::from(sound.channels);
        let mut written = Duration::ZERO;
        for piece in sound.samples.chunks(each) {
            if enough(written.saturating_sub(stream.delay())) {
                stream.clear();
                return Ok(());
            }
            let bytes: Vec<u8> = piece.iter().flat_map(|sample| sample.to_le_bytes()).collect();
            stream.write(&bytes).map_err(Error::new)?;
            written += Duration::from_secs_f64(piece.len() as f64 / f64::from(sound.rate) / f64::from(sound.channels));
        }
        // What is left is short, but still long enough to want an end of it.
        loop {
            let left = stream.delay();
            if enough(written.saturating_sub(left)) {
                stream.clear();
                return Ok(());
            }
            if left < Duration::from_millis(40) {
                break;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        stream.drain();
        Ok(())
    }

    fn read(&self, path: &Path, longest: Duration) -> Result<Sound> {
        const NOTHING: &str = "The audio file has no sound.";
        let samples_at_most = longest.as_secs_f64() * f64::from(RATE);
        let Some(ffmpeg) = Finder::new(vec![own_folder()]).find() else {
            let is_wave = path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("wav"));
            if !is_wave {
                return Err(Error::new("This audio file needs FFmpeg to be read."));
            }
            let bytes = std::fs::read(path).map_err(|error| Error::new(error.to_string()))?;
            // FFmpeg knows the other kinds of it.
            let mut sound = Sound::from_wav(&bytes).map_err(|_| Error::new("This audio file needs FFmpeg to be read."))?;
            let most = longest.as_secs_f64() * f64::from(sound.rate) * f64::from(sound.channels);
            sound.samples.truncate(most as usize);
            return if sound.samples.is_empty() { Err(Error::new(NOTHING)) } else { Ok(sound) };
        };
        let arguments = Args::new("-hide_banner -loglevel error -nostdin -y -i").one(path).words("-t").one(longest.as_secs_f64().to_string());
        let arguments = arguments.words(&format!("-vn -ar {RATE} -ac 2 -f s16le -c:a pcm_s16le pipe:1"));
        let made = Command::new(ffmpeg).args(arguments.0).stdin(Stdio::null()).output().map_err(|error| Error::new(error.to_string()))?;
        if !made.status.success() {
            return Err(Error::new(String::from_utf8_lossy(&made.stderr).trim()));
        }
        let mut samples: Vec<i16> = made.stdout.chunks_exact(2).map(|two| i16::from_le_bytes([two[0], two[1]])).collect();
        samples.truncate(samples_at_most as usize * 2);
        if samples.is_empty() {
            return Err(Error::new(NOTHING));
        }
        Ok(Sound { rate: RATE, channels: 2, samples })
    }
}
