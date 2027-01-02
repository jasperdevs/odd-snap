//! How FFmpeg is told to make each format.

use crate::ffmpeg::{number, Args};
use crate::{Format, Size};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

const H264_QUALITY: i32 = 15;
/// Nobody sees a difference to the one above. Files are up to a fourth larger, and with much motion smaller.
const NVIDIA_QUALITY: i32 = 24;
const MOST_THREADS: usize = 14;
const VP9_QUALITY: i32 = 22;
/// Players assume these colors for HD video, and FFmpeg's own default differs. Newer ones only write down what the
/// pictures themselves say, so those are marked as well.
const COLOR_TAGS: &str = "setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709";
const COLOR_ARGS: &str = "-color_range tv -colorspace bt709 -color_primaries bt709 -color_trc bt709";

fn keyframes(fps: i32) -> i32 {
    fps.clamp(1, 240) * 2
}

/// `live` is while recording, when keeping up matters more than the smallest file.
fn h264(fps: i32, live: bool) -> String {
    let (preset, pixels) = if live { ("veryfast", "nv12") } else { ("faster", "yuv420p") };
    // While it records, each thread keeps some pictures. By itself it takes 30 of them on a computer with 20 processors,
    // which needs twice the memory and keeps up no better.
    let threads = if live { std::thread::available_parallelism().map_or(0, |all| all.get() * 3 / 2).min(MOST_THREADS) } else { 0 };
    format!("-c:v libx264 -preset {preset} -profile:v high -crf {H264_QUALITY} -pix_fmt {pixels} -g {} -threads {threads} {COLOR_ARGS}", keyframes(fps))
}

/// What makes the picture of an MP4 or MKV while it is recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoder {
    /// The processor, which every computer can do.
    X264,
    /// A card of NVIDIA.
    Nvidia(Nvidia),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nvidia {
    /// Through Direct3D, which is ready much sooner than what it does by itself.
    direct3d: bool,
    /// Older cards can't look ahead at pictures.
    ahead: bool,
}

impl Encoder {
    /// From the best to what older cards can do.
    const CARDS: [Encoder; 4] = [
        Encoder::Nvidia(Nvidia { direct3d: true, ahead: true }),
        Encoder::Nvidia(Nvidia { direct3d: false, ahead: true }),
        Encoder::Nvidia(Nvidia { direct3d: true, ahead: false }),
        Encoder::Nvidia(Nvidia { direct3d: false, ahead: false }),
    ];

    /// What comes before the input.
    fn device(self) -> &'static str {
        if matches!(self, Encoder::Nvidia(Nvidia { direct3d: true, .. })) { "-init_hw_device d3d11va" } else { "" }
    }

    fn h264(self, fps: i32) -> String {
        let Encoder::Nvidia(Nvidia { ahead, .. }) = self else { return h264(fps, true) };
        let ahead = if ahead { " -bf 2 -b_ref_mode middle" } else { " -bf 0" };
        format!(
            "-c:v h264_nvenc -preset p5 -tune hq -profile:v high -rc vbr -cq {NVIDIA_QUALITY} -b:v 0{ahead} -pix_fmt nv12 -g {} {COLOR_ARGS}",
            keyframes(fps)
        )
    }

    /// The sides of a picture that the cards can do. Others are for the processor.
    fn fits(self, size: Size) -> bool {
        self == Encoder::X264 || [size.w, size.h].into_iter().all(|side| (160..=4096).contains(&side))
    }
}

/// Makes a very short video of nothing, to see whether it works here.
fn test(encoder: Encoder) -> Args {
    let size = Size::new(640, 360);
    let codec = encoder.h264(60) + &limit_rate(size, 60);
    Args::new("-hide_banner -nostdin").words(encoder.device()).words("-f lavfi -i color=black:s=640x360:r=60,format=nv12 -frames:v 4").words(&codec).words("-f null -")
}

type Known = Vec<(PathBuf, Option<std::time::SystemTime>, Option<Encoder>)>;
static KNOWN: Mutex<Known> = Mutex::new(Vec::new());

