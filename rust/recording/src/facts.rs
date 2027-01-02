//! Reads how long a recording is and what is in it. Only its head is read, which is much faster than asking FFmpeg. What
//! this does not know for sure it leaves to that.

use crate::export::RecordingInfo;
use crate::{ffmpeg, Format, Size};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::Duration;

/// The head of a video is never larger.
const MOST: u64 = 64 << 20;

/// None when the file is broken, or there is no FFmpeg for what this can't read.
pub fn read(ffmpeg: &Path, path: &Path) -> Option<RecordingInfo> {
    quickly(path).or_else(|| crate::export::ask(ffmpeg, path))
}

pub fn duration(ffmpeg: &Path, path: &Path) -> Option<Duration> {
    quickly(path).map(|info| info.duration).or_else(|| ffmpeg::duration(ffmpeg, path))
}

fn quickly(path: &Path) -> Option<RecordingInfo> {
    let mut file = oddsnap_core::patient::open(path).ok()?;
    let info = match Format::of(path) {
        Format::Gif => return None,
        Format::Mp4 => mp4(&movie(&mut file)?),
        Format::WebM | Format::Mkv => {
            let mut head = Vec::new();
            file.take(1 << 16).read_to_end(&mut head).ok()?;
            matroska(&head)
        }
    }?;
    (!info.duration.is_zero() && !info.size.is_empty() && info.fps > 0.0 && info.fps < 1000.0).then_some(info)
}

/// As FFmpeg says it.
fn two_digits(fps: f64) -> f64 {
    (fps * 100.0).round() / 100.0
}

pub(crate) fn number(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0, |all, byte| all << 8 | u64::from(*byte))
}

// MP4

/// The box that describes all the others.
fn movie(file: &mut File) -> Option<Vec<u8>> {
    let end = file.metadata().ok()?.len();
    let mut at = 0;
    while at + 8 <= end {
        file.seek(SeekFrom::Start(at)).ok()?;
        let mut head = [0; 16];
        let read = (end - at).min(16) as usize;
        file.read_exact(&mut head[..read]).ok()?;
        let (begins, length) = match number(&head[..4]) {
            0 => (8, end - at),
            1 => (16, number(&head[8..16])),
            length => (8, length),
        };
        if length < begins || length > end - at {
            return None;
        }
        if &head[4..8] == b"moov" {
            if length > MOST {
                return None;
            }
            file.seek(SeekFrom::Start(at + begins)).ok()?;
            let mut all = vec![0; (length - begins) as usize];
            file.read_exact(&mut all).ok()?;
            return Some(all);
        }
        at += length;
    }
    None
}

/// The boxes in one, with their names.
pub(crate) fn boxes(mut all: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    std::iter::from_fn(move || {
        let length = number(all.get(..4)?) as usize;
        let name = all.get(4..8)?;
        let inside = all.get(8..length)?;
        all = &all[length..];
        Some((name, inside))
    })
}

pub(crate) fn find<'a>(all: &'a [u8], path: &[&[u8; 4]]) -> Option<&'a [u8]> {
    path.iter().try_fold(all, |all, wanted| boxes(all).find(|(name, _)| name == *wanted).map(|(_, inside)| inside))
}

/// The time scale and length, in a box that has them after two dates.
fn times(header: &[u8]) -> Option<(u64, u64)> {
    let (scale, length) = if *header.first()? == 1 { (20..24, 24..32) } else { (12..16, 16..20) };
    Some((number(header.get(scale)?), number(header.get(length)?)))
}

/// How many pictures or pieces of sound there are, and how long they take together.
fn samples(list: &[u8]) -> (u64, u64) {
    let entries = list.chunks_exact(8).map(|entry| (number(&entry[..4]), number(&entry[4..])));
    entries.fold((0, 0), |(count, all), (more, length)| (count + more, all + more * length))
}

