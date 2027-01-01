//! Turns an MP4 that was written in pieces, as it is while recording, into one with the usual layout: everything about the
//! pictures first, and then the pictures. FFmpeg can do that too, but it takes its time to start and writes it all twice.

use crate::facts::{boxes, find, number};
use crate::Result;
use std::fs::File;
use std::io::{BufReader, BufWriter, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Sound and picture take turns in the file this often, in seconds, so nobody has to jump around in it.
const TURN: f64 = 0.5;
/// The description, or one piece, is never larger.
const MOST: u64 = 1 << 30;

struct Sample {
    size: u32,
    length: u32,
    /// How much later it is shown than it is decoded.
    later: i32,
    is_complete: bool,
}

/// Samples that lie together.
struct Chunk {
    from: u64,
    /// The place in all the data, in the new file.
    to: u64,
    bytes: u64,
    samples: u32,
    /// Seconds.
    time: f64,
}

struct Track<'a> {
    id: u32,
    inside: &'a [u8],
    is_video: bool,
    scale: u32,
    /// Length, size and flags of samples that have none of their own.
    usual: [u32; 3],
    samples: Vec<Sample>,
    chunks: Vec<Chunk>,
    length: u64,
    /// What is not shown or heard at the start of it.
    skipped: u64,
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn next(&mut self) -> Option<u32> {
        let (first, rest) = self.0.split_first_chunk::<4>()?;
        self.0 = rest;
        Some(u32::from_be_bytes(*first))
    }

    fn next_if(&mut self, flags: u32, flag: u32, otherwise: u32) -> Option<u32> {
        if flags & flag == 0 { Some(otherwise) } else { self.next() }
    }
}

fn tracks(movie: &[u8]) -> Option<Vec<Track<'_>>> {
    let more = find(movie, &[b"mvex"])?;
    let mut tracks = Vec::new();
    for (_, inside) in boxes(movie).filter(|(name, _)| name == b"trak") {
        let id = number(find(inside, &[b"tkhd"]).filter(|head| head.first() == Some(&0))?.get(12..16)?) as u32;
        let usual = boxes(more).filter(|(name, _)| name == b"trex").find(|(_, usual)| usual.get(4..8).is_some_and(|other| number(other) as u32 == id))?.1;
        let mut usual = Reader(usual.get(12..)?);
        let about = find(inside, &[b"mdia", b"mdhd"]).filter(|head| head.first() == Some(&0))?;
        tracks.push(Track {
            id,
            inside,
            is_video: find(inside, &[b"mdia", b"hdlr"])?.get(8..12)? == b"vide",
            scale: Some(number(about.get(12..16)?) as u32).filter(|scale| *scale > 0)?,
            usual: [usual.next()?, usual.next()?, usual.next()?],
            samples: Vec::new(),
            chunks: Vec::new(),
            length: 0,
            skipped: 0,
        });
    }
    (!tracks.is_empty()).then_some(tracks)
}

