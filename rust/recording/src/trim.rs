//! Cuts the start and end off finished recordings.

use crate::export::{self, RecordingInfo};
use crate::ffmpeg::{number, run_quietly, Args};
use crate::{encode, is_filled, unique, Error, Format, Result};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

/// Less than this is not worth calling a recording, so automatic trimming leaves those alone.
const SHORTEST: Duration = Duration::from_millis(500);

/// Start and length of what to keep, or nothing when too little would be left.
pub fn automatic(duration: Duration, start: f64, end: f64) -> Option<(Duration, Duration)> {
    let seconds = |value: f64| Duration::try_from_secs_f64(value.max(0.0)).unwrap_or_default();
    let length = duration.checked_sub(seconds(start) + seconds(end))?;
    (length >= SHORTEST && length < duration).then_some((seconds(start), length))
}

pub fn arguments(path: &Path, output: &Path, start: Duration, length: Duration, info: Option<&RecordingInfo>) -> Args {
    let args = Args::new("-y -ss")
        .one(number(start.as_secs_f64(), 3))
        .words("-t")
        .one(number(length.as_secs_f64(), 3))
        .words("-i")
        .one(path);
    let format = Format::of(path);
    if format == Format::Gif {
        let colors = "split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=sierra2_4a:diff_mode=rectangle";
        return args.words("-filter_complex").one(colors).one(output);
    }
    let args = args.words("-map 0:v:0 -map 0:a?");
    // Video can only be cut without encoding it again at its few complete frames, but the first frame is one.
    if start.is_zero() {
        return args.words("-c copy").one(output);
    }
    let fps = info.map_or(30.0, |info| info.fps).round_ties_even() as i32;
    let size = info.map(|info| info.size).unwrap_or_default();
    let sound = encode::sound_codec(format);
    let args = args.words(&encode::finished_codec(format, fps, size)).words("-c:a").one(sound);
    match encode::whole_numbers(sound).strip_prefix(',') {
        Some(filter) => args.words("-af").one(filter).one(output),
        None => args.one(output),
    }
}

/// `output` may be the same file. It is only replaced once the new one is complete.
pub fn trim(ffmpeg: &Path, path: &Path, output: &Path, start: Duration, length: Duration, cancel: &AtomicBool) -> Result<()> {
    let made = output.with_file_name(format!(".trim-{}.{}", unique(), path.extension().unwrap_or_default().to_string_lossy()));
    let info = if start.is_zero() { None } else { export::read(ffmpeg, path) };
    let result = run_quietly(ffmpeg, &arguments(path, &made, start, length, info.as_ref()), None, cancel, |_| ()).and_then(|()| {
        if !is_filled(&made) {
            return Err(Error::new("FFmpeg made no file."));
        }
        Ok(oddsnap_core::patient::rename(&made, output)?)
    });
    let _ = std::fs::remove_file(&made);
    result
}

/// Small pictures of the whole recording, for looking through it: `00001.jpg` and so on in `folder`. They can be used
/// while the rest is still being made.
pub fn make_pictures(ffmpeg: &Path, path: &Path, folder: &Path, per_second: f64, width: i32, cancel: &AtomicBool) -> Result<()> {
    run_quietly(ffmpeg, &picture_arguments(path, folder, per_second, width), None, cancel, |_| ())
}

fn picture_arguments(path: &Path, folder: &Path, per_second: f64, width: i32) -> Args {
    let pattern: PathBuf = folder.join("%05d.jpg");
    Args::new("-y -i")
        .one(path)
        .words("-an -vf")
        .one(format!("fps={},scale='min({width},iw)':-2", number(per_second, 4)))
        .words("-q:v 4")
        .one(pattern)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(seconds: f64) -> Duration {
        Duration::from_secs_f64(seconds)
    }

    #[test]
    fn cuts_both_ends_unless_too_little_is_left() {
        assert_eq!(automatic(s(10.0), 1.0, 2.0), Some((s(1.0), s(7.0))));
        for (duration, start, end) in [(2.0, 1.0, 1.0), (2.3, 1.0, 1.0), (10.0, 0.0, 0.0), (1.0, 5.0, 5.0), (10.0, f64::NAN, -3.0)] {
            assert_eq!(automatic(s(duration), start, end), None);
        }
    }

    #[test]
    fn only_cutting_the_end_does_not_encode_again() {
        let args = |ending: &str, start: f64| {
            arguments(Path::new(&format!("a.{ending}")), Path::new(&format!("b.{ending}")), s(start), s(5.0), None).text()
        };
        assert_eq!(args("mp4", 0.0), "-y -ss 0 -t 5 -i a.mp4 -map 0:v:0 -map 0:a? -c copy b.mp4");
        assert!(args("mp4", 1.0).contains("-c:v libx264 -preset faster") && args("mp4", 1.0).ends_with("-movflags +faststart -c:a aac -af aformat=sample_fmts=s16 b.mp4"));
        assert!(args("webm", 1.0).contains("libvpx-vp9") && args("webm", 1.0).ends_with("-c:a libopus b.webm"));
        assert!(args("gif", 0.0).contains("palettegen"));
        assert_eq!(
            picture_arguments(Path::new("a.mp4"), Path::new("x"), 1.5, 160).text().replace('\\', "/"),
            "-y -i a.mp4 -an -vf fps=1.5,scale='min(160,iw)':-2 -q:v 4 x/%05d.jpg"
        );
    }
}
