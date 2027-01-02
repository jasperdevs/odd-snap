//! Only Windows lets a program put a picture into Office.

use oddsnap_pictures::office::Target;
use std::path::Path;

pub fn installed() -> Vec<Target> {
    Vec::new()
}

pub fn send(_path: &Path, target: Target) -> Result<(), String> {
    Err(format!("{} is not installed.", target.name()))
}