/// Adds what one piece says about its samples. `at` is where the piece begins.
fn add_piece(tracks: &mut [Track], piece: &[u8], at: u64, end: u64) -> Option<()> {
    for (_, part) in boxes(piece).filter(|(name, _)| name == b"traf") {
        let mut head = Reader(find(part, &[b"tfhd"])?);
        let (flags, id) = (head.next()? & 0xFF_FFFF, head.next()?);
        // Places have to count from the piece.
        if flags & 0x2_0000 == 0 || flags & 1 != 0 {
            return None;
        }
        let track = tracks.iter_mut().find(|track| track.id == id)?;
        head.next_if(flags, 2, 0)?;
        let mut usual = track.usual;
        for (i, usual) in usual.iter_mut().enumerate() {
            *usual = head.next_if(flags, 8 << i, *usual)?;
        }
        let begins = find(part, &[b"tfdt"])?;
        let begins = if begins.first() == Some(&1) { number(begins.get(4..12)?) } else { number(begins.get(4..8)?) };
        // A gap belongs to what comes before it.
        if begins > track.length {
            let last = track.samples.last_mut()?;
            last.length = last.length.checked_add((begins - track.length).try_into().ok()?)?;
            track.length = begins;
        }
        for (_, run) in boxes(part).filter(|(name, _)| name == b"trun") {
            let mut run = Reader(run);
            let (flags, count) = (run.next()? & 0xFF_FFFF, run.next()?);
            if flags & 1 == 0 {
                return None;
            }
            let mut from = at.checked_add_signed(i64::from(run.next()? as i32))?;
            let first = if flags & 4 != 0 { Some(run.next()?) } else { None };
            let mut chunk: Option<Chunk> = None;
            for i in 0..count {
                let length = run.next_if(flags, 0x100, usual[0])?;
                let size = run.next_if(flags, 0x200, usual[1])?;
                let look = run.next_if(flags, 0x400, usual[2])?;
                let look = first.filter(|_| i == 0).unwrap_or(look);
                let later = run.next_if(flags, 0x800, 0)? as i32;
                track.samples.push(Sample { size, length, later, is_complete: look & 0x1_0000 == 0 });
                let time = track.length as f64 / f64::from(track.scale);
                if chunk.as_ref().is_some_and(|chunk| time >= chunk.time + TURN) {
                    track.chunks.extend(chunk.take());
                }
                let chunk = chunk.get_or_insert(Chunk { from, to: 0, bytes: 0, samples: 0, time });
                chunk.bytes += u64::from(size);
                chunk.samples += 1;
                from += u64::from(size);
                track.length += u64::from(length);
            }
            if from > end {
                return None;
            }
            track.chunks.extend(chunk);
        }
    }
    Some(())
}

fn boxed(name: &[u8; 4], parts: &[&[u8]]) -> Vec<u8> {
    let length = 8 + parts.iter().map(|part| part.len()).sum::<usize>();
    let mut all = Vec::with_capacity(length);
    all.extend((length as u32).to_be_bytes());
    all.extend(name);
    parts.iter().for_each(|part| all.extend(*part));
    all
}

/// A box that is a list, after four bytes that are only different for the one of times.
fn list(name: &[u8; 4], version: u8, count: usize, numbers: impl Iterator<Item = u32>) -> Vec<u8> {
    let numbers: Vec<u8> = numbers.flat_map(u32::to_be_bytes).collect();
    boxed(name, &[&[version, 0, 0, 0], &(count as u32).to_be_bytes(), &numbers])
}

/// How often each number comes one after the other.
fn counted(numbers: impl Iterator<Item = u32>) -> Vec<[u32; 2]> {
    let mut all: Vec<[u32; 2]> = Vec::new();
    for number in numbers {
        match all.last_mut() {
            Some(last) if last[1] == number => last[0] += 1,
            _ => all.push([1, number]),
        }
    }
    all
}

/// A copy with another number in it.
fn changed(all: &[u8], at: usize, number: u32) -> Option<Vec<u8>> {
    let mut all = all.to_vec();
    all.get_mut(at..at + 4)?.copy_from_slice(&number.to_be_bytes());
    Some(all)
}

fn table(track: &Track, data: u64, is_large: bool) -> Option<Vec<u8>> {
    let samples = &track.samples;
    let look = boxed(b"stsd", &[find(track.inside, &[b"mdia", b"minf", b"stbl", b"stsd"])?]);
    let lengths = counted(samples.iter().map(|sample| sample.length));
    let mut all = vec![look, list(b"stts", 0, lengths.len(), lengths.into_iter().flatten())];
    if samples.iter().any(|sample| !sample.is_complete) {
        let complete: Vec<u32> = (1..).zip(samples).filter(|(_, sample)| sample.is_complete).map(|(number, _)| number).collect();
        all.push(list(b"stss", 0, complete.len(), complete.into_iter()));
    }
    if samples.iter().any(|sample| sample.later != 0) {
        let later = counted(samples.iter().map(|sample| sample.later as u32));
        all.push(list(b"ctts", samples.iter().any(|sample| sample.later < 0).into(), later.len(), later.into_iter().flatten()));
    }
    let mut counts: Vec<[u32; 3]> = Vec::new();
    for (number, chunk) in (1..).zip(&track.chunks) {
        if counts.last().is_none_or(|last| last[1] != chunk.samples) {
            counts.push([number, chunk.samples, 1]);
        }
    }
    all.push(list(b"stsc", 0, counts.len(), counts.into_iter().flatten()));
    all.push(list(b"stsz", 0, 0, std::iter::once(samples.len() as u32).chain(samples.iter().map(|sample| sample.size))));
    let places = track.chunks.iter().map(|chunk| data + chunk.to);
    all.push(match is_large {
        true => list(b"co64", 0, track.chunks.len(), places.flat_map(|place| [(place >> 32) as u32, place as u32])),
        false => list(b"stco", 0, track.chunks.len(), places.map(|place| place as u32)),
    });
    Some(boxed(b"stbl", &[&all.concat()]))
}

