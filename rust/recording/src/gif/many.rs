//! Makes the pictures of a GIF on several threads, while they are still recorded or read, and writes them in their order.

use super::picture::Painter;
use crate::Size;
use std::collections::{HashMap, VecDeque};
use std::io::{Error, Result, Write};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// How long the start of a GIF is that `Many` writes.
pub const HEADER: u64 = 32;
/// All pictures that wait or are worked on take at most about this much memory.
const MEMORY: usize = 200 << 20;

/// A picture that gives its memory back when nobody needs it any more.
struct Picture {
    pixels: Vec<u32>,
    shared: Arc<Shared>,
}

impl Drop for Picture {
    fn drop(&mut self) {
        let mut state = self.shared.state.lock().unwrap();
        state.free.push(std::mem::take(&mut self.pixels));
        drop(state);
        self.shared.changed.notify_all();
    }
}

struct Job {
    number: usize,
    picture: Arc<Picture>,
    before: Option<Arc<Picture>>,
    delay: u16,
}

#[derive(Default)]
struct State {
    jobs: VecDeque<Job>,
    free: Vec<Vec<u32>>,
    is_over: bool,
}

struct Written {
    next: usize,
    /// Those that were ready before an older one.
    ready: HashMap<usize, Vec<u8>>,
    output: Box<dyn Write + Send>,
    /// Where each picture starts, and where the next one will.
    places: Vec<u64>,
    end: u64,
    failure: Option<Error>,
}

struct Shared {
    size: Size,
    state: Mutex<State>,
    changed: Condvar,
    written: Mutex<Written>,
}

pub struct Many {
    shared: Arc<Shared>,
    last: Option<Arc<Picture>>,
    added: usize,
    threads: Vec<JoinHandle<()>>,
}

/// What was written.
pub struct Places {
    /// Where each picture starts, and where the last one ends.
    pub all: Vec<u64>,
    pub failure: Option<Error>,
}

impl Many {
    /// The start of a GIF. Every picture has its own colors, and it repeats forever.
    pub fn header(size: Size) -> Result<Vec<u8>> {
        let side = |side: i32| u16::try_from(side).map_err(|_| Error::other("A GIF can't be larger than 65535 pixels."));
        let mut header = b"GIF89a".to_vec();
        header.extend(side(size.w)?.to_le_bytes());
        header.extend(side(size.h)?.to_le_bytes());
        header.extend([0x70, 0, 0]);
        header.extend(b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\x00\x00\x00");
        Ok(header)
    }

    /// `live` leaves half of the processor to what is recorded.
    pub fn new(size: Size, live: bool, mut output: Box<dyn Write + Send>) -> Result<Self> {
        let header = Self::header(size)?;
        output.write_all(&header)?;
        let cores = std::thread::available_parallelism().map_or(2, |cores| cores.get());
        let pictures = (MEMORY / (size.pixels() * 4)).clamp(4, 24);
        let count = (if live { cores / 2 } else { cores }).clamp(1, pictures - 2);
        let free = vec![Vec::new(); pictures];
        debug_assert_eq!(header.len() as u64, HEADER);
        let shared = Arc::new(Shared {
            size,
            state: Mutex::new(State { free, ..State::default() }),
            changed: Condvar::new(),
            written: Mutex::new(Written { next: 0, ready: HashMap::new(), output, places: Vec::new(), end: HEADER, failure: None }),
        });
        let mut many = Self { shared, last: None, added: 0, threads: Vec::new() };
        for _ in 0..count {
            let shared = many.shared.clone();
            many.threads.push(std::thread::Builder::new().name("GifPainter".into()).spawn(move || shared.work())?);
        }
        Ok(many)
    }

    /// Memory for the next picture. None when nothing is free for as long as this.
    pub fn buffer(&self, patience: Duration) -> Option<Vec<u32>> {
        let state = self.shared.state.lock().unwrap();
        let mut state = self.shared.changed.wait_timeout_while(state, patience, |state| state.free.is_empty()).unwrap().0;
        let mut pixels = state.free.pop()?;
        drop(state);
        pixels.resize(self.shared.size.pixels(), 0);
        Some(pixels)
    }

    /// A picture that is not wanted after all.
    pub fn give_back(&self, pixels: Vec<u32>) {
        self.shared.state.lock().unwrap().free.push(pixels);
        self.shared.changed.notify_all();
    }

    /// `is_whole` for one that a GIF can start with. False when writing has failed.
    pub fn add(&mut self, pixels: Vec<u32>, delay: u16, is_whole: bool) -> bool {
        let picture = Arc::new(Picture { pixels, shared: self.shared.clone() });
        let before = self.last.replace(picture.clone()).filter(|_| !is_whole);
        let job = Job { number: self.added, picture, before, delay };
        self.added += 1;
        self.shared.state.lock().unwrap().jobs.push_back(job);
        self.shared.changed.notify_all();
        self.shared.written.lock().unwrap().failure.is_none()
    }

    pub fn added(&self) -> usize {
        self.added
    }

    /// Waits until everything is written.
    pub fn finish(mut self) -> Places {
        self.end();
        let mut written = self.shared.written.lock().unwrap();
        let failure = written.failure.take().or_else(|| written.output.flush().err());
        let mut all = std::mem::take(&mut written.places);
        all.push(written.end);
        // Closes the file.
        written.output = Box::new(std::io::sink());
        Places { all, failure }
    }

    fn end(&mut self) {
        self.last = None;
        self.shared.state.lock().unwrap().is_over = true;
        self.shared.changed.notify_all();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

impl Drop for Many {
    /// What nobody will read is not made any more.
    fn drop(&mut self) {
        let jobs = std::mem::take(&mut self.shared.state.lock().unwrap().jobs);
        drop(jobs);
        self.end();
    }
}

impl Shared {
    fn work(&self) {
        let mut painter = Painter::default();
        loop {
            let state = self.state.lock().unwrap();
            let mut state = self.changed.wait_while(state, |state| state.jobs.is_empty() && !state.is_over).unwrap();
            let Some(Job { number, picture, before, delay }) = state.jobs.pop_front() else { return };
            drop(state);
            let made = painter.paint(&picture.pixels, before.as_ref().map(|before| &before.pixels[..]), self.size, delay);
            drop((picture, before));
            self.written.lock().unwrap().add(number, made);
        }
    }
}

impl Written {
    fn add(&mut self, number: usize, made: Vec<u8>) {
        self.ready.insert(number, made);
        while let Some(made) = self.ready.remove(&self.next) {
            self.next += 1;
            if self.failure.is_some() {
                continue;
            }
            match self.output.write_all(&made) {
                Ok(()) => {
                    self.places.push(self.end);
                    self.end += made.len() as u64;
                }
                Err(error) => self.failure = Some(error),
            }
        }
    }
}
