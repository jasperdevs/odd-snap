//! Records GIFs. The pictures wait on the disk until the end, because the colors are chosen for all of them together.

use crate::clock::{Clock, Pause};
use crate::ffmpeg::{self, number, Args, Running, Said};
use crate::source::OpenFrames;
use crate::{delete, is_filled, trim, unique, Error, Event, Report, Result, Size};
use oddsnap_core::image::Image;
use std::collections::HashMap;
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

/// They are huge long before that.
pub const LONGEST: Duration = Duration::from_secs(60 * 60);
const FOLDER: &str = "oddsnap_gif_";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const BITMAP_HEADER: usize = 54;

#[derive(Clone, Debug)]
pub struct GifOptions {
    pub size: Size,
    /// From 5 to 30.
    pub fps: i32,
    pub longest: Duration,
    pub warm_up: Duration,
    /// Seconds to leave out at the start and end.
    pub trim: (f64, f64),
}

struct Shared {
    options: GifOptions,
    clock: Arc<dyn Clock>,
    pause: Pause,
    created: Duration,
    stop: AtomicBool,
    ended_early: AtomicBool,
    recorded: Mutex<Duration>,
    first: Mutex<Option<Image>>,
    failure: Mutex<Option<Error>>,
    written: AtomicU32,
    report: Report,
}

pub struct GifRecorder {
    shared: Arc<Shared>,
    /// Without it, OddSnap makes the GIF itself.
    ffmpeg: Option<PathBuf>,
    folder: PathBuf,
    /// When nothing could be made of them, and there is no other place for them.
    keeps_folder: bool,
    capturing: Option<JoinHandle<()>>,
    writing: Option<JoinHandle<()>>,
}

impl GifRecorder {
    pub fn start(ffmpeg: Option<PathBuf>, mut options: GifOptions, open: OpenFrames, clock: Arc<dyn Clock>, report: Report) -> Result<Self> {
        if options.size.is_empty() {
            return Err(Error::new("There is nothing to record."));
        }
        options.fps = options.fps.clamp(5, 30);
        let folder = std::env::temp_dir().join(format!("{FOLDER}{}", unique()));
        std::fs::create_dir(&folder)?;
        let (send, receive) = mpsc::sync_channel(waiting(options.size));
        let shared = Arc::new(Shared {
            pause: Pause::new(clock.clone()),
            created: clock.now(),
            stop: AtomicBool::new(false),
            ended_early: AtomicBool::new(false),
            recorded: Mutex::new(Duration::ZERO),
            first: Mutex::new(None),
            failure: Mutex::new(None),
            written: AtomicU32::new(0),
            options,
            clock,
            report,
        });
        let mut recorder = Self { shared: shared.clone(), ffmpeg: ffmpeg.clone(), folder: folder.clone(), keeps_folder: false, capturing: None, writing: None };
        recorder.capturing = Some(std::thread::Builder::new().name("GifCapture".into()).spawn(move || shared.capture(open, send))?);
        let shared = recorder.shared.clone();
        recorder.writing = Some(std::thread::Builder::new().name("GifWriter".into()).spawn(move || {
            let result = match ffmpeg {
                Some(ffmpeg) => shared.write_video(&ffmpeg, &folder.join("frames.mkv"), receive),
                None => shared.write_pictures(&folder, receive),
            };
            if let Err(error) = result {
                // Usually a full disk. The recording stops, and what was written so far becomes the GIF.
                (shared.report)(Event::Log("gif.frame-write", &error.to_string()));
                shared.ended_early.store(true, Ordering::Relaxed);
                shared.stop.store(true, Ordering::Relaxed);
            }
        })?);
        Ok(recorder)
    }

    pub fn is_recording(&self) -> bool {
        self.capturing.as_ref().is_some_and(|thread| !thread.is_finished())
    }

    pub fn is_paused(&self) -> bool {
        self.shared.pause.is_paused()
    }