/// How long after the start of the file the first picture is shown. It is decoded a little before that.
fn start(tracks: &[Track]) -> f64 {
    let Some(track) = tracks.iter().find(|track| track.is_video) else { return 0.0 };
    let (mut first, mut at) = (i64::MAX, 0);
    for sample in track.samples.iter().take(32) {
        first = first.min(at + i64::from(sample.later));
        at += i64::from(sample.length);
    }
    first.max(0) as f64 / f64::from(track.scale)
}

/// The first samples of a sound only get the decoder going, and end where the first picture is shown. FFmpeg makes the
/// very first one longer for that, but players then leave out as much of what comes after it.
fn shorten_first(tracks: &mut [Track], start: f64) {
    if start == 0.0 && tracks.len() > 1 {
        return shorten_first_picture(tracks);
    }
    for track in tracks.iter_mut().filter(|track| !track.is_video) {
        let Some(usual) = track.samples.get(1).map(|sample| sample.length) else { continue };
        let first = &mut track.samples[0];
        let more = first.length.saturating_sub(usual).min((start * f64::from(track.scale)).round() as u32);
        first.length -= more;
        track.length -= u64::from(more);
        track.skipped = u64::from((start * f64::from(track.scale)).round() as u32 - more);
    }
    for track in tracks.iter_mut().filter(|track| track.is_video) {
        track.skipped = (start * f64::from(track.scale)).round() as u64;
    }
}

/// Without pictures that are decoded early, the first picture is the one that waits for the decoder of the sound.
fn shorten_first_picture(tracks: &mut [Track]) {
    /// Seconds. No sound needs more to get going.
    const MOST: f64 = 0.1;
    let Some(video) = tracks.iter_mut().find(|track| track.is_video) else { return };
    let [first, second, ..] = &mut video.samples[..] else { return };
    let more = first.length.saturating_sub(second.length);
    let (scale, time) = (f64::from(video.scale), f64::from(more) / f64::from(video.scale));
    if time > MOST {
        return;
    }
    first.length -= more;
    video.length -= u64::from(more);
    for track in tracks.iter_mut().filter(|track| !track.is_video) {
        let skipped = time * f64::from(track.scale);
        // The time of a picture is less exact than that of a sound, which needs whole samples to get going.
        let whole = f64::from(track.samples[0].length);
        track.skipped = if (skipped - whole).abs() <= f64::from(track.scale) / scale { whole } else { skipped.round() } as u64;
    }
}

