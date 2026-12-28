//! Pictures and sound for recordings.

use crate::system::recorded as system;
use oddsnap_core::geometry::Rect;
use oddsnap_recording::source::{OpenCamera, OpenFrames, SoundSource};
use oddsnap_recording::{Report, Result};

pub struct Device {
    pub id: String,
    pub name: String,
}

/// Asks the user for what the next `screen` needs, while no window of OddSnap is in the way. Does nothing where nothing is
/// asked. An error is for the user: then nothing can be recorded.
pub fn prepare(pointer: bool) -> std::result::Result<(), String> {
    system::prepare(pointer)
}

/// There will be no recording after `prepare`.
pub fn cancel() {
    system::cancel();
}

/// Pictures of this part of the screen, one after another, without the windows of OddSnap that are not in captures.
/// The second says whether the system puts the pointer in itself. `compatible`: only the oldest way, for PCs where
/// others go wrong. `report` hears what goes wrong meanwhile.
pub fn screen(area: Rect, pointer: bool, compatible: bool, report: Report) -> (OpenFrames, bool) {
    system::screen(area, pointer, compatible, report)
}

pub fn microphones() -> Vec<Device> {
    system::microphones()
}

/// Those that can be recorded. Empty where only all sound together can be.
pub fn speakers() -> Vec<Device> {
    system::speakers()
}

/// None: the one that the system uses.
pub fn microphone(device: Option<String>) -> Box<dyn SoundSource> {
    system::microphone(device)
}

/// The sound that all programs make.
pub fn desktop_sound(device: Option<String>) -> Box<dyn SoundSource> {
    system::desktop_sound(device)
}

pub fn cameras() -> Result<Vec<Device>> {
    system::cameras()
}

pub fn camera(device: Option<String>) -> OpenCamera {
    system::camera(device)
}
