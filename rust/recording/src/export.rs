//! Writes a recording with cuts, changed speed, captions and a limit for its size.

use crate::captions::{self, Caption, Letters};
use crate::ffmpeg::{describe, draws_captions, number, parse_duration, run_quietly, Args};
use crate::timeline::Timeline;
use crate::{encode, gif, trim, unique, Error, Folder, Format, Result, Size};
use oddsnap_core::file_name;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

const TRIES: i32 = 5;

/// Megabytes to choose from, each a million bytes. 10 is Discord without paying, 25 most email.
pub const LIMITS: [u64; 7] = [1, 5, 10, 25, 50, 100, 500];

/// What a recording file contains.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecordingInfo {
    pub duration: Duration,
    pub size: Size,
    pub fps: f64,
    pub has_sound: bool,
}

pub fn read(ffmpeg: &Path, path: &Path) -> Option<RecordingInfo> {
    crate::facts::read(ffmpeg, path)
}

pub(crate) fn ask(ffmpeg: &Path, path: &Path) -> Option<RecordingInfo> {
    let description = describe(ffmpeg, path)?;
    parse(&description, parse_duration(&description)?)
}

fn parse(description: &str, duration: Duration) -> Option<RecordingInfo> {
    let video = description.lines().find(|line| line.contains("Video:"))?;
    let words = || video.split([' ', ',', '[', ']', '(', ')']).filter(|word| !word.is_empty());
    let side = |text: &str| text.parse().ok().filter(|_| (2..=5).contains(&text.len()) && text.bytes().all(|c| c.is_ascii_digit()));
    let size = words().find_map(|word| {
        let (w, h) = word.split_once('x')?;
        Some(Size::new(side(w)?, side(h)?))
    })?;
    let fps = words().zip(words().skip(1)).find(|(_, unit)| *unit == "fps").and_then(|(number, _)| number.parse().ok());
    Some(RecordingInfo { duration, size, fps: fps.unwrap_or(30.0), has_sound: description.contains("Audio:") })
}

pub struct Plan {
    pub timeline: Timeline,
    pub captions: Vec<Caption>,
    /// The file never gets larger than this, or saving fails.
    pub max_bytes: Option<u64>,
}

/// How much a try gives up to become smaller.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Squeeze {
    scale: f64,
    fps: Option<f64>,
    video: i64,
    sound: i64,
}

const AS_IT_IS: Squeeze = Squeeze { scale: 1.0, fps: None, video: 0, sound: 0 };

/// Saves in the fastest way that gives what was asked for. `progress` gets numbers from 0 to 1.
pub fn save(ffmpeg: &Path, path: &Path, output: &Path, plan: &Plan, letters: &mut dyn Letters, progress: &mut dyn FnMut(f64), cancel: &AtomicBool) -> Result<()> {
    if plan.captions.is_empty() && plan.max_bytes.is_none() && plan.timeline.only_ends_cut() {
        let only = plan.timeline.kept()[0];
        return trim::trim(ffmpeg, path, output, only.from, only.length(), cancel);
    }
    export(ffmpeg, path, output, plan, letters, progress, cancel)
}

