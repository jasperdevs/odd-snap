//! The user's own capture sound: which files, and what is said about them. The texts are keys for the translations.

use crate::{Error, Pack, Result, Sound, System};
use std::path::Path;
use std::time::Duration;

/// Longer files are cut off.
pub const LONGEST: Duration = Duration::from_secs(5);

/// The window that asks for a file.
pub const CHOOSE: &str = "Choose a capture sound";
/// What it lists, and what it lists when asked. The C# app does not translate these two.
pub const AUDIO_FILES: &str = "Audio files";
pub const ALL_FILES: &str = "All files";
pub const ENDINGS: [&str; 6] = ["wav", "mp3", "m4a", "wma", "flac", "aac"];

/// The message about a file that cannot be read. The settings stay as they were then.
pub const NOT_SUPPORTED: &str = "Sound not supported";
pub const TRY_ANOTHER: &str = "OddSnap could not play this file. Try a WAV, MP3, M4A, WMA or FLAC file.";

/// Under "Sound pack" on the page, when no file name is shown there.
pub const DESCRIPTION: &str = "Choose the sounds OddSnap plays.";

fn is_given(path: &str) -> bool {
    !path.trim().is_empty()
}

/// Whether choosing this pack first asks for a file. When none is chosen, the pack stays as it was.
pub fn needs_file(pack: Pack, path: &str) -> bool {
    pack == Pack::Custom && !is_given(path)
}

/// The name that is shown instead of [`DESCRIPTION`], together with the button "Change file".
pub fn shown_name(pack: Pack, path: &str) -> Option<&str> {
    (pack == Pack::Custom && is_given(path)).then(|| path.rsplit(if cfg!(windows) { &['\\', '/', ':'][..] } else { &['/'] }).next().unwrap_or(path))
}

/// The path from the setting "CustomCaptureSoundPath".
pub(crate) fn path(setting: &str) -> Option<&Path> {
    is_given(setting).then(|| Path::new(setting))
}

pub(crate) fn read(system: &dyn System, path: &Path) -> Result<Sound> {
    let mut sound = system.read(path, LONGEST)?;
    if !(1..=2).contains(&sound.channels) || sound.rate == 0 {
        return Err(Error::new("The audio file has a form that cannot be played."));
    }
    let frames = sound.frames().min(LONGEST.as_secs() as usize * sound.rate as usize);
    if frames == 0 {
        return Err(Error::new("The audio file has no sound."));
    }
    sound.samples.truncate(frames * usize::from(sound.channels));
    Ok(sound)
}
