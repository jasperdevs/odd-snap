//! One recording from start to finish, whatever its format.

use crate::captions::Letters;
use crate::clock::Clock;
use crate::export::{self, Plan};
use crate::gif::{self, GifOptions, GifRecorder};
use crate::settings::RecordingSettings;
use crate::source::Sources;
use crate::speech::{self, Listener};
use crate::timeline::Timeline;
use crate::video::{self, VideoOptions, VideoRecorder};
use crate::{ffmpeg, player, trim, Event, Format, Report, Result, Size};
use oddsnap_core::image::Image;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

/// The sound that says a recording starts must not be in it.
pub const WARM_UP: Duration = Duration::from_millis(260);
/// The very first picture of a video is often still empty.
const PREVIEW_AT: Duration = Duration::from_millis(400);
const PREVIEW_WIDTH: i32 = 480;

pub struct What {
    pub path: PathBuf,
    pub format: Format,
    pub size: Size,
}

pub struct Done {
    pub path: PathBuf,
    /// For the preview.
    pub picture: Option<Image>,
    /// FFmpeg stopped before the recording did, so only the first part is there.
    pub ended_early: bool,
}

enum Kind {
    Gif(GifRecorder),
    Video(VideoRecorder),
}

pub struct Session {
    kind: Kind,
    ffmpeg: Option<PathBuf>,
    path: PathBuf,
    trim: (f64, f64),
    report: Report,
}

impl Session {
    /// Only a GIF works without FFmpeg. It never has sound or a camera.
    pub fn start(ffmpeg: Option<PathBuf>, what: What, settings: &RecordingSettings, sources: Sources, clock: Arc<dyn Clock>, report: Report) -> Result<Self> {
        let What { path, format, size } = what;
        let fps = settings.fps(format);
        let kind = if format == Format::Gif {
            let options = GifOptions { size, fps, longest: gif::LONGEST, warm_up: WARM_UP, trim: settings.trim };
            Kind::Gif(GifRecorder::start(ffmpeg.clone(), options, sources.frames, clock, report.clone())?)
        } else {
            let program = ffmpeg.as_deref().ok_or_else(|| crate::Error::new("Video recording needs FFmpeg"))?;
            let options = VideoOptions { size, format, fps, longest: video::LONGEST, max_height: settings.max_height, warm_up: WARM_UP };
            Kind::Video(VideoRecorder::start(program, &path, options, sources, clock, report.clone())?)
        };
        Ok(Self { kind, ffmpeg, path, trim: settings.trim, report })
    }

    /// False when it ended by itself, and only has to be finished.
    pub fn is_recording(&self) -> bool {
        match &self.kind {
            Kind::Gif(gif) => gif.is_recording(),
            Kind::Video(video) => video.is_recording(),
        }
    }

    pub fn is_paused(&self) -> bool {
        match &self.kind {
            Kind::Gif(gif) => gif.is_paused(),
            Kind::Video(video) => video.is_paused(),
        }
    }

    pub fn set_paused(&self, paused: bool) {
        match &self.kind {
            Kind::Gif(gif) => gif.set_paused(paused),
            Kind::Video(video) => video.set_paused(paused),
        }
    }

    pub fn elapsed(&self) -> Duration {
        match &self.kind {
            Kind::Gif(gif) => gif.elapsed(),
            Kind::Video(video) => video.elapsed(),
        }
    }

    /// `paused` is that word in the language of the user.
    pub fn status(&self, paused: &str) -> String {
        status(self.elapsed(), self.is_paused().then_some(paused))
    }

    pub fn discard(self) {
        match self.kind {
            Kind::Gif(gif) => gif.discard(),
            Kind::Video(video) => video.discard(),
        }
    }