/// `output` may be the same file. It is only replaced once the new one is complete.
pub fn export(ffmpeg: &Path, path: &Path, output: &Path, plan: &Plan, letters: &mut dyn Letters, progress: &mut dyn FnMut(f64), cancel: &AtomicBool) -> Result<()> {
    let info = read(ffmpeg, path).ok_or_else(|| Error::new("OddSnap could not open this recording."))?;
    let folder = Folder::new("oddsnap_export_")?;
    let ending = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let made = folder.0.join(format!("result.{ending}"));
    let captions = captions::for_result(&plan.captions, &plan.timeline);
    if !captions.is_empty() {
        if !draws_captions(ffmpeg) {
            return Err(Error::OtherFfmpeg);
        }
        std::fs::write(folder.0.join("captions.ass"), captions::to_ass(&captions, info.size, letters))?;
    }
    let length = plan.timeline.result_length().as_secs_f64();
    if length <= 0.0 {
        return Err(Error::new("There is nothing left to save."));
    }
    let mut encode = |squeeze: Squeeze, from: f64, to: f64| -> Result<()> {
        let passes = if squeeze.video > 0 { 1..=2 } else { 0..=0 };
        for pass in passes {
            let (start, share) = match pass {
                0 => (from, to - from),
                _ => (from + (to - from) / 2.0 * f64::from(pass - 1), (to - from) / 2.0),
            };
            let output = (pass != 1).then_some(made.as_path());
            if Format::of(path) == Format::Gif {
                let args = arguments(path, None, &info, &plan.timeline, !captions.is_empty(), squeeze, 0);
                let fps = squeeze.fps.unwrap_or(info.fps);
                let mut tell = |done: Duration| progress(start + share * (done.as_secs_f64() / length).min(1.0));
                gif::film::make(ffmpeg, &args, Some(&folder.0), &made, squeezed(info.size, squeeze), fps, &mut tell, cancel)?;
                continue;
            }
            let args = Args::new("-progress pipe:1").and(arguments(path, output, &info, &plan.timeline, !captions.is_empty(), squeeze, pass));
            run_quietly(ffmpeg, &args, Some(&folder.0), cancel, |line| {
                if let Some(done) = line.strip_prefix("out_time_us=").and_then(|done| done.parse::<i64>().ok()) {
                    progress(start + share * (done.max(0) as f64 / 1e6 / length).min(1.0));
                }
            })?;
        }
        Ok(())
    };

    // A recording that stays as it is can be measured where it is. It may be gigabytes.
    let mut result = path;
    if !captions.is_empty() || !plan.timeline.is_whole() {
        encode(AS_IT_IS, 0.0, if plan.max_bytes.is_none() { 1.0 } else { 0.5 })?;
        result = &made;
    }
    if let Some(limit) = plan.max_bytes {
        let is_gif = Format::of(path) == Format::Gif;
        let mut size = std::fs::metadata(result)?.len();
        let mut bits = limit as f64 * 8.0 * 0.96 / length;
        let mut squeeze = if is_gif { Some(AS_IT_IS) } else { choose(bits, &info) };
        let mut tries = 0;
        while size > limit {
            if tries == TRIES {
                return Err(Error::TooLong);
            }
            let fits = limit as f64 / size as f64;
            if is_gif {
                squeeze = squeeze.and_then(|last| squeeze_gif(last, &info, fits));
            } else if tries > 0 {
                bits *= (0.95 * fits).min(0.94);
                squeeze = choose(bits, &info);
            }
            encode(squeeze.ok_or(Error::TooLong)?, 0.5, 1.0)?;
            result = &made;
            size = std::fs::metadata(result)?.len();
            tries += 1;
        }
    }

    let temporary = output.with_file_name(format!(".export-{}.{}", unique(), output.extension().unwrap_or_default().to_string_lossy()));
    let copied = std::fs::copy(result, &temporary).and_then(|_| oddsnap_core::patient::rename(&temporary, output));
    let _ = std::fs::remove_file(&temporary);
    copied?;
    progress(1.0);
    Ok(())
}

/// The sharpest picture that is still worth watching at a bitrate, or nothing.
fn choose(bits: f64, info: &RecordingInfo) -> Option<Squeeze> {
    let sound = match bits {
        _ if !info.has_sound => 0,
        b if b > 900_000.0 => 128_000,
        b if b > 250_000.0 => 64_000,
        _ => 32_000,
    };
    let video = bits - sound as f64;
    if video < 24_000.0 {
        return None;
    }
    // Screens compress well, but below this they turn to mush, and a smaller sharp picture reads better.
    const PER_PIXEL: f64 = 0.028;
    let most = if video < 400_000.0 { 12.0 } else if video < 1_200_000.0 { 24.0 } else if video < 3_000_000.0 { 30.0 } else { 60.0 };
    let fps = info.fps.min(most);
    let (w, h) = (f64::from(info.size.w), f64::from(info.size.h));
    let scale = (video / (PER_PIXEL * fps) / (w * h)).sqrt().min(1.0).max((240.0 / w.min(h)).min(1.0));
    let scale = if scale > 0.92 { 1.0 } else { scale };
    Some(Squeeze { scale, fps: (fps < info.fps - 0.5).then_some(fps), video: video as i64, sound })
}