/// Finds out which encoder this FFmpeg can use on this computer. It takes a moment, so not for the thread of a window.
/// Also makes the first recording start sooner, because FFmpeg and the driver are in memory then.
pub fn prepare(ffmpeg: &Path) {
    let changed = std::fs::metadata(ffmpeg).and_then(|file| file.modified()).ok();
    {
        let mut known = KNOWN.lock().unwrap();
        if known.iter().any(|(path, when, _)| path == ffmpeg && *when == changed) {
            return;
        }
        known.retain(|(path, ..)| path != ffmpeg);
        known.push((ffmpeg.to_owned(), changed, None));
    }
    let works = |encoder: &Encoder| crate::ffmpeg::run(ffmpeg, &test(*encoder), Some(Duration::from_secs(10))).is_ok_and(|result| result.is_good());
    let found = if may_have_card() { Encoder::CARDS.into_iter().filter(|card| cfg!(windows) || card.device().is_empty()).find(works) } else { None };
    if let Some(known) = KNOWN.lock().unwrap().iter_mut().find(|(path, ..)| path == ffmpeg) {
        known.2 = Some(found.unwrap_or(Encoder::X264));
    }
}

/// Without the driver there is nothing to ask FFmpeg.
fn may_have_card() -> bool {
    if cfg!(windows) {
        let windows = std::env::var_os("SystemRoot").map_or_else(|| r"C:\Windows".into(), PathBuf::from);
        windows.join(r"System32\nvEncodeAPI64.dll").exists()
    } else {
        cfg!(target_os = "linux") && Path::new("/proc/driver/nvidia/version").exists()
    }
}

/// The best one for pictures of this size, as far as `prepare` knows by now.
pub fn encoder(ffmpeg: &Path, size: Size) -> Encoder {
    let known = KNOWN.lock().unwrap().iter().find(|(path, ..)| path == ffmpeg).and_then(|(.., found)| *found);
    known.filter(|encoder| encoder.fits(size)).unwrap_or(Encoder::X264)
}

fn vp9(fps: i32, live: bool) -> String {
    let speed = if live { 8 } else { 4 };
    format!(
        "-c:v libvpx-vp9 -deadline realtime -cpu-used {speed} -row-mt 1 -threads 0 -crf {VP9_QUALITY} -b:v 0 -pix_fmt yuv420p -g {} {COLOR_ARGS}",
        keyframes(fps)
    )
}

/// Windows and text stay far below this. A game or a film would otherwise become a gigabyte a minute.
pub fn limit_rate(size: Size, fps: i32) -> String {
    if size.is_empty() {
        return String::new();
    }
    let rate = ((f64::from(size.w) * f64::from(size.h) * f64::from(fps.max(1)) * 0.16) as i64).max(8_000_000);
    format!(" -maxrate {rate} -bufsize {}", rate * 2)
}

/// What a recording is made with. The pictures have the colors of the video already, and even sides.
pub fn recording_codec(format: Format, fps: i32, input: Size, output: Size, encoder: Encoder) -> Args {
    // First, or FFmpeg takes the colors for those of standard video and changes them.
    let mut filters = vec![COLOR_TAGS.to_owned()];
    if output != input {
        filters.push(format!("scale={}:{}:flags=lanczos+accurate_rnd+full_chroma_int", output.w, output.h));
    }
    // Repeats the picture where one was missed, after the slow steps.
    filters.push(format!("fps={fps}:start_time=0"));

    let codec = match format {
        Format::WebM => vp9(fps, true),
        _ => encoder.h264(fps) + &limit_rate(output, fps),
    };
    let args = Args::new(&codec).words("-vf").one(filters.join(","));
    // In pieces, so a crash or power cut costs a few seconds and not all of it.
    if matches!(format, Format::WebM | Format::Mkv) { args } else { args.words("-movflags +frag_keyframe+empty_moov+default_base_moof -flush_packets 1") }
}

/// What a finished recording is encoded with again. The size keeps it from getting larger than it was.
pub fn finished_codec(format: Format, fps: i32, size: Size) -> String {
    match format {
        Format::WebM => vp9(fps, false),
        Format::Mkv => h264(fps, false) + &limit_rate(size, fps),
        _ => h264(fps, false) + &limit_rate(size, fps) + " -movflags +faststart",
    }
}

pub fn sound_codec(format: Format) -> &'static str {
    if format == Format::WebM { "libopus" } else { "aac" }
}

/// For the end of a filter for sound. The AAC of some FFmpegs of 2026 never ends when the sound fades to almost nothing, as it
/// does around a silence that was encoded before. In whole numbers that is nothing at all.
pub fn whole_numbers(codec: &str) -> &'static str {
    if codec == "aac" { ",aformat=sample_fmts=s16" } else { "" }
}

