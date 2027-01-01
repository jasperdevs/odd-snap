//! Turns what is said in a recording into captions. The part that understands speech is not here: it is a `Listener`.

use crate::captions::Caption;
use crate::ffmpeg::{self, command, Args, Running};
use crate::{delete, Error, Report, Result};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const RATE: usize = 16_000;
/// Letters in a line that a listener gives. About one line on a video.
pub const LINE: usize = 42;
/// More letters than this at once are too much to read.
const MOST: usize = 64;
/// Below this there is only noise, which Whisper likes to turn into words.
const QUIET: f64 = 0.0025;
const SOURCE: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/";

/// Whisper, with the language found by itself, times for each word, and lines of at most `LINE` letters that end between
/// words. It uses half of the processor, from 1 to 8 threads.
pub trait Listener {
    fn listen(&mut self, model: &Path, samples: &[f32], progress: &mut dyn FnMut(f64), cancel: &AtomicBool) -> Result<Vec<Caption>>;
}

/// In the order of the settings file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Fast,
    Accurate,
}

impl Model {
    fn file(self) -> (&'static str, u64, &'static str) {
        match self {
            Model::Fast => ("ggml-base-q5_1.bin", 59_707_625, "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898"),
            Model::Accurate => ("ggml-small-q5_1.bin", 190_085_487, "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb"),
        }
    }

    pub fn url(self) -> String {
        format!("{SOURCE}{}", self.file().0)
    }

    pub fn megabytes(self) -> u64 {
        (self.file().1 + 500_000) / 1_000_000
    }

    /// `folder` is the one for captions in the data of the app.
    pub fn path(self, folder: &Path) -> PathBuf {
        folder.join(self.file().0)
    }

    pub fn is_ready(self, folder: &Path) -> bool {
        std::fs::metadata(self.path(folder)).is_ok_and(|file| file.len() == self.file().1)
    }

    /// Keeps a download only if it is exactly the expected file.
    pub fn save(self, folder: &Path, download: impl Read, progress: &mut dyn FnMut(f64), cancel: &AtomicBool) -> Result<()> {
        let (_, bytes, hash) = self.file();
        save(&self.path(folder), download, bytes, hash, progress, cancel)
    }
}

fn save(path: &Path, mut download: impl Read, bytes: u64, hash: &str, progress: &mut dyn FnMut(f64), cancel: &AtomicBool) -> Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".part");
    let mut copy = || -> Result<()> {
        let mut file = std::fs::File::create(&temporary)?;
        let (mut buffer, mut done, mut sum) = (vec![0; 128 * 1024], 0, Sha256::new());
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(Error::Cancelled);
            }
            let read = download.read(&mut buffer)?;
            done += read as u64;
            if read == 0 || done > bytes {
                break;
            }
            sum.update(&buffer[..read]);
            file.write_all(&buffer[..read])?;
            progress(done as f64 / bytes as f64);
        }
        let sum: String = sum.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
        if done != bytes || sum != hash {
            return Err(Error::new("The download was damaged. Try again."));
        }
        Ok(())
    };
    let result = copy().and_then(|()| Ok(oddsnap_core::patient::rename(&temporary, path)?));
    let _ = std::fs::remove_file(&temporary);
    result
}

/// Everything that is said in a recording. Empty when nobody speaks.
pub fn write_captions(
    ffmpeg: &Path, recording: &Path, model: &Path, listener: &mut dyn Listener, progress: &mut dyn FnMut(f64), cancel: &AtomicBool,
) -> Result<Vec<Caption>> {
    let samples = read_sound(ffmpeg, recording, cancel)?;
    let all = Duration::from_secs_f64(samples.len() as f64 / RATE as f64);
    if samples.len() < RATE / 2 || loudness(&samples, Duration::ZERO, all) < QUIET {
        return Ok(Vec::new());
    }
    let mut captions = listener.listen(model, &samples, progress, cancel)?;
    leave_out_quiet(&mut captions, &samples);
    Ok(tidy(captions, all))
}

