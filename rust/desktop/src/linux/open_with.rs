//! Giving captures to other programs and to the printer.

use super::{files, portal, this_pc};
use crate::events::{post, Handle};
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// The desktops have no menu for that.
pub fn can_share() -> bool {
    false
}

pub fn share(_path: &Path, _beside: Rect, _words: &dyn Fn(&str) -> String) -> Result<(), String> {
    Err("The system has no menu for sharing.".into())
}

pub fn choose(path: &Path) -> Result<bool, String> {
    portal::open_with(path)
}

const START: &str = "OddSnap print ";

/// The viewer for PDF files prints it. Nobody says when it is done with the file, so it goes the next day.
pub fn print(_owner: Handle, picture: Image, failed: Box<dyn FnOnce(String) + Send>) -> Result<bool, String> {
    std::thread::spawn(move || {
        forget_old();
        if let Err(problem) = open_as_pdf(&picture) {
            post(move || failed(problem));
        }
    });
    Ok(true)
}

fn open_as_pdf(picture: &Image) -> Result<(), String> {
    let now = this_pc::local(SystemTime::now()).and_then(|time| time.format("%Y-%m-%d %H-%M-%S").ok()).map(String::from).unwrap_or_default();
    let file = std::env::temp_dir().join(format!("{START}{now} {}.pdf", oddsnap_core::file_name::random()));
    super::write_private(&file, &oddsnap_pictures::pdf::write(picture, &[])).map_err(|error| error.to_string())?;
    if files::open(&file.to_string_lossy()) { Ok(()) } else { Err("No program for PDF files was found.".into()) }
}

fn forget_old() {
    const DAY: Duration = Duration::from_secs(24 * 60 * 60);
    let Ok(folder) = std::fs::read_dir(std::env::temp_dir()) else { return };
    for entry in folder.flatten() {
        let name = entry.file_name();
        let is_ours = name.to_string_lossy().strip_prefix(START).is_some_and(|rest| rest.ends_with(".pdf"));
        let age = entry.metadata().and_then(|about| about.modified()).ok().and_then(|then| then.elapsed().ok());
        if is_ours && age.is_some_and(|age| age > DAY) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

pub fn with(path: &Path, program: &Path) -> Result<(), String> {
    let mut started = std::process::Command::new(program).arg(path).spawn().map_err(|error| error.to_string())?;
    // Else it stays in the list of programs after it ended.
    std::thread::spawn(move || started.wait());
    Ok(())
}

pub fn whole_path(path: &str) -> std::path::PathBuf {
    path.into()
}
