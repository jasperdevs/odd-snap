//! Plays the sound of a recording along with its pictures, which jump over cuts. As in `RecordingSound.cs`.

use crate::system::speaker as system;
use oddsnap_recording::player::MAX_DRIFT;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::Duration;

/// What `oddsnap_recording::sound::make_preview` writes: 44100 times a second, two channels with two bytes each.
pub const RATE: u32 = 44_100;
pub const BLOCK: u32 = 4;
/// Sixty milliseconds. No piece is larger.
pub const PIECE: usize = (RATE * BLOCK) as usize * 60 / 1000;
/// Half a second, so a window that is busy for a moment is not heard.
pub const PIECES: usize = 8;

/// What makes it heard. None of this waits.
pub trait Plays {
    /// Another piece can be written.
    fn has_room(&self) -> bool;
    fn write(&mut self, piece: &[u8]) -> bool;
    /// Silent at once. What was written is forgotten.
    fn reset(&mut self);
    /// How many bytes were heard since then. It can be a little ahead of the ear, but it never stands still for long.
    fn played(&self) -> u64;
}

/// The speakers that the system uses.
pub struct Speaker(system::Speaker);

impl Speaker {
    /// None without speakers, in tests, and when OddSnap was told to be silent.
    pub fn open() -> Option<Self> {
        if cfg!(test) || oddsnap_sounds::is_silent() {
            return None;
        }
        system::Speaker::open().map(Self)
    }
}

impl Plays for Speaker {
    fn has_room(&self) -> bool {
        self.0.has_room()
    }

    fn write(&mut self, piece: &[u8]) -> bool {
        self.0.write(piece)
    }

    fn reset(&mut self) {
        self.0.reset();
    }

    fn played(&self) -> u64 {
        self.0.played()
    }
}

/// The sound of one recording. It is read while it plays, so it can be long.
pub struct Sound<S = Speaker> {
    file: File,
    /// Where the sound itself is in the file.
    start: u64,
    length: u64,
    /// The place in the sound that was played first, and the one that is read next.
    from: u64,
    next: u64,
    is_playing: bool,
    speaker: S,
}

fn bytes(time: Duration) -> u64 {
    (time.as_secs_f64() * f64::from(RATE)) as u64 * u64::from(BLOCK)
}

/// Where the sound starts in the file, and how long it is.
fn find_data(file: &mut File) -> Option<(u64, u64)> {
    let mut head = [0; 12];
    file.read_exact(&mut head).ok()?;
    if &head[..4] != b"RIFF" || &head[8..] != b"WAVE" {
        return None;
    }
    loop {
        let mut part = [0; 8];
        file.read_exact(&mut part).ok()?;
        let length = u32::from_le_bytes([part[4], part[5], part[6], part[7]]);
        let at = file.stream_position().ok()?;
        if &part[..4] == b"data" {
            // A file that is cut off says more than there is.
            let rest = file.metadata().ok()?.len().saturating_sub(at);
            return Some((at, u64::from(length).min(rest) / u64::from(BLOCK) * u64::from(BLOCK)));
        }
        file.seek(SeekFrom::Current(i64::from(length + length % 2))).ok()?;
    }
}

impl<S: Plays> Sound<S> {
    pub fn open(path: &Path, speaker: impl FnOnce() -> Option<S>) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        let (start, length) = find_data(&mut file)?;
        Some(Self { file, start, length, from: 0, next: 0, is_playing: false, speaker: speaker()? })
    }

    /// Call it again and again while playing. False when it does not work.
    pub fn follow(&mut self, time: Duration, plays: bool) -> bool {
        if !plays {
            self.stop();
            return true;
        }
        let at = bytes(time);
        if at >= self.length {
            return true;
        }
        if !self.is_playing || (self.from + self.speaker.played()).abs_diff(at) > bytes(MAX_DRIFT) {
            self.speaker.reset();
            (self.from, self.next, self.is_playing) = (at, at, true);
        }
        self.fill()
    }

    fn fill(&mut self) -> bool {
        let mut piece = [0; PIECE];
        while self.next < self.length && self.speaker.has_room() {
            let piece = &mut piece[..(self.length - self.next).min(PIECE as u64) as usize];
            let is_read = self.file.seek(SeekFrom::Start(self.start + self.next)).and_then(|_| self.file.read_exact(piece)).is_ok();
            if !is_read || !self.speaker.write(piece) {
                return false;
            }
            self.next += piece.len() as u64;
        }
        true
    }

    pub fn stop(&mut self) {
        if std::mem::take(&mut self.is_playing) {
            self.speaker.reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Heard {
        written: Vec<u8>,
        pieces: usize,
        played: u64,
        resets: u32,
    }

    /// Nothing is heard.
    struct Fake(Rc<RefCell<Heard>>);

    impl Plays for Fake {
        fn has_room(&self) -> bool {
            self.0.borrow().pieces < PIECES
        }

        fn write(&mut self, piece: &[u8]) -> bool {
            let mut heard = self.0.borrow_mut();
            heard.written.extend(piece);
            heard.pieces += 1;
            true
        }

        fn reset(&mut self) {
            let resets = self.0.borrow().resets + 1;
            *self.0.borrow_mut() = Heard { resets, ..Heard::default() };
        }

        fn played(&self) -> u64 {
            self.0.borrow().played
        }
    }

    /// Three seconds in which each place has its own number, with something else before it.
    fn file(name: &str) -> std::path::PathBuf {
        let sound: Vec<u8> = (0..RATE * 3).flat_map(u32::to_le_bytes).collect();
        let mut file = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0".to_vec();
        file.extend([0; 16]);
        file.extend(b"LIST\x03\0\0\0abc\0data");
        file.extend((sound.len() as u32).to_le_bytes());
        file.extend(sound);
        let path = std::env::temp_dir().join(format!("oddsnap_sound_{name}_{}.wav", std::process::id()));
        std::fs::write(&path, file).unwrap();
        path
    }

    #[test]
    fn it_follows_the_picture() {
        let path = file("follows");
        let heard = Rc::new(RefCell::new(Heard::default()));
        let mut sound = Sound::open(&path, || Some(Fake(heard.clone()))).unwrap();
        let first = |heard: &Heard| u32::from_le_bytes(heard.written[..4].try_into().unwrap());
        let at = Duration::from_millis;
        assert!(sound.follow(at(1000), true));
        assert_eq!((first(&heard.borrow()), heard.borrow().pieces, heard.borrow().resets), (RATE, PIECES, 1));
        // Close enough.
        heard.borrow_mut().played = bytes(at(100));
        sound.follow(at(1200), true);
        assert_eq!(heard.borrow().resets, 1);
        // Too far away, so it starts there again.
        sound.follow(at(2000), true);
        assert_eq!((first(&heard.borrow()), heard.borrow().resets), (RATE * 2, 2));
        sound.follow(at(2000), false);
        sound.stop();
        assert_eq!((heard.borrow().pieces, heard.borrow().resets), (0, 3));
        // The last pieces are shorter, and after the end there is nothing.
        sound.follow(at(2900), true);
        assert_eq!(heard.borrow().written.len() as u64, bytes(at(100)));
        assert!(sound.follow(at(9000), true));
        drop(sound);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn without_speakers_or_a_file_there_is_no_sound() {
        let path = file("none");
        assert!(Sound::<Fake>::open(&path, || None).is_none());
        std::fs::write(&path, b"RIFF").unwrap();
        assert!(Sound::open(&path, || Some(Fake(Rc::default()))).is_none());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn tests_have_no_speakers() {
        assert!(Speaker::open().is_none());
    }
}