/// What is heard in silence was never said. But the last words of a sentence often get their time a little too late, after
/// they were said, so the end of an unfinished one stays.
fn leave_out_quiet(captions: &mut Vec<Caption>, samples: &[f32]) {
    let mut unfinished = None;
    captions.retain(|caption| {
        let is_loud = loudness(samples, caption.from, caption.to) >= QUIET;
        let goes_on = unfinished.take().is_some_and(|end| caption.from <= end + Duration::from_secs(1));
        if is_loud && !caption.text.trim_end().ends_with(['.', '!', '?', '…', '。', '！', '？']) {
            unfinished = Some(caption.to);
        }
        is_loud || goes_on
    });
}

fn loudness(samples: &[f32], from: Duration, to: Duration) -> f64 {
    let at = |time: Duration| ((time.as_secs_f64() * RATE as f64) as usize).min(samples.len());
    let part = &samples[at(from)..at(to).max(at(from))];
    if part.is_empty() {
        return 0.0;
    }
    (part.iter().map(|sample| f64::from(sample * sample)).sum::<f64>() / part.len() as f64).sqrt()
}

fn sound_arguments(recording: &Path) -> Args {
    Args::new("-hide_banner -loglevel error -nostdin -i").one(recording).words("-map 0:a:0? -ac 1 -ar 16000 -f s16le pipe:1")
}

fn read_sound(ffmpeg: &Path, recording: &Path, cancel: &AtomicBool) -> Result<Vec<f32>> {
    let length = ffmpeg::duration(ffmpeg, recording).unwrap_or_default().min(crate::video::LONGEST);
    let mut process =
        Running::new(command(ffmpeg).args(sound_arguments(recording).0).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?);
    let output = process.0.stdout.take().ok_or_else(|| Error::new("FFmpeg did not start."))?;
    read_samples(output, (length.as_secs_f64() as usize + 1) * RATE, cancel)
}

/// `expected` is about how many there are. An hour takes 230 MB, so growing along the way would cost a lot.
fn read_samples(mut sound: impl Read, expected: usize, cancel: &AtomicBool) -> Result<Vec<f32>> {
    let mut samples = Vec::with_capacity(expected);
    let (mut buffer, mut held) = (vec![0; 1 << 16], 0);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let read = sound.read(&mut buffer[held..])?;
        if read == 0 {
            return Ok(samples);
        }
        let bytes = held + read;
        samples.extend(buffer[..bytes].chunks_exact(2).map(|pair| f32::from(i16::from_le_bytes([pair[0], pair[1]])) / 32768.0));
        // A piece can end in the middle of a sample.
        held = bytes % 2;
        buffer[0] = buffer[bytes - 1];
    }
}

/// Removes notes like "[Music]", and keeps short lines up long enough to read.
pub fn tidy(captions: Vec<Caption>, end: Duration) -> Vec<Caption> {
    let clean = captions
        .into_iter()
        .map(|c| Caption { text: c.text.trim().to_owned(), to: c.to.min(end), ..c })
        .filter(|c| c.text.chars().any(char::is_alphanumeric) && c.to > c.from && !is_note(&c.text))
        .collect();
    let mut tidy = by_sentence(clean);
    const SHORTEST: Duration = Duration::from_secs(1);
    for i in 0..tidy.len() {
        let room = tidy.get(i + 1).map_or(end, |next| next.from);
        let caption = &mut tidy[i];
        if caption.to > room && room > caption.from {
            caption.to = room;
        } else if caption.to.saturating_sub(caption.from) < SHORTEST {
            let fits = room.saturating_sub(caption.from) >= SHORTEST;
            caption.to = if fits { caption.from + SHORTEST } else { room.max(caption.to) };
        }
    }
    tidy
}

fn is_note(text: &str) -> bool {
    let closes = |c: char| matches!(c, ']' | ')');
    text.starts_with(['[', '(', '*', '♪'])
        && text.ends_with([']', ')', '*', '♪'])
        && text.find(closes).is_none_or(|at| at + 1 == text.len())
}

