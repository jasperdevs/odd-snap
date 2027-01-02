//! The sound of a recording through waveOut.

use crate::speaker::{Plays, BLOCK, PIECE, PIECES, RATE};
use windows_sys::Win32::Media::Audio::*;
use windows_sys::Win32::Media::{MMTIME, TIME_BYTES};

struct Piece {
    header: WAVEHDR,
    data: Vec<u8>,
}

/// The speakers that Windows uses.
pub struct Speaker {
    out: HWAVEOUT,
    /// Windows knows where they are, so they never move.
    pieces: Box<[Piece]>,
}

const HEADER: u32 = size_of::<WAVEHDR>() as u32;

impl Speaker {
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

impl Plays for Speaker {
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

impl Drop for Speaker {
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