    /// Takes a while, so not for the thread of a window.
    pub fn finish(self) -> Result<Done> {
        let result = match self.kind {
            Kind::Gif(gif) => gif.finish(&self.path).map(|(picture, ended_early)| Done { path: self.path.clone(), picture, ended_early }),
            Kind::Video(video) => video.finish().map(|video| Done { path: video.path, picture: video.first, ended_early: video.ended_early }),
        };
        let mut done = result.inspect_err(|_| {
            if std::fs::metadata(&self.path).is_ok_and(|file| file.len() == 0) {
                crate::delete(&self.path, "failed recording output", &self.report);
            }
        })?;
        let Some(ffmpeg) = self.ffmpeg else { return Ok(done) };
        if Format::of(&done.path) != Format::Gif && self.trim != (0.0, 0.0) {
            if let Err(error) = trim_video(&ffmpeg, &done.path, self.trim) {
                // The whole recording is better than none.
                (self.report)(Event::Log("recording.trim", &error.to_string()));
            }
        }
        // The first picture may have been cut off.
        if self.trim.0 > 0.0 || done.picture.is_none() {
            done.picture = picture_of(&ffmpeg, &done.path).or(done.picture);
        }
        Ok(done)
    }
}

fn status(elapsed: Duration, paused: Option<&str>) -> String {
    let seconds = elapsed.as_secs();
    let time = format!("{:02}:{:02}", seconds / 60, seconds % 60);
    paused.map_or(time.clone(), |paused| format!("{paused}  {time}"))
}

fn trim_video(ffmpeg: &Path, path: &Path, (start, end): (f64, f64)) -> Result<()> {
    let range = ffmpeg::duration(ffmpeg, path).and_then(|duration| trim::automatic(duration, start, end));
    range.map_or(Ok(()), |(start, length)| trim::trim(ffmpeg, path, path, start, length, &AtomicBool::new(false)))
}

/// A small picture of a recording.
pub fn picture_of(ffmpeg: &Path, path: &Path) -> Option<Image> {
    let video = export::read(ffmpeg, path)?.size;
    let is_gif = Format::of(path) == Format::Gif;
    let size = if is_gif { video } else { Size::new(PREVIEW_WIDTH, (PREVIEW_WIDTH * video.h / video.w.max(1)).max(1)) };
    let frame = player::read_one(ffmpeg, path, if is_gif { Duration::ZERO } else { PREVIEW_AT }, size)?;
    Some(Image { pixels: frame.pixels, width: size.w, height: size.h })
}

/// What `improve` is about to do, to tell the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Captions,
    Smaller,
}

/// The captions and size limit from the settings, for a new recording that is not opened in the editor. When this fails,
/// the recording is still there as it was. True when it changed.
#[allow(clippy::too_many_arguments)]
pub fn improve(
    ffmpeg: &Path, path: &Path, settings: &RecordingSettings, speech: Option<(&mut dyn Listener, &Path)>, letters: &mut dyn Letters,
    tell: &mut dyn FnMut(Step), progress: &mut dyn FnMut(f64), cancel: &AtomicBool,
) -> Result<bool> {
    let is_large = settings.max_bytes.is_some_and(|most| std::fs::metadata(path).is_ok_and(|file| file.len() > most));
    let speech = speech.filter(|(_, folder)| settings.captions && settings.caption_model.is_ready(folder));
    if speech.is_none() && !is_large {
        return Ok(false);
    }
    let Some(info) = export::read(ffmpeg, path) else { return Ok(false) };
    let mut captions = Vec::new();
    if let Some((listener, folder)) = speech.filter(|_| info.has_sound) {
        tell(Step::Captions);
        captions = speech::write_captions(ffmpeg, path, &settings.caption_model.path(folder), listener, &mut |_| (), cancel)?;
    } else if is_large {
        tell(Step::Smaller);
    }
    if captions.is_empty() && !is_large {
        return Ok(false);
    }
    let plan = Plan { timeline: Timeline::whole(info.duration), captions, max_bytes: settings.max_bytes };
    export::export(ffmpeg, path, path, &plan, letters, progress, cancel).map(|()| true)
}

#[cfg(test)]
mod tests;