fn mp4(movie: &[u8]) -> Option<RecordingInfo> {
    // Still in pieces: the lengths are all over the file.
    if find(movie, &[b"mvex"]).is_some() {
        return None;
    }
    let mut info = RecordingInfo { duration: Duration::ZERO, size: Size::default(), fps: 0.0, has_sound: false };
    for (_, track) in boxes(movie).filter(|(name, _)| name == b"trak") {
        let kind = find(track, &[b"mdia", b"hdlr"])?.get(8..12)?;
        let (scale, mut length) = times(find(track, &[b"mdia", b"mdhd"])?)?;
        // After a cut, the header can count the time of pictures that are not there any more.
        let (count, all) = samples(find(track, &[b"mdia", b"minf", b"stbl", b"stts"])?.get(8..)?);
        if all > 0 {
            length = length.min(all);
        }
        // Sound begins with a little that is not played. The times of the movie itself are wrong after a cut.
        if let Some(edits) = find(track, &[b"edts", b"elst"]) {
            if edits.first() != Some(&0) || number(edits.get(4..8)?) != 1 || edits.get(12..16)? == [0xFF; 4] {
                return None;
            }
            if kind == b"soun" {
                length = length.saturating_sub(number(edits.get(12..16)?));
            }
        }
        if kind == b"soun" || kind == b"vide" {
            info.duration = info.duration.max(Duration::from_secs_f64(length as f64 / scale.max(1) as f64));
        }
        match kind {
            b"soun" => info.has_sound = true,
            b"vide" if info.size.is_empty() => {
                let table = find(track, &[b"mdia", b"minf", b"stbl"])?;
                let (_, look) = boxes(find(table, &[b"stsd"])?.get(8..)?).next()?;
                info.size = Size::new(number(look.get(24..26)?) as i32, number(look.get(26..28)?) as i32);
                info.fps = two_digits(count as f64 * scale as f64 / all.max(1) as f64);
            }
            _ => {}
        }
    }
    Some(info)
}

// Matroska

/// A number whose first bits say how long it is. Names keep those bits. None for a length that nobody knows yet.
fn variable(all: &[u8], is_name: bool) -> Option<(u64, usize)> {
    let first = *all.first()?;
    let length = first.leading_zeros() as usize + 1;
    let value = number(all.get(..length)?);
    let bits = 1u64.checked_shl(7 * length as u32)?;
    match is_name {
        true => Some((value, length)),
        false => (value & (bits - 1) != bits - 1).then_some((value & (bits - 1), length)),
    }
}

/// Like `boxes`. The last one can be cut off, like the segment that everything is in.
fn elements(mut all: &[u8]) -> impl Iterator<Item = (u64, &[u8])> {
    std::iter::from_fn(move || {
        let (name, name_length) = variable(all, true)?;
        let (length, length_length) = variable(&all[name_length..], false)?;
        let begins = name_length + length_length;
        let ends = begins.saturating_add(length as usize).min(all.len());
        let inside = &all[begins..ends];
        all = &all[ends..];
        Some((name, inside))
    })
}

fn element(all: &[u8], wanted: u64) -> Option<&[u8]> {
    elements(all).find(|(name, _)| *name == wanted).map(|(_, inside)| inside)
}

fn float(bytes: &[u8]) -> Option<f64> {
    match bytes.len() {
        4 => Some(f64::from(f32::from_be_bytes(bytes.try_into().ok()?))),
        8 => Some(f64::from_be_bytes(bytes.try_into().ok()?)),
        _ => None,
    }
}