fn squeeze_gif(last: Squeeze, info: &RecordingInfo, mut fits: f64) -> Option<Squeeze> {
    let mut fps = last.fps.unwrap_or(info.fps);
    // Fewer frames first: text stays readable.
    if fps > 12.5 {
        let slower = (fps * fits.max(0.5)).max(10.0);
        fits *= fps / slower;
        fps = slower;
    }
    let scale = last.scale * (fits.sqrt() * 0.94).min(1.0);
    (scale * f64::from(info.size.w.min(info.size.h)) >= 60.0).then_some(Squeeze { scale, fps: Some(fps), ..last })
}

/// Both sides stay even.
fn squeezed(size: Size, squeeze: Squeeze) -> Size {
    if squeeze.scale >= 1.0 {
        return size;
    }
    let even = |side: i32| ((f64::from(side) * squeeze.scale / 2.0).round_ties_even() as i32 * 2).max(2);
    Size::new(even(size.w), even(size.h))
}

/// Without an output it is the first of two passes, which only measures. For a GIF it is what comes before the output.
fn arguments(path: &Path, output: Option<&Path>, info: &RecordingInfo, timeline: &Timeline, captions: bool, squeeze: Squeeze, pass: i32) -> Args {
    let format = Format::of(path);
    let parts = timeline.kept();
    let sound = info.has_sound && format != Format::Gif && pass != 1;
    // Skips what comes before the first part instead of decoding it. The second before it is for sound, which needs what
    // came just before to decode the same, and whole seconds keep the times of all frames exact.
    let origin = (parts[0].from.as_secs_f64() - 1.0).max(0.0).floor();
    let mut args = Args::new("-y");
    if origin > 0.0 {
        args = args.words("-ss").one(number(origin, 4));
    }
    args = args.words("-i").one(path).words("-filter_complex");

    let mut filter = String::new();
    for (i, part) in parts.iter().enumerate() {
        let at = |time: Duration| number(time.as_secs_f64() - origin, 4);
        let (range, speed) = (format!("start={}:end={}", at(part.from), at(part.to)), number(part.speed, 4));
        filter += &format!("[0:v]trim={range},setpts=(PTS-STARTPTS)/{speed}[v{i}];");
        if sound {
            let tempo = if part.speed == 1.0 { String::new() } else { format!(",atempo={speed}") };
            let end = encode::whole_numbers(encode::sound_codec(format));
            filter += &format!("[0:a:0]atrim={range},asetpts=PTS-STARTPTS{tempo},aresample=async=1:first_pts=0{end}[a{i}];");
        }
    }
    for i in 0..parts.len() {
        filter += &format!("[v{i}]");
        if sound {
            filter += &format!("[a{i}]");
        }
    }
    let (count, name) = (i32::from(sound), if sound { "[a]" } else { "" });
    filter += &format!("concat=n={}:v=1:a={count}[joined]{name};[joined]fps={}", parts.len(), number(squeeze.fps.unwrap_or(info.fps), 4));
    // Runs in the folder with the file, because paths in filters are a mess of escapes.
    if captions {
        filter += ",ass=captions.ass";
    }
    if squeeze.scale < 1.0 {
        let size = squeezed(info.size, squeeze);
        filter += &format!(",scale={}:{}:flags=lanczos", size.w, size.h);
    }
    let output = |args: Args| match output {
        Some(output) => args.one(output),
        None => args.words("-f null NUL"),
    };
    if format == Format::Gif {
        return args.one(filter + "[v]").words("-map [v]");
    }

    args = args.one(filter + "[v]").words("-map [v]");
    if sound {
        args = args.words("-map [a] -c:a").one(encode::sound_codec(format));
        if squeeze.sound > 0 {
            args = args.words(&format!("-b:a {}", squeeze.sound));
        }
    }
    let codec = encode::finished_codec(format, squeeze.fps.unwrap_or(info.fps).round_ties_even() as i32, info.size);
    if pass == 0 {
        return output(args.words(&codec));
    }
    // Only the picture: the sound has no first pass to read back.
    output(args.words(&without_quality(&codec)).words(&format!("-b:v {} -pass:v {pass} -passlogfile:v pass", squeeze.video)))
}

