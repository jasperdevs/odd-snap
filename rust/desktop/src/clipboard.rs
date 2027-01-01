//! What is copied, and what others copied.

use crate::system::clipboard as system;
use oddsnap_core::image::Image;
use std::cell::Cell;
use std::path::Path;

/// Or why it is not copied, in English.
pub type Copied = Result<(), &'static str>;
pub(crate) const BUSY: &str = "Windows clipboard is busy or unavailable. Try again in a moment.";
const GONE: &str = "The file is no longer on disk.";

thread_local! {
    static FAILED: Cell<Option<fn()>> = const { Cell::new(None) };
    static COPIES: Cell<u64> = const { Cell::new(0) };
}

/// Calls this each time that the system does not let anything be copied.
pub fn when_busy(failed: fn()) {
    FAILED.set(Some(failed));
}

fn told(is_copied: bool) -> Copied {
    if is_copied {
        COPIES.set(COPIES.get() + 1);
        return Ok(());
    }
    if let Some(failed) = FAILED.get() {
        failed();
    }
    Err(BUSY)
}

/// How often OddSnap copied something, which tells its copies apart.
pub fn copies() -> u64 {
    COPIES.get()
}

/// Whether that copy can still be pasted, and nobody copied something else.
pub fn is_still_there(copy: u64) -> bool {
    copy == copies() && system::is_own()
}

/// As a picture, and as a file for programs that take one. On Linux it is still there after OddSnap ended if a clipboard
/// manager runs.
pub fn copy(image: &Image, path: Option<&Path>) -> Copied {
    told(system::copy(image, path))
}

pub fn copy_text(text: &str) -> Copied {
    told(system::copy_text(text))
}

pub fn copy_file(path: &Path) -> Copied {
    if !path.is_file() {
        return Err(GONE);
    }
    told(system::copy_file(path))
}

pub fn text() -> Option<String> {
    system::text()
}

/// A picture, or a file with one.
pub fn has_picture() -> bool {
    system::has_picture()
}

/// An error is why it could not be read, in English.
pub fn picture() -> Result<Option<Image>, String> {
    system::picture()
}