    pub fn set_paused(&self, paused: bool) {
        self.shared.pause.set(paused);
    }

    pub fn elapsed(&self) -> Duration {
        self.shared.pause.active(self.shared.created)
    }

    fn stop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        for thread in [self.capturing.take(), self.writing.take()].into_iter().flatten() {
            let _ = thread.join();
        }
    }

    /// The first picture is small, and only there when it is still in the GIF. Also whether it ended early.
    pub fn finish(mut self, path: &Path) -> Result<(Option<Image>, bool)> {
        self.stop();
        let written = self.shared.written.load(Ordering::Relaxed);
        if written == 0 {
            let failure = self.shared.failure.lock().unwrap().take();
            return Err(failure.unwrap_or_else(|| Error::new("No frames captured.")));
        }
        let options = &self.shared.options;
        let fps = playback_fps(written, *self.shared.recorded.lock().unwrap(), options.fps);
        let (mut from, mut count) = (0, written);
        let whole = Duration::from_secs_f64(f64::from(written) / fps);
        if let Some((start, length)) = trim::automatic(whole, options.trim.0, options.trim.1) {
            let frames = |time: Duration| (time.as_secs_f64() * fps).round_ties_even() as u32;
            from = frames(start).min(written - 1);
            count = frames(length).clamp(1, written - from);
        }
        let result = path.parent().map_or(Ok(()), |folder| std::fs::create_dir_all(folder).map_err(Error::from)).and_then(|()| match &self.ffmpeg {
            Some(ffmpeg) => self.make_with(ffmpeg, path, from, count, fps),
            None => self.make_alone(path, from, count, fps),
        });
        if let Err(error) = result {
            delete(path, "failed GIF", &self.shared.report);
            if let Some(kept) = keep_frames(&self.folder.join("frames.mkv"), path) {
                return Err(Error::new(format!("GIF encoding failed. What was recorded is in {}. {error}", kept.display())));
            }
            self.keeps_folder = true;
            return Err(Error::new(format!("GIF encoding failed. What was recorded is in {} for a day. {error}", self.folder.display())));
        }
        let first = self.shared.first.lock().unwrap().take().filter(|_| from == 0);
        Ok((first, self.shared.ended_early.load(Ordering::Relaxed)))
    }

    /// Two passes: the colors that fit this recording best, then the GIF with them.
    fn make_with(&self, ffmpeg: &Path, path: &Path, from: u32, count: u32, fps: f64) -> Result<()> {
        let palette = self.folder.join("palette.png");
        let input = Args::new("-y -r").one(number(fps, 3)).words("-i").one(self.folder.join("frames.mkv"));
        let kept = format!("trim=start_frame={from}:end_frame={},setpts=PTS-STARTPTS", from + count);
        let first = input.clone().words("-vf").one(format!("{kept},palettegen=stats_mode=diff")).one(&palette);
        let second = input
            .words("-i")
            .one(&palette)
            .words("-lavfi")
            .one(format!("[0:v]{kept}[v];[v][1:v]paletteuse=dither=sierra2_4a:diff_mode=rectangle"))
            .one(path);
        for (args, made) in [(first, palette.as_path()), (second, path)] {
            let result = ffmpeg::run(ffmpeg, &args, None)?;
            if !result.is_good() || !is_filled(made) {
                return Err(Error::new(format!("FFmpeg failed (exit code {}). {}", result.code, result.said)));
            }
        }
        Ok(())
    }

    fn make_alone(&self, path: &Path, from: u32, count: u32, fps: f64) -> Result<()> {
        let size = self.shared.options.size;
        let too_large = || Error::new("A GIF can't be larger than 65535 pixels.");
        let (w, h) = (u16::try_from(size.w).map_err(|_| too_large())?, u16::try_from(size.h).map_err(|_| too_large())?);
        let mut gif = GifWriter::new(BufWriter::new(std::fs::File::create(path)?), w, h)?;
        let mut pixels = vec![0; size.pixels()];
        for i in 0..count {
            let mut file = std::fs::File::open(self.folder.join(frame_name(from + i)))?;
            file.read_exact(&mut [0; BITMAP_HEADER])?;
            file.read_exact(crate::bytes_mut(&mut pixels))?;
            gif.add(&pixels, frame_delay(i, fps))?;
        }
        Ok(gif.finish()?)
    }

    /// Stops without a file.
    pub fn discard(self) {}
}