fn matroska(head: &[u8]) -> Option<RecordingInfo> {
    let segment = element(head, 0x1853_8067)?;
    let about = element(segment, 0x1549_A966)?;
    let scale = element(about, 0x2A_D7B1).map_or(1_000_000, number);
    let duration = Duration::try_from_secs_f64(float(element(about, 0x4489)?)? * scale as f64 / 1e9).ok()?;
    let mut info = RecordingInfo { duration, size: Size::default(), fps: 0.0, has_sound: false };
    for (_, track) in elements(element(segment, 0x1654_AE6B)?).filter(|(name, _)| *name == 0xAE) {
        match number(element(track, 0x83)?) {
            2 => info.has_sound = true,
            1 if info.size.is_empty() => {
                let picture = element(track, 0xE0)?;
                info.size = Size::new(number(element(picture, 0xB0)?) as i32, number(element(picture, 0xBA)?) as i32);
                info.fps = two_digits(1e9 / number(element(track, 0x23_E383)?) as f64);
            }
            _ => {}
        }
    }
    Some(info)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffmpeg::{run_quietly, Args};

    #[test]
    fn it_reads_the_same_as_ffmpeg() {
        let Some(ffmpeg) = ffmpeg::tests::installed() else { return };
        let folder = crate::Folder::new("oddsnap_test_").unwrap();
        for (i, (ending, more)) in
            [("mp4", "-c:a aac"), ("mp4", "-an -movflags +faststart"), ("mkv", "-c:a aac"), ("webm", "-an"), ("webm", "-c:a libopus"), ("mp4", "-c:a aac -bf 0 -video_track_timescale 90000")].into_iter().enumerate()
        {
            for rate in ["30", "60", "30000/1001"] {
                let path = folder.0.join(format!("{i}.{ending}"));
                let make = Args::new(&format!("-y -f lavfi -i testsrc2=size=320x180:rate={rate}:duration=2.5 -f lavfi -i sine=frequency=440:duration=2.5 -pix_fmt yuv420p {more}")).one(&path);
                run_quietly(&ffmpeg, &make, None, &Default::default(), |_| ()).unwrap();
                let (quick, asked) = (quickly(&path).unwrap(), crate::export::ask(&ffmpeg, &path).unwrap());
                assert!(quick.duration.abs_diff(asked.duration) <= Duration::from_millis(10), "{ending} {more} {quick:?} {asked:?}");
                assert_eq!(RecordingInfo { duration: asked.duration, ..quick }, asked, "{ending} {more}");
            }
        }
    }

    /// The last pictures of such a file are shown later than others that come after them and are gone.
    #[test]
    fn a_cut_without_making_it_again_is_as_long_as_ffmpeg_says() {
        let Some(ffmpeg) = ffmpeg::tests::installed() else { return };
        let folder = crate::Folder::new("oddsnap_test_").unwrap();
        let (whole, cut) = (folder.0.join("whole.mp4"), folder.0.join("cut.mp4"));
        for more in ["-c:a aac", "-an"] {
            let make = Args::new(&format!("-y -f lavfi -i testsrc2=size=320x180:rate=20:duration=3 -f lavfi -i sine=duration=3 -pix_fmt yuv420p -bf 3 {more}")).one(&whole);
            run_quietly(&ffmpeg, &make, None, &Default::default(), |_| ()).unwrap();
            for tenths in 5..20 {
                let length = Duration::from_millis(tenths * 100);
                crate::trim::trim(&ffmpeg, &whole, &cut, Duration::ZERO, length, &Default::default()).unwrap();
                let (quick, asked) = (quickly(&cut).unwrap(), crate::export::ask(&ffmpeg, &cut).unwrap());
                assert!(quick.duration.abs_diff(asked.duration) <= Duration::from_millis(10), "{more} {length:?} {quick:?} {asked:?}");
            }
        }
    }

    #[test]
    fn what_is_broken_is_left_to_ffmpeg() {
        let folder = crate::Folder::new("oddsnap_test_").unwrap();
        let broken: [&[u8]; 5] = [b"", b"\0\0\0\x09moov\0", b"\0\0\0\x01moov\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF", b"\x1A\x45\xDF\xA3\x80\x18\x53\x80\x67\xFF\x01", &[0xFF; 40]];
        for (i, content) in broken.into_iter().enumerate() {
            for ending in ["mp4", "mkv", "gif"] {
                let path = folder.0.join(format!("{i}.{ending}"));
                std::fs::write(&path, content).unwrap();
                assert_eq!(quickly(&path), None);
            }
        }
    }
}