/// Everything about the pictures, which then begin at `data` in the file.
fn describe(movie: &[u8], tracks: &[Track], data: u64, is_large: bool) -> Option<Vec<u8>> {
    const SCALE: f64 = 1000.0;
    let (mut all, mut longest) = (Vec::new(), 0);
    for track in tracks {
        let skipped = track.skipped;
        // All pictures are shown, however much later.
        let length = if track.is_video { track.length } else { track.length.saturating_sub(skipped) };
        let shown = (length as f64 / f64::from(track.scale) * SCALE).round() as u32;
        longest = longest.max(shown);
        let edit = list(b"elst", 0, 1, [shown, skipped as u32, 0x1_0000].into_iter());
        let mut parts = Vec::new();
        for (name, inside) in boxes(track.inside) {
            match name {
                b"tkhd" => parts.extend([boxed(b"tkhd", &[&changed(inside, 20, shown)?]), boxed(b"edts", &[&edit])]),
                b"edts" => {}
                b"mdia" => {
                    let mut media = Vec::new();
                    for (name, inside) in boxes(inside) {
                        media.extend(match name {
                            b"mdhd" => boxed(b"mdhd", &[&changed(inside, 16, u32::try_from(track.length).ok()?)?]),
                            b"minf" => {
                                let more = boxes(inside).filter(|(name, _)| *name != b"stbl").map(|(name, inside)| boxed(name.try_into().unwrap(), &[inside]));
                                boxed(b"minf", &[&more.collect::<Vec<_>>().concat(), &table(track, data, is_large)?])
                            }
                            _ => boxed(name.try_into().ok()?, &[inside]),
                        });
                    }
                    parts.push(boxed(b"mdia", &[&media]));
                }
                _ => parts.push(boxed(name.try_into().ok()?, &[inside])),
            }
        }
        all.push(boxed(b"trak", &[&parts.concat()]));
    }
    let head = find(movie, &[b"mvhd"]).filter(|head| head.first() == Some(&0))?;
    all.insert(0, boxed(b"mvhd", &[&changed(&changed(head, 12, SCALE as u32)?, 16, longest)?]));
    all.extend(boxes(movie).filter(|(name, _)| *name == b"udta").map(|(_, inside)| boxed(b"udta", &[inside])));
    Some(boxed(b"moov", &[&all.concat()]))
}

fn read_exact(file: &mut BufReader<File>, from: u64, bytes: u64) -> Result<Vec<u8>> {
    file.seek(SeekFrom::Start(from))?;
    let mut all = vec![0; bytes as usize];
    file.read_exact(&mut all)?;
    Ok(all)
}