/// As a video beside the GIF that could not be made, usually because the disk is full. On the same disk that takes no room.
fn keep_frames(frames: &Path, path: &Path) -> Option<PathBuf> {
    if !is_filled(frames) {
        return None;
    }
    let name = path.file_stem()?.to_string_lossy();
    let kept = oddsnap_core::file_name::available(path.parent()?, &name, "mkv");
    let copy = |_| {
        std::fs::copy(frames, &kept).map(drop).inspect_err(|_| {
            let _ = std::fs::remove_file(&kept);
        })
    };
    std::fs::rename(frames, &kept).or_else(copy).ok()?;
    Some(kept)
}

impl Drop for GifRecorder {
    fn drop(&mut self) {
        self.stop();
        if !self.keeps_folder {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }
}

impl Shared {
    fn capture(&self, open: OpenFrames, send: mpsc::SyncSender<Vec<u32>>) {
        let mut frames = match open() {
            Ok(frames) => frames,
            Err(error) => {
                *self.failure.lock().unwrap() = Some(error);
                return;
            }
        };
        let GifOptions { size, fps, longest, .. } = self.options;
        self.clock.sleep(self.options.warm_up);
        let start = self.pause.start();
        let mut slot = 1;
        loop {
            self.pause.wait(&self.stop, &mut || frames.keep_up());
            // Who stops at once still gets the one picture, also when the computer had no time for it until now.
            let stops = self.stop.load(Ordering::Relaxed);
            if stops && self.first.lock().unwrap().is_some() || self.pause.active(self.created) >= longest {
                break;
            }
            let mut pixels = vec![0; size.pixels()];
            if frames.take(&mut pixels).is_ok() {
                let mut first = self.first.lock().unwrap();
                if first.is_none() {
                    *first = Some(crate::smaller(&pixels, size, 640));
                }
                drop(first);
                self.hand_over(&send, pixels);
            }
            if stops {
                break;
            }
            // On a fixed clock, so short delays do not add up. Missed slots are skipped.
            let elapsed = self.pause.active(start).as_secs_f64();
            slot = slot.max((elapsed * f64::from(fps)) as i64);
            let due = start + self.pause.total() + Duration::from_secs_f64(slot as f64 / f64::from(fps));
            while !self.stop.load(Ordering::Relaxed) {
                let left = due.saturating_sub(self.clock.now());
                if left.is_zero() {
                    break;
                }
                self.clock.sleep(left.min(Duration::from_millis(20)));
            }
            slot += 1;
        }
        *self.recorded.lock().unwrap() = self.pause.active(start);
    }