/// With this many sounds after the picture. They are mixed.
pub fn recording(format: Format, fps: i32, input: Size, output: Size, encoder: Encoder, sounds: usize, path: &Path) -> Args {
    let encoder = if format == Format::WebM { Encoder::X264 } else { encoder };
    let args = Args::new("-y").words(encoder.device()).words("-f matroska -i pipe:0 -map 0:v");
    let args = if sounds == 0 { args } else { args.words("-filter_complex").one(mix(sounds, sound_codec(format))).words("-map [a] -c:a").one(sound_codec(format)) };
    args.and(recording_codec(format, fps, input, output, encoder)).one(path)
}

fn mix(sounds: usize, codec: &str) -> String {
    // The times that come with it are rounded, and there are no gaps in it.
    let (times, end) = ("asetpts=N/SR/TB", whole_numbers(codec));
    if sounds == 1 {
        return format!("[0:a:0]{times}{end}[a]");
    }
    // Mixing halves both, so they are doubled again.
    format!("[0:a:0]{times}[d];[0:a:1]{times}[m];[d][m]amix=inputs=2:dropout_transition=0,volume=2,alimiter=limit=0.95:level=disabled{end}[a]")
}

/// The usual layout, which some players and editors need. `sound` is whether there is any to keep.
pub fn finish(video: &Path, output: &Path, sound: bool) -> Args {
    let args = Args::new("-y -i").one(video).words(if sound { "-map 0" } else { "-map 0:v" }).words("-c copy");
    (if Format::of(output) == Format::Mp4 { args.words("-movflags +faststart") } else { args }).one(output)
}

/// Joins what was recorded until the graphics card failed, and what came after it. `seam` is where that was.
pub fn join(first: &Path, second: &Path, output: &Path, codec: &str, format: Format, seam: Duration, sound: bool) -> Args {
    let seam = number(seam.as_secs_f64(), 3);
    let mut filter = format!("[0:v]tpad=stop_mode=clone:stop_duration={seam},trim=duration={seam},setpts=PTS-STARTPTS[v0];");
    if sound {
        filter += &format!("[0:a]apad,atrim=0:{seam}[a0];[v0][a0][1:v][1:a]concat=n=2:v=1:a=1[v][a1];[a1]anull{}[a]", whole_numbers(sound_codec(format)));
    } else {
        filter += "[v0][1:v]concat=n=2:v=1:a=0[v]";
    }
    let args = Args::new("-y -i").one(first).words("-i").one(second).words("-filter_complex").one(filter).words("-map [v]").words(codec);
    (if sound { args.words("-map [a] -c:a").one(sound_codec(format)) } else { args }).one(output)
}

/// Makes a video as long as it should be.
pub fn repair(video: &Path, output: &Path, codec: &str, format: Format, wanted: Duration, actual: Duration, sound: bool) -> Args {
    let (length, missing) = (number(wanted.as_secs_f64(), 3), number(wanted.saturating_sub(actual).as_secs_f64(), 3));
    let picture = format!("tpad=stop_mode=clone:stop_duration={missing},trim=duration={length}");
    let args = Args::new("-y -i").one(video);
    if !sound {
        return args.words("-vf").one(picture).words(codec).one(output);
    }
    args.words("-filter_complex")
        .one(format!("[0:v]{picture}[v];[0:a]apad,atrim=0:{length}{}[a]", whole_numbers(sound_codec(format))))
        .words("-map [v] -map [a]")
        .words(codec)
        .words("-c:a")
        .one(sound_codec(format))
        .one(output)
}