/// False when the file is not as FFmpeg writes it in pieces. Then there is no usable result.
pub fn finish(path: &Path, output: &Path) -> Result<bool> {
    let mut file = BufReader::new(oddsnap_core::patient::open(path)?);
    let end = file.get_ref().metadata()?.len();
    let (mut at, mut movie, mut pieces, mut complete) = (0, None, Vec::new(), 0);
    while at + 8 <= end {
        let head = read_exact(&mut file, at, (end - at).min(16))?;
        let length = match number(&head[..4]) {
            1 if head.len() == 16 => number(&head[8..]),
            length => length,
        };
        // FFmpeg was stopped in the middle of the last one.
        if length < 8 || length > end - at {
            break;
        }
        match &head[4..8] {
            b"moov" | b"moof" if length > MOST => return Ok(false),
            b"moov" => movie = Some(read_exact(&mut file, at + 8, length - 8)?),
            b"moof" => pieces.push((at, read_exact(&mut file, at + 8, length - 8)?)),
            b"mdat" => complete = pieces.len(),
            _ => {}
        }
        at += length;
    }
    // The pictures of the last one may be missing.
    pieces.truncate(complete);
    let Some(movie) = movie else { return Ok(false) };
    let Some(mut tracks) = tracks(&movie) else { return Ok(false) };
    for (at, piece) in &pieces {
        if add_piece(&mut tracks, piece, *at, end).is_none() {
            return Ok(false);
        }
    }
    drop(pieces);
    if tracks.iter().any(|track| track.samples.is_empty()) {
        return Ok(false);
    }

    let start = start(&tracks);
    shorten_first(&mut tracks, start);
    let mut order: Vec<(usize, usize)> = tracks.iter().enumerate().flat_map(|(i, track)| (0..track.chunks.len()).map(move |chunk| (i, chunk))).collect();
    order.sort_by(|a, b| tracks[a.0].chunks[a.1].time.total_cmp(&tracks[b.0].chunks[b.1].time));
    let mut bytes = 0;
    for (track, chunk) in &order {
        let chunk = &mut tracks[*track].chunks[*chunk];
        chunk.to = bytes;
        bytes += chunk.bytes;
    }
    let kind = boxed(b"ftyp", &[b"isom\0\0\x02\0isomiso2avc1mp41"]);
    let is_large = bytes > u64::from(u32::MAX) - (1 << 28);
    // Its length does not depend on the places in it.
    let Some(length) = describe(&movie, &tracks, 0, is_large).map(|description| description.len()) else { return Ok(false) };
    let data = (kind.len() + length + 16) as u64;
    let Some(description) = describe(&movie, &tracks, data, is_large) else { return Ok(false) };

    let mut made = BufWriter::with_capacity(1 << 20, File::create(output)?);
    made.write_all(&kind)?;
    made.write_all(&description)?;
    made.write_all(&[&[0, 0, 0, 1][..], b"mdat", &(bytes + 16).to_be_bytes()].concat())?;
    let mut buffer = Vec::new();
    for (track, chunk) in order {
        let chunk = &tracks[track].chunks[chunk];
        buffer.resize(chunk.bytes as usize, 0);
        file.seek(SeekFrom::Start(chunk.from))?;
        match file.read_exact(&mut buffer) {
            Err(error) if error.kind() == ErrorKind::UnexpectedEof => return Ok(false),
            result => result?,
        }
        made.write_all(&buffer)?;
    }
    made.into_inner().map_err(|error| error.into_error())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffmpeg::{run, run_quietly, Args};

    #[test]
    fn nothing_changes_but_the_layout() {
        let Some(ffmpeg) = crate::ffmpeg::tests::installed() else { return };
        let folder = crate::Folder::new("oddsnap_test_").unwrap();
        let (live, made, whole) = (folder.0.join("live.mp4"), folder.0.join("made.mp4"), folder.0.join("whole.mp4"));
        let pieces = "-movflags +frag_keyframe+empty_moov+default_base_moof";
        for (sound, more) in [(true, "-g 30"), (false, "-g 30"), (true, "-g 60 -bf 0")] {
            let input = "-y -f lavfi -i testsrc2=size=320x180:rate=30:duration=5.3 -f lavfi -i sine=frequency=440:sample_rate=48000:duration=5.3";
            let make = |path: &Path, last: &str| {
                let map = if sound { "-map 0 -map 1 -c:a aac" } else { "-map 0" };
                run_quietly(&ffmpeg, &Args::new(input).words(map).words("-pix_fmt yuv420p -threads 1").words(more).words(last).one(path), None, &Default::default(), |_| ()).unwrap();
            };
            make(&live, pieces);
            make(&whole, "");
            assert!(finish(&live, &made).unwrap());
            assert_eq!(crate::export::ask(&ffmpeg, &made), crate::export::ask(&ffmpeg, &whole));
            assert_eq!(crate::facts::read(Path::new("none"), &made).map(|info| info.size), Some(crate::Size::new(320, 180)));
            // Every picture and every sound, each with its time, as in a file that never was in pieces.
            let all = |path: &Path| {
                let list = folder.0.join("list.txt");
                let args = Args::new("-y -i").one(path).words("-map 0 -fps_mode passthrough -f framemd5").one(&list);
                assert!(run(&ffmpeg, &args, None).unwrap().is_good());
                std::fs::read_to_string(&list).unwrap()
            };
            let (wanted, got) = (all(&whole), all(&made));
            for stream in if sound { &["0,", "1,"][..] } else { &["0,"] } {
                let only = |text: &str| text.lines().filter(|line| line.starts_with(*stream)).map(str::to_owned).collect::<Vec<_>>();
                let (wanted, got) = (only(&wanted), only(&got));
                assert_eq!(wanted.len(), got.len(), "{more}");
                assert_eq!(wanted[..wanted.len() - 1], got[..got.len() - 1], "{more}");
            }
        }

        // Cut off in the middle, as after a crash: everything until then.
        make_short(&live);
        assert!(finish(&live, &made).unwrap());
        assert!(crate::facts::read(Path::new("none"), &made).unwrap().duration.as_secs() >= 2);
        // A file that is not in pieces is left alone.
        assert!(!finish(&whole, &made).unwrap());
    }

    fn make_short(path: &Path) {
        let all = std::fs::read(path).unwrap();
        let last = all.windows(4).rposition(|name| name == b"moof").unwrap();
        std::fs::write(path, &all[..last + 300]).unwrap();
    }
}
