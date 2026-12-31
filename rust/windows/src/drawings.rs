//! The drawings of captures, in files next to history, so they can still be changed later.

use oddsnap_core::log::Log;
use oddsnap_core::patient;
use oddsnap_drawing::Document;
use oddsnap_history::drawings;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, ErrorKind, Write};
use std::path::Path;
use std::time::SystemTime;

/// Whether there is anything to change later.
pub fn has_any(document: &Document) -> bool {
    !document.drawings.is_empty() || document.backdrop.is_some() || document.original.is_some()
}

/// The capture is a file already: its content says where they go.
pub fn save(folder: &Path, capture: &Path, document: &mut Document) -> Result<(), String> {
    let text = |why: std::io::Error| why.to_string();
    document.saved_as = Some(capture.to_string_lossy().into_owned());
    fs::create_dir_all(folder).map_err(text)?;
    let place = drawings::place(folder, capture).map_err(text)?;
    let temporary = place.with_extension("drawing.tmp");
    let mut file = BufWriter::new(File::create(&temporary).map_err(text)?);
    document.write(&mut file).map_err(|why| why.to_string())?;
    file.flush().map_err(text)?;
    drop(file);
    patient::rename(temporary, place).map_err(text)
}

/// None when the capture has no drawings that can be changed. The finished picture can still be edited then.
pub fn load(folder: &Path, capture: &Path, log: &Log) -> Option<Document> {
    if !folder.is_dir() {
        return None;
    }
    let read = match drawings::place(folder, capture).and_then(patient::open) {
        Err(why) if why.kind() == ErrorKind::NotFound => return None,
        Err(why) => Err(why.to_string()),
        Ok(file) => Document::read(BufReader::new(file)).map_err(|why| why.to_string()),
    };
    read.map_err(|why| log.warning(&format!("drawings.load: {why}"))).ok()
}

/// `files` are what `oddsnap_history::drawings::files_for` gave before the capture was replaced.
pub fn delete(files: &[std::path::PathBuf], log: &Log) {
    for file in files {
        if let Err(why) = fs::remove_file(file) {
            log.warning(&format!("drawings.delete: {why}"));
        }
    }
}

pub fn clean_up(folder: &Path, log: &Log) {
    let capture_of = |path: &Path| Document::read_saved_as(BufReader::new(File::open(path).ok()?)).ok().flatten();
    drawings::clean_up(folder, SystemTime::now(), capture_of, |why| log.warning(why));
}

/// After the user turned keeping them off.
pub fn clear(folder: &Path, log: &Log) {
    if folder.is_dir() {
        if let Err(why) = fs::remove_dir_all(folder) {
            log.warning(&format!("drawings.clear: {why}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::geometry::Rect;
    use oddsnap_core::image::Image;

    #[test]
    fn drawings_are_found_by_the_content_of_the_capture() {
        let folder = std::env::temp_dir().join(format!("oddsnap-rust-drawings-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (kept, capture, moved) = (folder.join("drawings"), folder.join("a.png"), folder.join("b.png"));
        let log = Log::new(folder.join("logs"), crate::files::now);
        let picture = Image { pixels: vec![0xFF20_4060; 40 * 20], width: 40, height: 20 };
        fs::write(&capture, picture.png().unwrap()).unwrap();
        assert!(load(&kept, &capture, &log).is_none());
        let mut document = Document::new(picture, Vec::new());
        assert!(!has_any(&document));
        let whole = Image { pixels: vec![0xFF00_00FF; 60 * 50], width: 60, height: 50 };
        document = document.on_backdrop(serde_json::json!({ "Background": "ocean" }), whole, Rect::new(10, 15, 40, 20));
        assert_eq!(document.shown, Rect::new(-10, -15, 60, 50));
        assert!(has_any(&document));
        save(&kept, &capture, &mut document).unwrap();
        fs::rename(&capture, &moved).unwrap();
        assert_eq!(load(&kept, &moved, &log), Some(document));
        // The capture was moved, but that is not a month ago.
        clean_up(&kept, &log);
        assert_eq!(fs::read_dir(&kept).unwrap().count(), 1);
        delete(&drawings::files_for(&kept, &moved.to_string_lossy()), &log);
        assert!(load(&kept, &moved, &log).is_none());
        clear(&kept, &log);
        assert!(!kept.exists());
        fs::remove_dir_all(&folder).unwrap();
    }
}
