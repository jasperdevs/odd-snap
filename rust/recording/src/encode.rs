//! How FFmpeg is told to make each format.

use crate::ffmpeg::{number, Args};
use crate::{Format, Size};
use std::path::{Path, PathBuf};
use std::time::Duration;

const H264_QUALITY: i32 = 15;
const VP9_QUALITY: i32 = 22;
/// Players assume these colors for HD video, and FFmpeg's own default differs. Newer ones only write down what the
/// pictures themselves say, so those are marked as well.
const COLOR_TAGS: &str = "setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709";
const COLOR_FILTER: &str = "scale=out_color_matrix=bt709:out_range=tv:flags=accurate_rnd+full_chroma_int,format=yuv420p";
const COLOR_ARGS: &str = "-color_range tv -colorspace bt709 -color_primaries bt709 -color_trc bt709";

fn keyframes(fps: i32) -> i32 {
    fps.clamp(1, 240) * 2
}

/// `live` is while recording, when keeping up matters more than the smallest file.
fn h264(fps: i32, live: bool, nv12: bool) -> String {
    let (preset, pixels) = (if live { "veryfast" } else { "faster" }, if nv12 { "nv12" } else { "yuv420p" });
    format!("-c:v libx264 -preset {preset} -profile:v high -crf {H264_QUALITY} -pix_fmt {pixels} -g {} -threads 0 {COLOR_ARGS}", keyframes(fps))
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

/// What a recording is made with. `nv12` is for pictures that already have the colors of the video.
pub fn recording_codec(format: Format, fps: i32, input: Size, output: Size, nv12: bool) -> Args {
    let mut filters = Vec::new();
    if output != input {
        filters.push(format!("scale={}:{}:flags=lanczos+accurate_rnd+full_chroma_int", output.w, output.h));
    }
    if output.w % 2 != 0 || output.h % 2 != 0 {
        filters.push("crop=floor(iw/2)*2:floor(ih/2)*2:0:0".into()); // these formats need even sides, and a black line would show
    }
    // First, or FFmpeg takes the colors for those of standard video and changes them.
    filters.push(if nv12 { COLOR_TAGS.into() } else { format!("{COLOR_FILTER},{COLOR_TAGS}") });
    // Repeats the picture where one was missed, after the slow steps.
    filters.push(format!("fps={fps}:start_time=0"));

    let codec = match format {
        Format::WebM => vp9(fps, true),
        _ => h264(fps, true, nv12) + &limit_rate(output, fps),
    };
    let args = Args::new(&codec).words("-vf").one(filters.join(","));
    // In pieces, so a crash or power cut costs a few seconds and not all of it.
    if matches!(format, Format::WebM | Format::Mkv) { args } else { args.words("-movflags +frag_keyframe+empty_moov+default_base_moof -flush_packets 1") }
}

/// What a finished recording is encoded with again. The size keeps it from getting larger than it was.
pub fn finished_codec(format: Format, fps: i32, size: Size) -> String {
    match format {
        Format::WebM => vp9(fps, false),
        Format::Mkv => h264(fps, false, false) + &limit_rate(size, fps),
        _ => h264(fps, false, false) + &limit_rate(size, fps) + " -movflags +faststart",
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

pub fn recording(format: Format, fps: i32, input: Size, output: Size, nv12: bool, path: &Path) -> Args {
    Args::new("-y -f matroska -i pipe:0").and(recording_codec(format, fps, input, output, nv12)).one(path)
}

/// Joins picture and sound.
pub fn join(video: &Path, sounds: &[PathBuf], output: &Path, codec: &str, length: Duration) -> Args {
    let length = number(length.as_secs_f64(), 3);
    let inputs = sounds.iter().fold(Args::new("-y -i").one(video), |args, sound| args.words("-i").one(sound));
    let end = whole_numbers(codec);
    let filter = if sounds.len() == 1 {
        format!("[1:a]apad,atrim=0:{length}{end}[a]")
    } else {
        // Mixing halves both, so they are doubled again. Both last until the end, or the other would jump in volume.
        format!("[1:a]apad[d];[2:a]apad[m];[d][m]amix=inputs=2:dropout_transition=0,volume=2,alimiter=limit=0.95:level=disabled,atrim=0:{length}{end}[a]")
    };
    let args = inputs.words("-filter_complex").one(filter).words("-c:v copy -c:a").one(codec).words("-map 0:v -map [a]");
    let is_mp4 = output.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("mp4"));
    (if is_mp4 { args.words("-movflags +faststart") } else { args }).one(output)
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

    #[test]
    fn the_same_words_as_in_csharp() {
        let colors = "-color_range tv -colorspace bt709 -color_primaries bt709 -color_trc bt709";
        let filter = "scale=out_color_matrix=bt709:out_range=tv:flags=accurate_rnd+full_chroma_int,format=yuv420p,setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709,fps=60:start_time=0";
        assert_eq!(
            recording(Format::Mp4, 60, HD, HD, false, Path::new("a b.mp4")).text(),
            format!("-y -f matroska -i pipe:0 -c:v libx264 -preset veryfast -profile:v high -crf 15 -pix_fmt yuv420p -g 120 -threads 0 {colors} -maxrate 19906560 -bufsize 39813120 -vf {filter} -movflags +frag_keyframe+empty_moov+default_base_moof -flush_packets 1 a b.mp4")
        );
        assert_eq!(
            recording(Format::WebM, 60, HD, HD, false, Path::new("a.webm")).text(),
            format!("-y -f matroska -i pipe:0 -c:v libvpx-vp9 -deadline realtime -cpu-used 8 -row-mt 1 -threads 0 -crf 22 -b:v 0 -pix_fmt yuv420p -g 120 {colors} -vf {filter} a.webm")
        );
        assert!(!recording(Format::Mkv, 60, HD, HD, false, Path::new("a.mkv")).text().contains("movflags"));
        let small = recording_codec(Format::Mp4, 60, HD, output_size(HD, 720), false).text();
        assert!(small.contains("-vf scale=1280:720:flags=lanczos+accurate_rnd+full_chroma_int,scale=out_color_matrix"));
        assert_eq!(
            recording(Format::Mkv, 30, HD, HD, true, Path::new("a.mkv")).text(),
            format!("-y -f matroska -i pipe:0 -c:v libx264 -preset veryfast -profile:v high -crf 15 -pix_fmt nv12 -g 60 -threads 0 {colors} -maxrate 9953280 -bufsize 19906560 -vf {} a.mkv", "setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709,fps=30:start_time=0")
        );
        assert!(finished_codec(Format::Mp4, 30, HD).ends_with("-movflags +faststart") && finished_codec(Format::Mp4, 30, HD).contains("-preset faster"));
    }

    #[test]
    fn sound_is_joined_as_in_csharp() {
        let (video, output) = (Path::new("v.mp4"), Path::new("o.mp4"));
        let length = Duration::from_millis(2500);
        assert_eq!(
            join(video, &["d.wav".into()], output, "aac", length).text(),
            "-y -i v.mp4 -i d.wav -filter_complex [1:a]apad,atrim=0:2.5,aformat=sample_fmts=s16[a] -c:v copy -c:a aac -map 0:v -map [a] -movflags +faststart o.mp4"
        );
        assert_eq!(
            join(Path::new("v.webm"), &["d.wav".into(), "m.wav".into()], Path::new("o.webm"), "libopus", length).text(),
            "-y -i v.webm -i d.wav -i m.wav -filter_complex [1:a]apad[d];[2:a]apad[m];[d][m]amix=inputs=2:dropout_transition=0,volume=2,alimiter=limit=0.95:level=disabled,atrim=0:2.5[a] -c:v copy -c:a libopus -map 0:v -map [a] o.webm"
        );
        assert_eq!(
            repair(video, output, "C", Format::Mp4, length, Duration::from_secs(1), true).text(),
            "-y -i v.mp4 -filter_complex [0:v]tpad=stop_mode=clone:stop_duration=1.5,trim=duration=2.5[v];[0:a]apad,atrim=0:2.5,aformat=sample_fmts=s16[a] -map [v] -map [a] C -c:a aac o.mp4"
        );
    }

    #[test]
    fn odd_sizes_are_cut_instead_of_getting_a_black_line() {
        let odd = Size::new(2560, 1439);
        let args = recording_codec(Format::Mp4, 60, odd, odd, false).text();
        assert!(!args.contains("pad=") && args.contains("crop=floor(iw/2)*2:floor(ih/2)*2"));
    }

    #[test]
    fn the_size_of_a_recording_has_a_limit() {
        let large = Size::new(2560, 1440);
        assert!(recording_codec(Format::Mp4, 60, large, large, false).text().contains("-maxrate 35389440 -bufsize 70778880"));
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