/// Video in the size that is asked for: only ever smaller, and then with even sides.
pub fn output_size(input: Size, max_height: i32) -> Size {
    if max_height <= 0 || input.h <= max_height {
        return input;
    }
    let w = (f64::from(input.w) * (f64::from(max_height) / f64::from(input.h))) as i32;
    Size::new((w / 2 * 2).max(2), (max_height / 2 * 2).max(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: Size = Size::new(1920, 1080);

    const CARD: Encoder = Encoder::CARDS[0];

    #[test]
    fn a_recording_is_made_in_one_go() {
        let colors = "-color_range tv -colorspace bt709 -color_primaries bt709 -color_trc bt709";
        let filter = "setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709,fps=60:start_time=0";
        let alone = recording(Format::Mp4, 60, HD, HD, Encoder::X264, 0, Path::new("a b.mp4")).text();
        let threads: usize = alone.split_once("-threads ").unwrap().1.split_once(' ').unwrap().0.parse().unwrap();
        assert!((1..=MOST_THREADS).contains(&threads));
        assert_eq!(
            alone,
            format!("-y -f matroska -i pipe:0 -map 0:v -c:v libx264 -preset veryfast -profile:v high -crf 15 -pix_fmt nv12 -g 120 -threads {threads} {colors} -maxrate 19906560 -bufsize 39813120 -vf {filter} -movflags +frag_keyframe+empty_moov+default_base_moof -flush_packets 1 a b.mp4")
        );
        assert_eq!(
            recording(Format::WebM, 60, HD, HD, CARD, 1, Path::new("a.webm")).text(),
            format!("-y -f matroska -i pipe:0 -map 0:v -filter_complex [0:a:0]asetpts=N/SR/TB[a] -map [a] -c:a libopus -c:v libvpx-vp9 -deadline realtime -cpu-used 8 -row-mt 1 -threads 0 -crf 22 -b:v 0 -pix_fmt yuv420p -g 120 {colors} -vf {filter} a.webm")
        );
        let both = recording(Format::Mkv, 60, HD, HD, CARD, 2, Path::new("a.mkv")).text();
        assert!(both.contains("h264_nvenc") && both.contains("-maxrate 19906560") && !both.contains("movflags"));
        assert!(both.contains("[0:a:0]asetpts=N/SR/TB[d];[0:a:1]asetpts=N/SR/TB[m];[d][m]amix=inputs=2:dropout_transition=0,volume=2,alimiter=limit=0.95:level=disabled,aformat=sample_fmts=s16[a] -map [a] -c:a aac"));
        let small = recording_codec(Format::Mp4, 60, HD, output_size(HD, 720), Encoder::X264).text();
        assert!(small.contains("color_trc=bt709,scale=1280:720:flags=lanczos+accurate_rnd+full_chroma_int,fps=60"));
        assert!(finished_codec(Format::Mp4, 30, HD).ends_with("-movflags +faststart") && finished_codec(Format::Mp4, 30, HD).contains("-preset faster"));
    }

    #[test]
    fn a_card_only_gets_what_it_can_do() {
        for (w, h, expected) in [(2560, 1440, true), (4098, 1440, false), (200, 100, false)] {
            assert_eq!((CARD.fits(Size::new(w, h)), Encoder::X264.fits(Size::new(w, h))), (expected, true));
        }
        // Nobody asked about this one.
        assert_eq!(encoder(Path::new("no ffmpeg"), HD), Encoder::X264);
    }

    #[test]
    fn what_is_finished_gets_the_usual_layout() {
        let (video, output) = (Path::new("v.mp4"), Path::new("o.mp4"));
        let length = Duration::from_millis(2500);
        assert_eq!(finish(video, output, true).text(), "-y -i v.mp4 -map 0 -c copy -movflags +faststart o.mp4");
        assert_eq!(finish(Path::new("v.mkv"), Path::new("o.mkv"), false).text(), "-y -i v.mkv -map 0:v -c copy o.mkv");
        assert_eq!(
            repair(video, output, "C", Format::Mp4, length, Duration::from_secs(1), true).text(),
            "-y -i v.mp4 -filter_complex [0:v]tpad=stop_mode=clone:stop_duration=1.5,trim=duration=2.5[v];[0:a]apad,atrim=0:2.5,aformat=sample_fmts=s16[a] -map [v] -map [a] C -c:a aac o.mp4"
        );
    }

    #[test]
    fn the_size_of_a_recording_has_a_limit() {
        let large = Size::new(2560, 1440);
        assert!(recording_codec(Format::Mp4, 60, large, large, Encoder::X264).text().contains("-maxrate 35389440 -bufsize 70778880"));
        assert_eq!(limit_rate(Size::new(320, 200), 30), " -maxrate 8000000 -bufsize 16000000");
        assert_eq!(limit_rate(Size::default(), 30), "");
    }

    #[test]
    fn a_limit_on_the_height_only_makes_it_smaller() {
        assert_eq!(output_size(HD, 0), HD);
        assert_eq!(output_size(HD, 1080), HD);
        assert_eq!(output_size(HD, 480), Size::new(852, 480));
        assert_eq!(output_size(Size::new(1, 2000), 480), Size::new(2, 480));
    }
}
