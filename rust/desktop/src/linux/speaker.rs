//! The sound of a recording through PulseAudio.

use super::pulse::{Direction, Format, Stream};
use crate::plain::sound_thread::{Slow, SoundThread};
use crate::speaker::{BLOCK, RATE};

/// The speakers that the user chose for everything.
pub type Speaker = SoundThread;

impl Slow for Stream {
    fn write(&mut self, part: &[u8]) -> Result<(), String> {
        Stream::write(self, part)
    }

    fn clear(&mut self) {
        Stream::clear(self);
    }

    fn drain(&mut self) {
        Stream::drain(self);
    }
}

impl Speaker {
    /// Connecting can take a while, so it is only known later whether there are any.
    pub fn open() -> Option<Self> {
        let format = Format { rate: RATE, channels: (BLOCK / 2) as u16 };
        Some(Self::start(move || Stream::open(Direction::Play, format, None), |problem| super::log("sound of a recording", problem)))
    }
}