/// Lines can break anywhere, but people read along best when every sentence starts a new one.
fn by_sentence(captions: Vec<Caption>) -> Vec<Caption> {
    // Languages without spaces have no words to regroup.
    let spaces: usize = captions.iter().map(|c| c.text.matches(' ').count()).sum();
    if captions.is_empty() || spaces < captions.len() {
        return captions;
    }
    let mut sentences: Vec<Vec<Caption>> = Vec::new();
    for caption in &captions {
        let words: Vec<_> = caption.text.split(' ').filter(|word| !word.is_empty()).collect();
        let all: usize = words.iter().map(|word| letters(word) + 1).sum();
        let mut at = caption.from;
        let mut done = 0;
        for word in words {
            // Adding individually rounded word lengths can move a subtitle into the previous millisecond.
            done += letters(word) + 1;
            let until = if done == all { caption.to } else { caption.from + (caption.to - caption.from).mul_f64(done as f64 / all as f64) };
            let starts = sentences.last().and_then(|sentence| sentence.last()).is_none_or(|last| {
                last.text.ends_with(['.', '!', '?', '…']) && letters(&last.text) > 2 || at.saturating_sub(last.to) > Duration::from_millis(600)
            });
            if starts {
                sentences.push(Vec::new());
            }
            sentences.last_mut().unwrap().push(Caption { from: at, to: until, text: word.to_owned() });
            at = until;
        }
    }
    sentences.iter().flat_map(|sentence| split_evenly(sentence)).collect()
}

fn letters(text: &str) -> usize {
    text.encode_utf16().count()
}

fn split_evenly(words: &[Caption]) -> Vec<Caption> {
    let length: usize = words.iter().map(|word| letters(&word.text) + 1).sum();
    let (pieces, mut done, mut before) = (length.div_ceil(MOST), 0, None);
    let mut lines: Vec<Caption> = Vec::new();
    for word in words {
        let piece = (done + letters(&word.text) / 2) * pieces / length;
        done += letters(&word.text) + 1;
        match lines.last_mut() {
            Some(line) if before == Some(piece) => {
                line.to = word.to;
                line.text += " ";
                line.text += &word.text;
            }
            _ => lines.push(word.clone()),
        }
        before = Some(piece);
    }
    lines
}