    /// A disk that is behind for longer than this loses the picture.
    fn hand_over(&self, send: &mpsc::SyncSender<Vec<u32>>, mut pixels: Vec<u32>) {
        let start = std::time::Instant::now();
        while let Err(mpsc::TrySendError::Full(back)) = send.try_send(pixels) {
            if start.elapsed() > Duration::from_millis(100) || self.stop.load(Ordering::Relaxed) {
                return;
            }
            pixels = back;
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Uncompressed they take gigabytes a minute. Most of the screen stays the same, so without loss this is a small
    /// part of that.
    fn write_video(&self, ffmpeg: &Path, path: &Path, frames: mpsc::Receiver<Vec<u32>>) -> Result<()> {
        let args = keep_arguments(self.options.size, self.options.fps, path);
        let mut process =
            Running::new(ffmpeg::command(ffmpeg).args(args.0).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn()?);
        let mut said = process.0.stderr.take().map(Said::listen).unwrap_or_default();
        let mut input = process.0.stdin.take().ok_or_else(|| Error::new("FFmpeg did not start."))?;
        for pixels in frames {
            if let Err(error) = input.write_all(crate::bytes(&pixels)) {
                process.wait_for_exit();
                return Err(Error::new(format!("{error} {}", said.now())));
            }
            self.written.fetch_add(1, Ordering::Relaxed);
        }
        drop(input);
        if !process.wait_for_exit() {
            return Err(Error::new("FFmpeg stopped responding while keeping the frames."));
        }
        match process.code() {
            0 => Ok(()),
            code => Err(Error::new(format!("FFmpeg could not keep the frames (exit code {code}). {}", said.finish()))),
        }
    }

    fn write_pictures(&self, folder: &Path, frames: mpsc::Receiver<Vec<u32>>) -> Result<()> {
        let header = bitmap_header(self.options.size);
        for (i, pixels) in (0..).zip(frames) {
            let mut file = std::fs::File::create(folder.join(frame_name(i)))?;
            file.write_all(&header)?;
            file.write_all(crate::bytes(&pixels))?;
            self.written.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    }
}

/// Written twice in a second, so that what is there can be used when the disk gets full.
fn keep_arguments(size: Size, fps: i32, path: &Path) -> Args {
    Args::new(&format!(
        "-y -f rawvideo -pix_fmt bgra -s {}x{} -framerate {fps} -i pipe:0 -c:v libx264rgb -preset ultrafast -qp 0 -pix_fmt bgr24 -cluster_time_limit 500 -flush_packets 1",
        size.w, size.h
    ))
    .one(path)
}

fn frame_name(index: u32) -> String {
    format!("frame_{index:06}.bmp")
}

fn bitmap_header(size: Size) -> Vec<u8> {
    let bytes = size.pixels() as u32 * 4;
    let mut header = Vec::with_capacity(BITMAP_HEADER);
    header.extend(b"BM");
    for number in [BITMAP_HEADER as u32 + bytes, 0, BITMAP_HEADER as u32, 40, size.w as u32, (-size.h) as u32, 1 | 32 << 16, 0, bytes, 0, 0, 0, 0] {
        header.extend(number.to_le_bytes());
    }
    header
}

/// Enough to get over a short delay of the disk, but a large screen must not take hundreds of megabytes for it.
fn waiting(size: Size) -> usize {
    (96 * 1024 * 1024 / (size.pixels() * 4).max(1)).clamp(3, 12)
}

/// The rate pictures really arrived at. A busy computer takes fewer than it should, and playing those at the usual rate
/// would speed the recording up.
fn playback_fps(frames: u32, recorded: Duration, wanted: i32) -> f64 {
    let wanted = f64::from(wanted);
    if frames < 2 || recorded.is_zero() { wanted } else { (f64::from(frames) / recorded.as_secs_f64()).clamp(0.1, wanted) }
}

/// In hundredths of a second, which is all a GIF knows, so the rounding is spread over the pictures.
fn frame_delay(index: u32, fps: f64) -> u16 {
    let at = |frame: u32| (f64::from(frame) * 100.0 / fps).round_ties_even();
    (at(index + 1) - at(index)) as u16
}

/// Frees the space of recordings that were cut off by a crash or a power cut.
pub fn delete_abandoned() {
    delete_abandoned_in(&std::env::temp_dir());
}

fn delete_abandoned_in(folder: &Path) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let is_ours = entry.file_name().to_string_lossy().starts_with(FOLDER) && entry.file_type().is_ok_and(|kind| kind.is_dir());
        if is_ours && is_abandoned(&entry.path()) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Another OddSnap, such as a portable one, may be recording right now.
fn is_abandoned(folder: &Path) -> bool {
    let changed = |path: &Path| std::fs::metadata(path).and_then(|file| file.modified()).ok();
    let Ok(files) = std::fs::read_dir(folder) else { return false };
    let newest = files.flatten().filter_map(|file| changed(&file.path())).chain(changed(folder)).max();
    newest.is_some_and(|newest| SystemTime::now().duration_since(newest).is_ok_and(|age| age > DAY))
}

/// Writes a GIF without FFmpeg. Every picture gets the 256 colors that suit it best.
pub struct GifWriter<W> {
    output: W,
    size: [u8; 4],
}

impl<W: Write> GifWriter<W> {
    pub fn new(mut output: W, width: u16, height: u16) -> std::io::Result<Self> {
        let size = (u32::from(width) | u32::from(height) << 16).to_le_bytes();
        output.write_all(b"GIF89a")?;
        output.write_all(&size)?;
        output.write_all(&[0x70, 0, 0])?; // every picture has its own colors
        output.write_all(b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\x00\x00\x00")?; // repeats forever
        Ok(Self { output, size })
    }

    /// `delay` is in hundredths of a second.
    pub fn add(&mut self, pixels: &[u32], delay: u16) -> std::io::Result<()> {
        let (palette, map) = choose_colors(pixels);
        self.output.write_all(&[0x21, 0xF9, 4, 4])?;
        self.output.write_all(&delay.max(2).to_le_bytes())?;
        self.output.write_all(&[0, 0, 0x2C, 0, 0, 0, 0])?;
        self.output.write_all(&self.size)?;
        self.output.write_all(&[0x87])?;
        self.output.write_all(&palette)?;
        self.output.write_all(&[8])?;
        for block in compress(pixels.iter().map(|pixel| map[shorten(*pixel)])).chunks(255) {
            self.output.write_all(&[block.len() as u8])?;
            self.output.write_all(block)?;
        }
        self.output.write_all(&[0])
    }

    pub fn finish(mut self) -> std::io::Result<()> {
        self.output.write_all(&[0x3B])?;
        self.output.flush()
    }
}

/// With 5 bits for each of red, green and blue.
fn shorten(pixel: u32) -> usize {
    (pixel >> 9 & 0x7C00 | pixel >> 6 & 0x3E0 | pixel >> 3 & 0x1F) as usize
}

fn channel(color: usize, channel: usize) -> usize {
    color >> (10 - channel * 5) & 31
}

struct Group {
    colors: Vec<usize>,
    /// Where they differ most, and by how much.
    widest: (usize, usize),
    pixels: u64,
}

impl Group {
    fn new(colors: Vec<usize>, counts: &[u64]) -> Self {
        let range = |i: usize| {
            let all = colors.iter().map(|color| channel(*color, i));
            all.clone().max().unwrap_or(0) - all.min().unwrap_or(0)
        };
        let mut widest = (0, range(0));
        for i in 1..3 {
            if range(i) > widest.1 {
                widest = (i, range(i));
            }
        }
        let pixels = colors.iter().map(|color| counts[*color]).sum();
        Self { colors, widest, pixels }
    }

    fn weight(&self) -> f64 {
        if self.colors.len() > 1 { self.widest.1 as f64 * (self.pixels as f64).sqrt() } else { 0.0 }
    }
}

/// Splits the colors again and again where they differ most, until there are 256 groups.
fn choose_colors(pixels: &[u32]) -> (Vec<u8>, Vec<u8>) {
    let mut counts = vec![0u64; 1 << 15];
    for pixel in pixels {
        counts[shorten(*pixel)] += 1;
    }
    let mut groups = vec![Group::new((0..counts.len()).filter(|color| counts[*color] > 0).collect(), &counts)];
    while groups.len() < 256 {
        let mut next = 0;
        for i in 1..groups.len() {
            if groups[i].weight() > groups[next].weight() {
                next = i;
            }
        }
        if groups[next].weight() <= 0.0 {
            break;
        }
        let group = &mut groups[next];
        let mut colors = std::mem::take(&mut group.colors);
        colors.sort_by_key(|color| channel(*color, group.widest.0));
        let (half, mut seen, mut cut) = (group.pixels / 2, 0, 0);
        while cut < colors.len() - 2 {
            seen += counts[colors[cut]];
            if seen >= half {
                break;
            }
            cut += 1;
        }
        let rest = colors.split_off(cut + 1);
        groups[next] = Group::new(colors, &counts);
        groups.push(Group::new(rest, &counts));
    }
    let (mut palette, mut map) = (vec![0; 768], vec![0; counts.len()]);
    for (i, group) in groups.iter().enumerate() {
        for part in 0..3 {
            let sum: u64 = group.colors.iter().map(|color| counts[*color] * (channel(*color, part) * 255 / 31) as u64).sum();
            palette[i * 3 + part] = (sum / group.pixels.max(1)) as u8;
        }
        for color in &group.colors {
            map[*color] = i as u8;
        }
    }
    (palette, map)
}

/// The LZW of GIF, for 256 colors.
fn compress(mut indexes: impl Iterator<Item = u8>) -> Vec<u8> {
    const CLEAR: u32 = 256;
    let (mut output, mut held, mut bits) = (Vec::new(), 0u32, 0);
    let mut emit = |code: u32, size: u32| {
        held |= code << bits;
        bits += size;
        while bits >= 8 {
            output.push(held as u8);
            held >>= 8;
            bits -= 8;
        }
    };
    let (mut known, mut size, mut next) = (HashMap::with_capacity(4096), 9, 258);
    emit(CLEAR, size);
    if let Some(first) = indexes.next() {
        let mut current = u32::from(first);
        for index in indexes {
            let pair = current << 8 | u32::from(index);
            if let Some(code) = known.get(&pair) {
                current = *code;
                continue;
            }
            emit(current, size);
            if next < 4096 {
                known.insert(pair, next);
                next += 1;
                if next > 1 << size && size < 12 {
                    size += 1;
                }
            } else {
                emit(CLEAR, size);
                known.clear();
                (size, next) = (9, 258);
            }
            current = u32::from(index);
        }
        emit(current, size);
        // The reader has one more entry by now, which can make its codes longer.
        if next < 4096 && next + 1 > 1 << size && size < 12 {
            size += 1;
        }
    }
    emit(CLEAR + 1, size);
    emit(0, 7); // pushes out what is left
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_plays_at_the_captured_rate() {
        // Slower than asked; the first frame must not push it above that; and too little to tell.
        for (frames, seconds, expected) in [(49, 3.75, 13.067), (61, 4.0, 15.0), (1, 0.01, 15.0), (0, 0.0, 15.0)] {
            assert!((playback_fps(frames, Duration::from_secs_f64(seconds), 15) - expected).abs() < 0.005);
        }
    }

    #[test]
    fn delays_add_up_to_the_recorded_time() {
        for fps in [15.0, 13.067, 30.0] {
            let total: f64 = (0..150).map(|i| f64::from(frame_delay(i, fps))).sum();
            assert!((total - 15_000.0 / fps).abs() <= 1.0);
        }
    }

    #[test]
    fn waiting_pictures_do_not_fill_the_memory() {
        for (w, h, count) in [(1920, 1080, 12), (3840, 2160, 3), (7680, 4320, 3), (200, 100, 12)] {
            assert_eq!(waiting(Size::new(w, h)), count);
        }
    }

    #[test]
    fn what_was_recorded_stays_when_no_gif_can_be_made() {
        let folder = crate::Folder::new("oddsnap_test_").unwrap();
        let [frames, gif, taken] = ["frames.mkv", "walk.gif", "walk.mkv"].map(|name| folder.0.join(name));
        assert_eq!(keep_frames(&frames, &gif), None);
        std::fs::write(&frames, "").unwrap();
        assert_eq!(keep_frames(&frames, &gif), None);
        std::fs::write(&frames, "recorded").unwrap();
        std::fs::write(&taken, "another").unwrap();
        let kept = keep_frames(&frames, &gif).unwrap();
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "recorded");
        assert_eq!(std::fs::read_to_string(&taken).unwrap(), "another");
        assert!(!frames.exists());
    }

    #[test]
    fn only_pictures_of_an_old_recording_are_abandoned() {
        let folder = crate::Folder::new("oddsnap_test_").unwrap();
        let (old, new, other) = (folder.0.join("oddsnap_gif_1"), folder.0.join("oddsnap_gif_2"), folder.0.join("other"));
        for path in [&old, &new, &other] {
            std::fs::create_dir(path).unwrap();
            std::fs::write(path.join("frames.mkv"), "").unwrap();
        }
        assert!(!is_abandoned(&old));
        let long_ago = SystemTime::now() - DAY * 2;
        for path in [&old, &other] {
            std::fs::File::options().write(true).open(path.join("frames.mkv")).unwrap().set_modified(long_ago).unwrap();
            set_folder_time(path, long_ago);
        }
        assert!(is_abandoned(&old));
        delete_abandoned_in(&folder.0);
        assert_eq!([&old, &new, &other].map(|path| path.exists()), [false, true, true]);
    }

    fn set_folder_time(path: &Path, time: SystemTime) {
        let mut options = std::fs::File::options();
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::custom_flags(options.write(true), 0x0200_0000); // allows a folder
        #[cfg(not(windows))]
        options.read(true);
        options.open(path).unwrap().set_modified(time).unwrap();
    }

    /// What a reader of GIFs does.
    fn expand(data: &[u8]) -> Vec<u8> {
        let (mut held, mut bits, mut data) = (0u32, 0, data.iter());
        let (mut table, mut size, mut before) = (Vec::<Vec<u8>>::new(), 9, None::<Vec<u8>>);
        let mut all = Vec::new();
        loop {
            while bits < size {
                held |= u32::from(*data.next().expect("it ends with a sign")) << bits;
                bits += 8;
            }
            let code = (held & ((1 << size) - 1)) as usize;
            held >>= size;
            bits -= size;
            match code {
                256 => {
                    table = (0..258).map(|i| vec![i as u8]).collect();
                    (size, before) = (9, None);
                    continue;
                }
                257 => return all,
                _ => {}
            }
            let entry = match (table.get(code), &before) {
                (Some(entry), _) => entry.clone(),
                (None, Some(before)) => [&before[..], &before[..1]].concat(),
                _ => panic!("code {code} is not known yet"),
            };
            if let Some(before) = before.filter(|_| table.len() < 4096) {
                table.push([&before[..], &entry[..1]].concat());
                if table.len() == 1 << size && size < 12 {
                    size += 1;
                }
            }
            all.extend(&entry);
            before = Some(entry);
        }
    }

    #[test]
    fn what_is_compressed_can_be_read_again() {
        let mut random = 7u32;
        let mut noise = |_| {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (random >> 24) as u8
        };
        for length in (0..600).chain([4094, 4095, 4096, 60_000]) {
            let data: Vec<u8> = (0..length).map(&mut noise).collect();
            assert_eq!(expand(&compress(data.iter().copied())), data, "{length}");
        }
        let flat = vec![3; 100_000];
        let packed = compress(flat.iter().copied());
        assert!(packed.len() < 1000 && expand(&packed) == flat);
    }

    #[test]
    fn few_colors_stay_as_they_are() {
        let pixels = [0xFFFF_0000, 0xFF00_FF00, 0xFF00_00FF, 0xFFFF_FFFF, 0xFF00_0000];
        let (palette, map) = choose_colors(&pixels);
        for pixel in pixels {
            let at = usize::from(map[shorten(pixel)]) * 3;
            assert_eq!(palette[at..at + 3], [(pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8]);
        }
        let many: Vec<u32> = (0..100_000u32).map(|i| i.wrapping_mul(2_654_435_761)).collect();
        assert_eq!(choose_colors(&many).0.len(), 768);
    }
}
