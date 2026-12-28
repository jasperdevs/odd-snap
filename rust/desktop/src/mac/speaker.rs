//! The sound of a recording through an audio queue.

use super::rules::pieces::Pieces;
use super::sounds::{format, Queue};
use crate::speaker::{Plays, BLOCK, PIECE, PIECES, RATE};
use objc2_audio_toolbox::*;
use std::ffi::c_void;
use std::ptr::{null, null_mut, NonNull};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The speakers that the user chose for everything.
pub struct Speaker {
    /// Goes first: macOS uses the rest until it is gone.
    queue: Queue,
    /// macOS frees them with the queue.
    buffers: Vec<AudioQueueBufferRef>,
    pieces: Box<Mutex<Pieces>>,
    is_running: bool,
}

fn lock(pieces: &Mutex<Pieces>) -> MutexGuard<'_, Pieces> {
    pieces.lock().unwrap_or_else(PoisonError::into_inner)
}

/// On a thread of macOS, or inside of a call that stops the queue.
unsafe extern "C-unwind" fn came_back(pieces: *mut c_void, _: AudioQueueRef, buffer: AudioQueueBufferRef) {
    // SAFETY: the pieces stay where they are until the queue is gone, and each buffer has its number.
    let (pieces, number) = unsafe { (&*pieces.cast::<Mutex<Pieces>>(), (*buffer).mUserData as usize) };
    lock(pieces).came_back(number);
}

impl Speaker {
    /// None without speakers.
    pub fn open() -> Option<Self> {
        let format = format(RATE, (BLOCK / 2) as u16);
        let pieces = Box::new(Mutex::new(Pieces::new(PIECES, 2 * PIECE)));
        let mut queue = null_mut();
        let to = (&raw const *pieces).cast_mut().cast();
        // SAFETY: macOS copies the format, and the pieces stay where they are until the queue is gone.
        if unsafe { AudioQueueNewOutput(NonNull::from(&format), Some(came_back), to, None, None, 0, NonNull::from(&mut queue)) } != 0 {
            return None;
        }
        let mut speaker = Self { queue: Queue(queue), buffers: Vec::new(), pieces, is_running: false };
        for number in 0..PIECES {
            let mut buffer: AudioQueueBufferRef = null_mut();
            // SAFETY: there is room for the answer, and the buffer is there when the call worked.
            unsafe {
                if AudioQueueAllocateBuffer(speaker.queue.0, PIECE as u32, NonNull::from(&mut buffer)) != 0 {
                    return None;
                }
                (*buffer).mUserData = number as *mut c_void;
            }
            speaker.buffers.push(buffer);
        }
        Some(speaker)
    }
}

impl Plays for Speaker {
    fn has_room(&self) -> bool {
        lock(&self.pieces).free().is_some()
    }

    fn write(&mut self, piece: &[u8]) -> bool {
        // Not held during the calls, because they can give buffers back.
        let number = {
            let mut pieces = lock(&self.pieces);
            let Some(number) = pieces.free() else { return false };
            pieces.give(number, piece.len());
            number
        };
        let buffer = self.buffers[number];
        // SAFETY: macOS is done with the buffer, and no piece is larger than it.
        unsafe {
            piece.as_ptr().copy_to_nonoverlapping((*buffer).mAudioData.as_ptr().cast(), piece.len().min(PIECE));
            (*buffer).mAudioDataByteSize = piece.len().min(PIECE) as u32;
            if AudioQueueEnqueueBuffer(self.queue.0, buffer, 0, null()) != 0 {
                return false;
            }
            self.is_running = self.is_running || AudioQueueStart(self.queue.0, null()) == 0;
        }
        self.is_running
    }

    fn reset(&mut self) {
        lock(&self.pieces).reset();
        if std::mem::take(&mut self.is_running) {
            // SAFETY: the queue is there. It gives all buffers back.
            unsafe { AudioQueueStop(self.queue.0, true) };
        }
    }

    fn played(&self) -> u64 {
        lock(&self.pieces).played()
    }
}