/// Removes a model that is no longer wanted.
pub fn forget(model: Model, folder: &Path, report: &Report) {
    delete(&model.path(folder), "speech model", report);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(seconds: f64) -> Duration {
        Duration::from_secs_f64(seconds)
    }

    fn caption(from: f64, to: f64, text: &str) -> Caption {
        Caption { from: s(from), to: s(to), text: text.into() }
    }

    fn texts(captions: &[Caption]) -> Vec<&str> {
        captions.iter().map(|c| c.text.as_str()).collect()
    }

    static GO_ON: AtomicBool = AtomicBool::new(false);

    #[test]
    fn notes_are_left_out_and_short_lines_stay_up() {
        let all = tidy(
            vec![
                caption(0.0, 1.0, "[Music]"),
                caption(1.0, 3.0, " open the settings and choose a"),
                caption(3.0, 3.4, " shortcut."),
                caption(5.0, 5.2, " Yes."),
                caption(9.0, 12.0, "(laughs) Right, (so) anyway"),
            ],
            s(10.0),
        );
        assert_eq!(texts(&all), ["open the settings and choose a shortcut.", "Yes.", "(laughs) Right, (so) anyway"]);
        assert_eq!((all[1].to, all[2].to), (s(6.0), s(10.0)));
    }

    #[test]
    fn every_sentence_starts_a_new_caption() {
        let all = tidy(
            vec![
                caption(0.0, 3.0, "Welcome to the club. This is what"),
                caption(3.0, 6.0, "we planted in June. The tomatoes need"),
                caption(6.0, 8.0, "water every morning."),
            ],
            s(10.0),
        );
        assert_eq!(texts(&all), ["Welcome to the club.", "This is what we planted in June.", "The tomatoes need water every morning."]);
        assert!(all.windows(2).all(|pair| pair[0].to <= pair[1].from));
    }

    #[test]
    fn regrouping_words_keeps_the_exact_end_of_a_caption() {
        let line = caption(3.6, 5.6, "Please close the window before you leave.");
        let all = tidy(vec![line.clone()], s(5.6));
        assert_eq!(all, [line]);
        assert!(crate::captions::to_srt(&all).contains("00:00:03,600 --> 00:00:05,600"));
    }

    #[test]
    fn long_sentences_are_split_evenly() {
        let sentence = vec!["garden"; 18].join(" ") + ".";
        let all = tidy(vec![caption(0.0, 9.0, &sentence)], s(10.0));
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].to, all[1].from);
        assert_eq!(all[1].to, s(9.0));
        assert!(all[0].text.len().abs_diff(all[1].text.len()) <= 10);
        assert_eq!(texts(&all).join(" "), sentence);
    }

    /// Hands out a few bytes at a time, like a pipe.
    struct Pieces<'a>(&'a [u8], usize);

    impl Read for Pieces<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            let most = self.1.min(buffer.len());
            self.0.read(&mut buffer[..most])
        }
    }

    #[test]
    fn sound_in_pieces_of_any_size_keeps_every_sample() {
        let bytes: Vec<u8> = (0..100_001u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
        for (piece, expected) in [(1, 0), (3, 10), (4097, 50_000), (1 << 20, 60_000)] {
            let samples = read_samples(Pieces(&bytes, piece), expected, &GO_ON).unwrap();
            assert_eq!(samples.len(), 50_000); // the last half of a sample is dropped
            let right = |(i, sample): (usize, &f32)| *sample == f32::from(i16::from_le_bytes([bytes[i * 2], bytes[i * 2 + 1]])) / 32768.0;
            assert!(samples.iter().enumerate().all(right));
        }
    }

    #[test]
    fn only_the_expected_model_is_kept() {
        let folder = crate::Folder::new("oddsnap_test_").unwrap();
        let path = folder.0.join("captions").join("model.bin");
        let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"; // of "abc"
        let try_with = |text: &str| save(&path, text.as_bytes(), 3, hash, &mut |_| (), &GO_ON);
        for wrong in ["ab", "abd", "abcd"] {
            assert!(try_with(wrong).is_err());
        }
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 0);
        try_with("abc").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"abc");
        assert_eq!([Model::Fast, Model::Accurate].map(Model::megabytes), [60, 190]);
        assert!(!Model::Fast.is_ready(&folder.0));
    }

    struct Says(Vec<Caption>);

    impl Listener for Says {
        fn listen(&mut self, _: &Path, samples: &[f32], _: &mut dyn FnMut(f64), _: &AtomicBool) -> Result<Vec<Caption>> {
            assert!(samples.len().abs_diff(2 * RATE) < RATE / 10);
            Ok(self.0.clone())
        }
    }

    #[test]
    fn the_end_of_a_sentence_is_kept_when_its_time_is_late() {
        let samples: Vec<f32> = (0..10 * RATE).map(|i| if i < 3 * RATE { 0.1 } else { 0.0 }).collect();
        let kept = |rest: &[(f64, f64, &str)]| {
            let mut captions: Vec<_> = rest.iter().map(|(from, to, text)| caption(*from, *to, text)).collect();
            leave_out_quiet(&mut captions, &samples);
            texts(&captions).join("")
        };
        assert_eq!(kept(&[(0.0, 3.0, " to the old"), (3.1, 4.0, " bridge."), (4.0, 6.0, " Thank you.")]), " to the old bridge.");
        assert_eq!(kept(&[(0.0, 3.0, " to the bridge."), (3.0, 5.0, " Thank you.")]), " to the bridge.");
        assert_eq!(kept(&[(0.0, 3.0, " to the old"), (6.0, 8.0, " Thank you.")]), " to the old");
        assert_eq!(kept(&[(0.0, 3.0, " to the"), (3.0, 4.0, " old"), (4.0, 5.0, " and")]), " to the old");
    }

    #[test]
    fn what_is_heard_in_silence_is_not_kept() {
        let Some(ffmpeg) = crate::ffmpeg::tests::installed() else { return };
        let folder = crate::Folder::new("oddsnap_test_").unwrap();
        let path = folder.0.join("sound.wav");
        let args = Args::new("-f lavfi -i").one("sine=frequency=440:duration=2,volume=0:enable='gt(t,1)'").one(&path);
        crate::ffmpeg::run_quietly(&ffmpeg, &args, None, &GO_ON, |_| ()).unwrap();
        let mut says = Says(vec![caption(0.0, 1.0, "Hello there."), caption(1.2, 1.9, "Thank you for watching.")]);
        let all = write_captions(&ffmpeg, &path, Path::new(""), &mut says, &mut |_| (), &GO_ON).unwrap();
        assert_eq!(texts(&all), ["Hello there."]);
    }
}
