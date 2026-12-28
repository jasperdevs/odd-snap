//! Where a recording gets its pictures and sound from. Each system has its own; tests make them up.

use crate::camera::{Camera, CameraOptions};
use crate::sound::SoundFormat;
use crate::Result;
use oddsnap_core::geometry::Rect;

/// Pictures of the part of the screen that is recorded.
pub trait FrameSource {
    /// Fills `pixels` with the newest picture. It has the right length already, and holds an older one or nothing.
    fn take(&mut self, pixels: &mut [u32]) -> Result<()>;
}

/// Runs on the thread that takes the pictures, because some systems want that.
pub type OpenFrames = Box<dyn FnOnce() -> Result<Box<dyn FrameSource>> + Send>;

/// Draws on each picture: the pointer, clicks and keys.
pub struct Drawn<F> {
    pub frames: Box<dyn FrameSource>,
    /// The part of the screen that is recorded.
    pub area: Rect,
    pub draw: F,
}

impl<F: FnMut(&mut [u32], Rect)> FrameSource for Drawn<F> {
    fn take(&mut self, pixels: &mut [u32]) -> Result<()> {
        self.frames.take(pixels)?;
        (self.draw)(pixels, self.area);
        Ok(())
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
}

impl Sources {
    pub fn silent(frames: OpenFrames) -> Self {
        Self { frames, desktop: None, microphone: None, camera: None }
    }
}
