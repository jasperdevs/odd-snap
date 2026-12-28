//! Plays the sound of a recording along with its pictures, which jump over cuts. As in `RecordingSound.cs`.

use oddsnap_recording::player::MAX_DRIFT;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::Duration;
#[cfg(windows)]
use windows_sys::Win32::Media::Audio::*;
#[cfg(windows)]
use windows_sys::Win32::Media::{MMTIME, TIME_BYTES};

/// What `oddsnap_recording::sound::make_preview` writes: 44100 times a second, two channels with two bytes each.
const RATE: u32 = 44_100;
const BLOCK: u32 = 4;
/// Sixty milliseconds.
const PIECE: usize = (RATE * BLOCK) as usize * 60 / 1000;
/// Half a second, so a window that is busy for a moment is not heard.
#[cfg(windows)]
const PIECES: usize = 8;

/// What makes it heard.
pub trait Speaker {
    /// Another piece can be written.
    fn has_room(&self) -> bool;
    fn write(&mut self, piece: &[u8]) -> bool;
    /// Silent at once. What was written is forgotten.
    fn reset(&mut self);
    /// How many bytes were heard since then.
    fn played(&self) -> u64;
}

pub struct Sound<S> {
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

impl<S: Speaker> Sound<S> {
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

#[cfg(windows)]
struct Piece {
    header: WAVEHDR,
    data: Vec<u8>,
}

/// The speakers that Windows uses.
#[cfg(not(windows))] pub struct WaveOut; #[cfg(not(windows))] impl WaveOut { pub fn open() -> Option<Self> { None } } #[cfg(not(windows))] impl Speaker for WaveOut { fn has_room(&self)->bool{false} fn write(&mut self,_:&[u8])->bool{false} fn reset(&mut self){} fn played(&self)->u64{0} }
#[cfg(windows)] pub struct WaveOut {
    out: HWAVEOUT,
    /// Windows knows where they are, so they never move.
    pieces: Box<[Piece]>,
}

#[cfg(windows)]
const HEADER: u32 = size_of::<WAVEHDR>() as u32;

#[cfg(windows)]
impl WaveOut {
    /// None without speakers.
    pub fn open() -> Option<Self> {
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: (BLOCK / 2) as u16,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * BLOCK,
            nBlockAlign: BLOCK as u16,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut out = std::ptr::null_mut();
        // SAFETY: Windows only reads the format, and gives back a handle.
        if unsafe { waveOutOpen(&mut out, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) } != 0 {
            return None;
        }
        let new = |_| Piece { header: WAVEHDR::default(), data: vec![0; PIECE] };
        let mut speakers = Self { out, pieces: (0..PIECES).map(new).collect() };
        for piece in &mut speakers.pieces {
            piece.header.lpData = piece.data.as_mut_ptr();
            piece.header.dwBufferLength = PIECE as u32;
            // SAFETY: the piece stays where it is until `drop` takes it back.
            if unsafe { waveOutPrepareHeader(out, &mut piece.header, HEADER) } != 0 {
                return None;
            }
        }
        Some(speakers)
    }

    fn free(&self) -> Option<usize> {
        // SAFETY: Windows changes this while it plays, so it is read anew each time.
        self.pieces.iter().position(|piece| unsafe { (&raw const piece.header.dwFlags).read_volatile() } & WHDR_INQUEUE == 0)
    }
}

#[cfg(windows)]
impl Speaker for WaveOut {
    fn has_room(&self) -> bool {
        self.free().is_some()
    }

    fn write(&mut self, sound: &[u8]) -> bool {
        let Some(piece) = self.free().map(|free| &mut self.pieces[free]) else { return false };
        piece.data[..sound.len()].copy_from_slice(sound);
        piece.header.dwBufferLength = sound.len() as u32;
        // SAFETY: it was prepared, and Windows is done with it.
        unsafe { waveOutWrite(self.out, &mut piece.header, HEADER) == 0 }
    }

    fn reset(&mut self) {
        // SAFETY: it is open.
        unsafe { waveOutReset(self.out) };
    }

    fn played(&self) -> u64 {
        let mut time = MMTIME { wType: TIME_BYTES, ..MMTIME::default() };
        // SAFETY: Windows gets the real size. It can answer in another way than it was asked.
        unsafe {
            waveOutGetPosition(self.out, &mut time, size_of::<MMTIME>() as u32);
            if time.wType == TIME_BYTES { time.u.cb.into() } else { 0 }
        }
    }
}

#[cfg(windows)]
impl Drop for WaveOut {
    fn drop(&mut self) {
        // SAFETY: after the reset Windows no longer uses the pieces.
        unsafe {
            waveOutReset(self.out);
            for piece in &mut self.pieces {
                waveOutUnprepareHeader(self.out, &mut piece.header, HEADER);
            }
            waveOutClose(self.out);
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

    impl Speaker for Fake {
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
}
