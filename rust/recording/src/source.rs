//! Where a recording gets its pictures and sound from. Each system has its own; tests make them up.

use crate::camera::{Camera, CameraOptions};
use crate::sound::SoundFormat;
use crate::Result;
use oddsnap_core::geometry::Rect;

/// Pictures of the part of the screen that is recorded.
pub trait FrameSource {
    /// Fills `pixels` with the newest picture. It has the right length already, and holds an older one or nothing.
    fn take(&mut self, pixels: &mut [u32]) -> Result<()>;

    /// Asked again and again while no picture is taken for a while. Some systems keep the first ones that nobody took and
    /// drop all later ones, so the next picture would be from long ago, and stay when nothing moves any more.
    fn keep_up(&mut self) {}

    /// The same pictures as `nv12` describes them, for a source that has a fast way to make those. The first time is
    /// before the first picture, so what takes long is done by then.
    fn converted(&mut self) -> Option<&mut dyn ConvertedFrames> {
        None
    }
}

/// Pictures that are taken now and read a moment later, in the same order, so that nobody waits for the graphics card.
pub trait ConvertedFrames {
    /// Otherwise one has to be read before the next is taken.
    fn has_room(&mut self) -> bool;

    /// As for `FrameSource`.
    fn keep_up(&mut self) {}

    /// `always`: also when it is the same as the one before. `marks` are drawn on it, and `preview` gets it right away.
    /// False when nothing changed.
    fn take(&mut self, frame: i64, always: bool, marks: Option<Box<dyn Marks>>, preview: Preview) -> Result<bool>;

    /// The number of the oldest picture that was taken. None when there is none, or it is not ready and `wait` is not set.
    fn read(&mut self, nv12: &mut [u8], wait: bool) -> Option<i64>;

    /// Takes the newest picture again if it was lost. For the end of a recording.
    fn take_lost(&mut self, marks: Option<Box<dyn Marks>>) -> Result<()>;
}

/// Gets a picture as soon as it is taken, with its original colors.
pub type Preview<'a> = Option<&'a mut dyn FnMut(&[u32])>;

/// What was on top of a picture when that was taken. It can be drawn a little later.
pub trait Marks {
    /// Everything it can cover, in the picture.
    fn areas(&self) -> Vec<Rect>;

    /// The same number as long as it looks the same. None for what looks different every time.
    fn look(&self) -> Option<u64>;

    /// `pixels` is the whole picture.
    fn draw(&self, pixels: &mut [u32]);
}

/// Runs on the thread that takes the pictures, because some systems want that.
pub type OpenFrames = Box<dyn FnOnce() -> Result<Box<dyn FrameSource>> + Send>;

/// Draws on each picture: the pointer, clicks and keys.
pub struct Drawn<F> {
    pub frames: Box<dyn FrameSource>,
    /// Looks at what there is to draw now.
    pub see: F,
}

impl<F: FnMut() -> Option<Box<dyn Marks>>> FrameSource for Drawn<F> {
    fn take(&mut self, pixels: &mut [u32]) -> Result<()> {
        self.frames.take(pixels)?;
        if let Some(marks) = (self.see)() {
            marks.draw(pixels);
        }
        Ok(())
    }

    fn keep_up(&mut self) {
        self.frames.keep_up();
    }

    fn converted(&mut self) -> Option<&mut dyn ConvertedFrames> {
        self.frames.converted()?;
        Some(self)
    }
}

impl<F: FnMut() -> Option<Box<dyn Marks>>> ConvertedFrames for Drawn<F> {
    fn has_room(&mut self) -> bool {
        self.frames.converted().is_none_or(|frames| frames.has_room())
    }

    fn keep_up(&mut self) {
        self.frames.keep_up();
    }

    fn take(&mut self, frame: i64, always: bool, _: Option<Box<dyn Marks>>, preview: Preview) -> Result<bool> {
        let marks = (self.see)();
        self.frames.converted().map_or(Ok(false), |frames| frames.take(frame, always, marks, preview))
    }

    fn read(&mut self, nv12: &mut [u8], wait: bool) -> Option<i64> {
        self.frames.converted()?.read(nv12, wait)
    }

    fn take_lost(&mut self, _: Option<Box<dyn Marks>>) -> Result<()> {
        let marks = (self.see)();
        self.frames.converted().map_or(Ok(()), |frames| frames.take_lost(marks))
    }
}

pub enum Heard<'a> {
    Piece(&'a [u8]),
    /// It stopped by itself, for example because it was unplugged.
    Stopped(&'a str),
}

pub trait SoundSource: Send {
    /// `hear` is called from any one thread, with sound in the format that was asked for.
    fn start(&mut self, format: SoundFormat, hear: Box<dyn FnMut(Heard) + Send>) -> Result<()>;

    /// Nothing is heard any more after this.
    fn stop(&mut self);
}

pub type OpenCamera = Box<dyn FnOnce() -> Result<Box<dyn Camera>> + Send>;

pub struct Sources {
    pub frames: OpenFrames,
    pub desktop: Option<Box<dyn SoundSource>>,
    pub microphone: Option<Box<dyn SoundSource>>,
    pub camera: Option<(OpenCamera, CameraOptions)>,
    /// `frames` can give converted pictures of this area.
    pub converts: bool,
}

impl Sources {
    pub fn silent(frames: OpenFrames) -> Self {
        Self { frames, desktop: None, microphone: None, camera: None, converts: false }
    }
}
