//! Removes what the program kept. Captures and history stay.

use crate::files::{copy_all, delete_folder, is_inside, same};
use crate::place::{Copy, Kind, Places};
use std::fs;
use std::io;
use std::path::Path;

/// Deletes settings, logs and the parts that were downloaded, and ends the programs that run from there. All that can
/// go goes, also when something can't. A Store copy has nothing to do here: Windows deletes its folder.
pub fn remove_data(copy: &Copy, places: &Places) -> io::Result<()> {
    if copy.kind == Kind::Store || !places.data.is_dir() {
        return Ok(());
    }
    // Never the folder of the program, or one around it.
    if is_inside(&copy.program, &places.data) {
        return Err(io::Error::other("The data folder has the program in it."));
    }
    #[cfg(windows)]
    crate::windows::stop_programs_in(&places.data);

    // The first versions had the history in here.
    let history = places.data.join("History");
    let is_kept = if same(&history, &places.history) {
        true
    } else {
        history.is_dir() && copy_all(&history, &places.history).is_err()
    };
    if !is_kept {
        return delete_folder(&places.data);
    }
    let mut result = Ok(());
    for entry in fs::read_dir(&places.data)?.flatten() {
        if !same(&entry.path(), &history) {
            result = result.and(delete(&entry.path()));
        }
    }
    // Only works when it is empty.
    let _ = fs::remove_dir(&places.data);
    result
}

fn delete(path: &Path) -> io::Result<()> {
    if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{install, Temp};
    use std::path::PathBuf;

    fn fill(places: &Places, files: &[&str]) {
        for file in files {
            let path: PathBuf = places.data.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, file).unwrap();
        }
    }

    #[test]
    fn history_that_an_old_version_kept_with_the_settings_is_saved_first() {
        let temp = Temp::new();
        let copy = install(&temp.path("app"), "1.0.0", false);
        let places = Places::of(&copy, &temp.names(), &temp.folders(), None);
        fill(&places, &["settings.json", "logs/a.log", "history/a.png", "history/2024/b.png"]);
        fs::create_dir_all(&places.history).unwrap();
        fs::write(places.history.join("a.png"), "another").unwrap();
        remove_data(&copy, &places).unwrap();
        assert!(!places.data.exists() && copy.program.exists());
        let read = |name: &str| fs::read_to_string(places.history.join(name)).unwrap();
        assert_eq!((read("a.png"), read("a (1).png")), ("another".into(), "history/a.png".into()));
        assert!(places.history.join("2024").join("b.png").exists());
        remove_data(&copy, &places).unwrap();
    }

    #[test]
    fn a_portable_copy_keeps_its_history_too() {
        let temp = Temp::new();
        let copy = install(&temp.path("app"), "1.0.0", true);
        let places = Places::of(&copy, &temp.names(), &temp.folders(), None);
        fill(&places, &["settings.json", "logs/a.log", "History/history.db"]);
        remove_data(&copy, &places).unwrap();
        assert!(!places.settings().exists() && !places.logs().exists());
        assert!(places.history.join("history.db").exists() && copy.program.exists());
    }

    #[test]
    fn a_folder_with_the_program_in_it_is_never_removed() {
        let temp = Temp::new();
        let copy = install(&temp.path("app"), "1.0.0", false);
        let places = Places { data: temp.path("app"), ..Places::of(&copy, &temp.names(), &temp.folders(), None) };
        assert!(remove_data(&copy, &places).is_err());
        assert!(copy.program.exists());
    }
}