/// A fixed quality and a fixed size don't go together, and VP9 can't measure first in the mode for recording live.
fn without_quality(codec: &str) -> String {
    let mut kept = Vec::new();
    let mut words = codec.split_whitespace();
    while let Some(word) = words.next() {
        match word {
            "-crf" | "-b:v" | "-maxrate" | "-bufsize" | "-qp" | "-cq" => _ = words.next(),
            "realtime" => kept.push("good"),
            _ => kept.push(word),
        }
    }
    kept.join(" ")
}

fn copy_name(path: &Path, after: &str) -> PathBuf {
    let name = format!("{}{after}", path.file_stem().unwrap_or_default().to_string_lossy());
    let ending = path.extension().unwrap_or_default().to_string_lossy();
    file_name::available(path.parent().unwrap_or(Path::new("")), &name, &ending)
}

pub fn edited_name(path: &Path) -> PathBuf {
    copy_name(path, "-edited")
}

pub fn small_name(path: &Path) -> PathBuf {
    copy_name(path, "-small")
}

/// Megabytes that "Make smaller" starts with: the largest that fits up to 10, or half of a tiny file.
pub fn first_limit(bytes: u64) -> f64 {
    let fits = LIMITS.into_iter().rfind(|limit| *limit <= 10 && limit * 1_000_000 < bytes);
    fits.map_or_else(|| ((bytes as f64 / 2_000_000.0 * 100.0).round_ties_even() / 100.0).max(0.01), |limit| limit as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encode::finished_codec;

    fn s(seconds: f64) -> Duration {
        Duration::from_secs_f64(seconds)
    }

    #[test]
    fn reads_what_ffmpeg_says() {
        let description = "  Duration: 00:00:18.47, start: 0.000000, bitrate: 6621 kb/s
  Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(progressive), 1280x720 [SAR 1:1 DAR 16:9], 6557 kb/s, 29.97 fps, 30 tbr
  Stream #0:1[0x2](und): Audio: aac (LC)";
        let info = RecordingInfo { duration: s(18.0), size: Size::new(1280, 720), fps: 29.97, has_sound: true };
        assert_eq!(parse(description, s(18.0)), Some(info));
        assert_eq!(parse("Audio only", s(1.0)), None);
    }

    #[test]
    fn a_fixed_size_replaces_a_fixed_quality() {
        assert_eq!(without_quality("-c:v libvpx-vp9 -deadline realtime -crf 30 -b:v 0 -g 60"), "-c:v libvpx-vp9 -deadline good -g 60");
        assert!(!without_quality(&finished_codec(Format::Mp4, 60, Size::new(2560, 1440))).contains("maxrate"));
    }

    #[test]
    fn what_comes_before_the_first_part_is_skipped() {
        for (from, input, range) in [
            (600.5, "-y -ss 599 -i ", "trim=start=1.5:end=5.5"),
            (2.0, "-y -ss 1 -i ", "trim=start=1:end=5"),
            (1.9, "-y -i ", "trim=start=1.9:end=5.9"),
            (0.0, "-y -i ", "trim=start=0:end=4"),
        ] {
            let timeline = Timeline::whole(s(3600.0)).with_start(s(from)).with_end(s(from + 4.0));
            let info = RecordingInfo { duration: timeline.duration, size: Size::new(1280, 720), fps: 30.0, has_sound: true };
            for ending in ["mp4", "gif"] {
                let (path, output) = (format!("made.{ending}"), format!("out.{ending}"));
                let args = arguments(Path::new(&path), Some(Path::new(&output)), &info, &timeline, false, AS_IT_IS, 0).text();
                assert!(args.starts_with(input) && args.contains(&format!("[0:v]{range}")), "{args}");
                assert_eq!(args.contains(&format!("[0:a:0]a{range}")), ending == "mp4");
            }
        }
    }

    #[test]
    fn the_same_words_as_in_csharp() {
        let timeline = Timeline::whole(s(20.0)).split_at(s(5.0)).with_speed(1, 2.0);
        let info = RecordingInfo { duration: s(20.0), size: Size::new(1280, 720), fps: 30.0, has_sound: true };
        let squeeze = Squeeze { scale: 0.5, fps: Some(24.0), video: 500_000, sound: 64_000 };
        let args = |output, pass| arguments(Path::new("a.webm"), output, &info, &timeline, true, squeeze, pass).text();
        let codec = "-c:v libvpx-vp9 -deadline good -cpu-used 4 -row-mt 1 -threads 0 -pix_fmt yuv420p -g 48 -color_range tv -colorspace bt709 -color_primaries bt709 -color_trc bt709 -b:v 500000";
        assert_eq!(
            args(None, 1),
            format!("-y -i a.webm -filter_complex [0:v]trim=start=0:end=5,setpts=(PTS-STARTPTS)/1[v0];[0:v]trim=start=5:end=20,setpts=(PTS-STARTPTS)/2[v1];[v0][v1]concat=n=2:v=1:a=0[joined];[joined]fps=24,ass=captions.ass,scale=640:360:flags=lanczos[v] -map [v] {codec} -pass:v 1 -passlogfile:v pass -f null NUL")
        );
        assert_eq!(
            args(Some(Path::new("o.webm")), 2),
            format!("-y -i a.webm -filter_complex [0:v]trim=start=0:end=5,setpts=(PTS-STARTPTS)/1[v0];[0:a:0]atrim=start=0:end=5,asetpts=PTS-STARTPTS,aresample=async=1:first_pts=0[a0];[0:v]trim=start=5:end=20,setpts=(PTS-STARTPTS)/2[v1];[0:a:0]atrim=start=5:end=20,asetpts=PTS-STARTPTS,atempo=2,aresample=async=1:first_pts=0[a1];[v0][a0][v1][a1]concat=n=2:v=1:a=1[joined][a];[joined]fps=24,ass=captions.ass,scale=640:360:flags=lanczos[v] -map [v] -map [a] -c:a libopus -b:a 64000 {codec} -pass:v 2 -passlogfile:v pass o.webm")
        );
    }

    #[test]
    fn less_room_gives_up_quality_then_pictures_then_pixels() {
        let info = RecordingInfo { duration: s(20.0), size: Size::new(1920, 1080), fps: 60.0, has_sound: true };
        assert_eq!(choose(20e6, &info), Some(Squeeze { scale: 1.0, fps: None, video: 19_872_000, sound: 128_000 }));
        let less = choose(1e6, &info).unwrap();
        assert_eq!((less.fps, less.sound), (Some(24.0), 128_000));
        assert!(less.scale < 0.92);
        let least = choose(60_000.0, &info).unwrap();
        assert_eq!((least.fps, least.sound, (least.scale * 1080.0).round()), (Some(12.0), 32_000, 240.0));
        assert_eq!(choose(50_000.0, &info), None);
        let gif = squeeze_gif(AS_IT_IS, &info, 0.5).unwrap();
        assert_eq!(gif.fps, Some(30.0));
        assert_eq!(squeeze_gif(Squeeze { scale: 0.05, ..gif }, &info, 0.5), None);
    }

    #[test]
    fn making_it_smaller_starts_with_something_useful() {
        assert_eq!([60_000_000, 6_000_000, 900_000, 4_000].map(first_limit), [10.0, 5.0, 0.45, 0.01]);
    }
}
