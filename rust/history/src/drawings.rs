//! What is kept to change the drawings of a capture later. It is found by the content of the capture, so renaming or
//! moving that does not matter. It has what was under the drawings, so it must not outlive the capture.

use crate::paths::hex;
use oddsnap_core::patient;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const MOST_BYTES: u64 = 1_000_000_000;
const KEPT_WITHOUT_CAPTURE: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Asked for before a capture is deleted, and deleted after it.
pub fn files_for(folder: &Path, capture: &str) -> Vec<PathBuf> {
    let find = || -> std::io::Result<Vec<PathBuf>> {
        if !folder.is_dir() {
            return Ok(vec![]);
        }
        let mut file = patient::open(capture)?;
        // Only pictures have drawings, and reading a long recording to look for them takes seconds.
        if is_recording(&mut file)? {
            return Ok(vec![]);
        }
        let name = name_of(&mut file)?;
        Ok(["drawing", "sticker"].iter().map(|ending| folder.join(format!("{name}.{ending}"))).filter(|path| path.exists()).collect())
    };
    find().unwrap_or_default()
}

fn name_of(file: &mut File) -> std::io::Result<String> {
    let mut hash = Sha256::new();
    let mut part = vec![0; 1 << 16];
    loop {
        match file.read(&mut part)? {
            0 => return Ok(hex(&hash.finalize(), true)),
            length => hash.update(&part[..length]),
        }
    }
}

/// Where the drawings of a capture belong, by what is in its file now.
pub fn place(folder: &Path, capture: &Path) -> std::io::Result<PathBuf> {
    Ok(folder.join(format!("{}.drawing", name_of(&mut patient::open(capture)?)?)))
}

/// Removes those whose capture has been gone for a while, and the oldest ones when they take a lot of space.
/// `capture_of` reads from one which file it belongs to.
pub fn clean_up(folder: &Path, now: SystemTime, capture_of: impl Fn(&Path) -> Option<String>, log: impl Fn(&str)) {
    let Ok(files) = folder.read_dir() else { return };
    let mut files: Vec<_> = files.flatten().filter_map(|file| {
        let facts = file.metadata().ok().filter(|facts| facts.is_file())?;
        Some((facts.modified().ok()?, facts.len(), file.path()))
    }).collect();
    files.sort_by_key(|(written, ..)| std::cmp::Reverse(*written));
    let mut total = 0;
    for (written, size, path) in files {
        total += size;
        let is_old = now.duration_since(written).is_ok_and(|age| age > KEPT_WITHOUT_CAPTURE);
        if total > MOST_BYTES || is_old && !capture_of(&path).is_some_and(|capture| Path::new(&capture).is_file()) {
            if let Err(why) = std::fs::remove_file(&path) {
                log(&format!("drawings.clean-up: {why}"));
            }
        }
    }
}

/// By content, because a picture can be saved under any name. What is not recognized counts as a picture.
fn is_recording(file: &mut File) -> std::io::Result<bool> {
    let mut start = Vec::new();
    file.take(8).read_to_end(&mut start)?;
    file.rewind()?;
    Ok(start.starts_with(b"GIF8") || start.ends_with(b"ftyp") || start.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawings_go_when_their_capture_is_gone_for_a_month() {
        let folder = std::env::temp_dir().join(format!("oddsnap-drawings-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let capture = folder.join("abc.png");
        std::fs::write(&capture, b"abc").unwrap();
        let kept = folder.join("kept");
        // The name that the C# app gives it.
        assert!(place(&kept, &capture).unwrap().ends_with("BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD.drawing"));
        std::fs::create_dir_all(&kept).unwrap();
        let names = ["there.drawing", "gone.drawing", "broken.sticker"];
        names.iter().for_each(|name| std::fs::write(kept.join(name), b"1").unwrap());
        let capture_of = |path: &Path| match path.file_stem()?.to_str()? {
            "there" => Some(capture.to_string_lossy().into_owned()),
            "gone" => Some("C:/not/there.png".into()),
            _ => None,
        };
        let left = |days: u64| {
            clean_up(&kept, SystemTime::now() + Duration::from_secs(days * 86400), capture_of, |why| panic!("{why}"));
            let mut names: Vec<_> = kept.read_dir().unwrap().flatten().map(|file| file.file_name().into_string().unwrap()).collect();
            names.sort();
            names
        };
        assert_eq!(left(29).len(), 3);
        assert_eq!(left(31), ["there.drawing"]);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
