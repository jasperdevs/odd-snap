//! Keeps what a saved sticker was made of. It is found by the content of its file, so renaming or moving that does not
//! matter. Deleting it with the sticker is part of the history.

use crate::document::Document;
use crate::Result;
use oddsnap_core::patient;
use sha2::Sha256;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

/// `folder` is the one for drawings.
fn path(folder: &Path, sticker: &Path) -> io::Result<PathBuf> {
    let hash = crate::download::hash::<Sha256>(patient::open(sticker)?)?;
    Ok(folder.join(format!("{}.sticker", hash.to_uppercase())))
}

pub fn save(folder: &Path, sticker: &Path, document: &Document) -> Result<()> {
    fs::create_dir_all(folder)?;
    let path = path(folder, sticker)?;
    let temporary = path.with_extension("sticker.tmp");
    let mut file = BufWriter::new(File::create(&temporary)?);
    document.write(&mut file, Some(&sticker.to_string_lossy()))?;
    file.flush()?;
    drop(file);
    Ok(patient::rename(temporary, path)?)
}

/// `None` when it is not known what a sticker was cut from. An error is only for the log: the sticker itself can still
/// be edited.
pub fn load(folder: &Path, sticker: &Path) -> Result<Option<Document>> {
    if !folder.is_dir() {
        return Ok(None);
    }
    match patient::open(path(folder, sticker)?) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        file => Document::read(BufReader::new(file?)).map(Some),
    }
}

pub fn has(folder: &Path, sticker: &Path) -> bool {
    folder.is_dir() && path(folder, sticker).is_ok_and(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{noise, Folder};

    #[test]
    fn a_sticker_is_found_again_by_its_content() {
        let folder = Folder::new();
        let (kept, first, moved) = (folder.path("drawings"), folder.path("a.png"), folder.path("b.png"));
        fs::write(&first, b"abc").unwrap();
        assert!(!has(&kept, &first) && load(&kept, &first).unwrap().is_none());
        let document = Document::new(&noise(20, 10, false), &noise(20, 10, true), true, false).unwrap();
        save(&kept, &first, &document).unwrap();
        // The name that the C# app gives it.
        assert!(kept.join("BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD.sticker").is_file());
        assert_eq!(fs::read_dir(&kept).unwrap().count(), 1);
        fs::rename(&first, &moved).unwrap();
        assert_eq!(load(&kept, &moved).unwrap(), Some(document));
        assert!(!has(&kept, &first));
    }
}
