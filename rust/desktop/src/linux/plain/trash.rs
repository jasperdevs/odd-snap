//! The trash, as https://specifications.freedesktop.org/trash-spec describes it.

use super::uris;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::Path;

/// `now` is the time here, as in 2026-12-28T09:05:00. `trash` is made when it is not there.
pub fn take(path: &Path, trash: &Path, now: &str) -> io::Result<()> {
    let (files, info) = (trash.join("files"), trash.join("info"));
    fs::create_dir_all(&files)?;
    fs::create_dir_all(&info)?;
    let path = std::path::absolute(path)?;
    let text = |part: Option<&std::ffi::OsStr>| part.unwrap_or_default().to_os_string();
    let (stem, ending) = (text(path.file_stem()), text(path.extension()));
    let mut number = 1;
    let (free, note) = loop {
        let mut free = stem.clone();
        if number > 1 {
            free.push(format!(" {number}"));
        }
        if !ending.is_empty() {
            free.push(".");
            free.push(&ending);
        }
        let mut name = free.clone();
        name.push(".trashinfo");
        // Making the note reserves the name, also from other programs.
        match fs::File::options().write(true).create_new(true).open(info.join(&name)) {
            Ok(mut file) => {
                let note = info.join(&name);
                let written = write!(file, "[Trash Info]\nPath={}\nDeletionDate={now}\n", uris::escape_path(path.as_os_str().as_encoded_bytes()));
                if let Err(error) = written {
                    fs::remove_file(note)?;
                    return Err(error);
                }
                break (free, note);
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(error),
        }
    };
    carry(&path, &files.join(free)).inspect_err(|_| drop(fs::remove_file(note)))
}

/// Also to another disk, where a file cannot only get another name.
fn carry(from: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(from, to) {
        Err(error) if error.kind() == ErrorKind::CrossesDevices && from.is_file() => {
            if let Err(error) = fs::copy(from, to) {
                let _ = fs::remove_file(to);
                return Err(error);
            }
            fs::remove_file(from).inspect_err(|_| drop(fs::remove_file(to)))
        }
        done => done,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(std::path::PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("oddsnap-trash-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_second_file_with_the_same_name_gets_a_number() {
        let folder = Folder::new("two");
        let (file, trash) = (folder.0.join("a b.png"), folder.0.join("Trash"));
        for text in ["one", "two"] {
            fs::write(&file, text).unwrap();
            take(&file, &trash, "2026-12-28T09:05:00").unwrap();
            assert!(!file.exists());
        }
        assert_eq!(fs::read_to_string(trash.join("files/a b.png")).unwrap(), "one");
        assert_eq!(fs::read_to_string(trash.join("files/a b 2.png")).unwrap(), "two");
        let note = fs::read_to_string(trash.join("info/a b 2.png.trashinfo")).unwrap();
        assert!(note.starts_with("[Trash Info]\nPath=") && note.contains("a%20b.png\nDeletionDate=2026-12-28T09:05:00\n"), "{note}");
    }

    #[test]
    fn nothing_is_left_when_it_fails() {
        let folder = Folder::new("gone");
        let trash = folder.0.join("Trash");
        assert!(take(&folder.0.join("none.png"), &trash, "x").is_err());
        assert_eq!(fs::read_dir(trash.join("info")).unwrap().count(), 0);
    }
}
