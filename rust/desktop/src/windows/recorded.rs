//! Pictures and sound of Windows for recordings.

use super::white;
use crate::recorded::Device;
use oddsnap_core::geometry::Rect;
use oddsnap_recording::source::{OpenCamera, OpenFrames, SoundSource};
use oddsnap_recording::windows::{camera as cameras_here, screen as screen_here, sound};
use oddsnap_recording::{Report, Result};

/// Windows asks nothing.
pub fn prepare(_pointer: bool) -> std::result::Result<(), String> {
    Ok(())
}

pub fn cancel() {}

/// The pointer is not in them.
pub fn screen(area: Rect, _pointer: bool, compatible: bool, report: Report) -> (OpenFrames, bool) {
    (screen_here::open(area, compatible, white::level, report), false)
}

pub use screen_here::can_convert;

fn list(found: Vec<sound::Device>) -> Vec<Device> {
    found.into_iter().map(|sound::Device { id, name }| Device { id, name }).collect()
}

pub fn microphones() -> Vec<Device> {
    list(sound::microphones())
}

pub fn speakers() -> Vec<Device> {
    list(sound::speakers())
}

pub fn microphone(device: Option<String>) -> Box<dyn SoundSource> {
    Box::new(sound::Listener::microphone(device))
}

pub fn desktop_sound(device: Option<String>) -> Box<dyn SoundSource> {
    Box::new(sound::Listener::desktop(device))
}

pub fn cameras() -> Result<Vec<Device>> {
    cameras_here::cameras().map(list)
}

pub fn camera(device: Option<String>) -> OpenCamera {
    Box::new(move || Ok(Box::new(cameras_here::WindowsCamera::open(device.as_deref())?)))
}
