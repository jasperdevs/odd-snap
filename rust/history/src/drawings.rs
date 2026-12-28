//! What is kept to change the drawings of a capture later. It is found by the content of the capture, so renaming or
//! moving that does not matter. It has what was under the drawings, so it must not outlive the capture.

use crate::paths::hex;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};

/// Asked for before a capture is deleted, and deleted after it.
pub(crate) fn files_for(folder: &Path, capture: &str) -> Vec<PathBuf> {
    let find = || -> std::io::Result<Vec<PathBuf>> {
        if !folder.is_dir() {
            return Ok(vec![]);
        }
        let mut file = File::open(capture)?;
        // Only pictures have drawings, and reading a long recording to look for them takes seconds.
        if is_recording(&mut file)? {
            return Ok(vec![]);
        }
        let mut hash = Sha256::new();
        let mut part = vec![0; 1 << 16];
        loop {
            match file.read(&mut part)? {
                0 => break,
                length => hash.update(&part[..length]),
            }
        }
        let name = hex(&hash.finalize(), true);
        Ok(["drawing", "sticker"].iter().map(|ending| folder.join(format!("{name}.{ending}"))).filter(|path| path.exists()).collect())
    };
    find().unwrap_or_default()
}

/// By content, because a picture can be saved under any name. What is not recognized counts as a picture.
fn is_recording(file: &mut File) -> std::io::Result<bool> {
    let mut start = Vec::new();
    file.take(8).read_to_end(&mut start)?;
    file.rewind()?;
    Ok(start.starts_with(b"GIF8") || start.ends_with(b"ftyp") || start.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]))
}
