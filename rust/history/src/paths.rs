//! Paths are text here, as in the database. What .NET does with them is what counts: keys are made from the result.

use sha1::{Digest, Sha1};
use std::path::{Component, Path, PathBuf};

/// The same for paths that only differ in upper and lower case, like `StringComparer.OrdinalIgnoreCase`.
pub fn key(path: &str) -> String {
    // Nearly all of them, and there can be thousands.
    if path.is_ascii() {
        return path.to_ascii_uppercase();
    }
    let upper = |c: char| {
        let mut upper = c.to_uppercase();
        match (upper.next(), upper.next()) {
            // These two stay apart from "I" and "S".
            _ if matches!(c, 'ı' | 'ſ') => c,
            (Some(one), None) => one,
            _ => c,
        }
    };
    path.chars().map(upper).collect()
}

pub(crate) fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// `Path.GetFullPath`: without `..`, and without asking the disk.
pub(crate) fn full(path: &str) -> Option<String> {
    if is_full(path) {
        return Some(path.to_owned());
    }
    let path = std::path::absolute(path).ok()?;
    if cfg!(windows) {
        return Some(text(&path));
    }
    let mut result = PathBuf::new();
    for part in path.components() {
        if part == Component::ParentDir {
            result.pop();
        } else {
            result.push(part);
        }
    }
    Some(text(&result))
}

/// Whether Windows would certainly leave a path as it is. Asking it about thousands takes a while.
fn is_full(path: &str) -> bool {
    let bytes = path.as_bytes();
    let is_plain = |name: &str| {
        // Names such as "con" and "lpt1" mean something else.
        let start = name.split(['.', ' ']).next().unwrap_or("").len();
        start > 4 && !name.ends_with(['.', ' ']) && name.bytes().all(|c| (b' '..127).contains(&c) && !b"/:*?\"<>|$".contains(&c))
    };
    cfg!(windows) && bytes.len() < 250 && bytes.len() > 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == b":\\" && path[3..].split('\\').all(is_plain)
}

/// Names the thumbnails of a capture: SHA-1 of its full path.
pub fn stable_key(path: &str) -> String {
    let full = full(path).unwrap_or_else(|| path.to_owned());
    hex(&Sha1::digest(full.trim_end_matches(separator).as_bytes()), false)
}

pub(crate) fn hex(bytes: &[u8], upper: bool) -> String {
    bytes.iter().map(|b| if upper { format!("{b:02X}") } else { format!("{b:02x}") }).collect()
}

fn separator(c: char) -> bool {
    std::path::is_separator(c)
}

pub(crate) fn file_name(path: &str) -> &str {
    path.rsplit(separator).next().unwrap_or("")
}

/// The name without its ending.
pub(crate) fn stem(path: &str) -> &str {
    let name = file_name(path);
    name.rfind('.').map_or(name, |dot| &name[..dot])
}

/// In lower case and without the dot.
pub(crate) fn ending(path: &str) -> String {
    let name = file_name(path);
    name.rfind('.').map_or(String::new(), |dot| name[dot + 1..].to_lowercase())
}

/// `C:\`, `\\server\share\` or `/`, and there also the folder where another disk is, such as `/media/me/USB`.
/// Empty for a path that does not start at one.
pub(crate) fn root(path: &str) -> PathBuf {
    let path = Path::new(path);
    if let Some(disk) = disk(path) {
        return disk;
    }
    path.components().take_while(|part| matches!(part, Component::Prefix(_) | Component::RootDir)).collect()
}

/// Nothing for a file on the disk of the system.
fn disk(path: &Path) -> Option<PathBuf> {
    if cfg!(windows) {
        return None;
    }
    let parts: Vec<_> = path.components().collect();
    let name = |n: usize| parts.get(n).and_then(|part| part.as_os_str().to_str());
    let length = match (name(1)?, name(2)?) {
        ("run", "media") => 5,
        ("media", _) => 4,
        ("mnt" | "Volumes", _) => 3,
        _ => return None,
    };
    // A file right in one of these is on the disk of the system.
    (parts.len() > length).then(|| parts[..length].iter().collect())
}

/// Whether the drive or disk is there. The folder of a disk that was taken out can stay, but there is nothing in it.
pub(crate) fn is_root_there(path: &str) -> bool {
    root(path).is_dir() && disk(Path::new(path)).is_none_or(|disk| std::fs::read_dir(disk).is_ok_and(|mut files| files.next().is_some()))
}

pub(crate) fn is_within(path: &str, folder: &str) -> bool {
    let (Some(path), Some(folder)) = (full(path), full(folder)) else { return false };
    let same_case = |path: String| if cfg!(any(windows, target_os = "macos")) { key(&path) } else { path };
    Path::new(&same_case(path)).starts_with(same_case(folder))
}

/// A file, and not a folder.
pub(crate) fn exists(path: &str) -> bool {
    std::fs::metadata(path).is_ok_and(|m| !m.is_dir())
}

/// Never the name of a file that is already there.
pub(crate) fn available(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_owned();
    }
    let name = text(path);
    let (stem, ending) = (stem(&name), file_name(&name).rfind('.').map_or("", |dot| &file_name(&name)[dot..]));
    (1u32..).map(|i| path.with_file_name(format!("{stem} ({i}){ending}"))).find(|path| !path.exists()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_case_like_dotnet() {
        assert_eq!(key(r"c:\Çé\straße ı"), r"C:\ÇÉ\STRAßE ı");
        let all: String = (0..128u8).map(char::from).collect();
        assert_eq!(key(&all), key(&format!("{all}é")).trim_end_matches('É'));
    }

    #[test]
    fn splits_names_like_dotnet() {
        assert_eq!((file_name("a/b.c.PNG"), stem("a/b.c.PNG"), ending("a/b.c.PNG").as_str()), ("b.c.PNG", "b.c", "png"));
        assert_eq!((stem("a.b/c"), ending("a.b/c").as_str()), ("c", ""));
        assert_eq!((stem(".png"), ending(".png").as_str()), ("", "png"));
    }

    #[cfg(windows)]
    #[test]
    fn keys_are_those_of_the_csharp_app() {
        // printf '%s' 'C:\Temp\shot.png' | sha1sum
        assert_eq!(stable_key(r"C:\Temp\shot.png"), "e77faffe81d0d944c4a7817f4e65f1eed172cede");
        assert_eq!(stable_key(r"C:\Temp\Captures"), stable_key(r"C:\Temp\Captures\"));
        assert_ne!(stable_key(r"C:\Temp\a.png"), stable_key(r"C:\Temp\b.png"));
        assert_eq!(stable_key(r"C:\Temp\a.png"), stable_key(r"C:\Temp\sub\..\a.png"));
        assert_eq!(stable_key(r"C:\Temp\a.png"), stable_key("C:/Temp/a.png"));
    }

    #[cfg(windows)]
    #[test]
    fn what_is_full_stays_as_it_is() {
        let mut count = 0;
        for path in [
            r"C:\Users\someone\Pictures\oddsnap_1.png", r"c:\first folder\picture (2).PNG", r"C:\shots1\..\other", r"C:\shots1\lpt1.png", r"C:\shots1\nul", r"C:\shots1.\picture",
            r"C:\shots1\picture ", r"C:\shots1\\picture", "C:/shots1/picture", r"C:\shots1\", r"C:shots1", r"\\server\share\picture", r"C:\", "", r"C:\shots1\CONIN$.png", r"C:\shots1\COM1 .png",
        ] {
            let asked = std::path::absolute(path).ok().map(|path| text(&path));
            assert_eq!(full(path), asked, "{path}");
            count += usize::from(is_full(path));
        }
        assert_eq!(count, 2);
    }

    #[cfg(not(windows))]
    #[test]
    fn a_disk_that_is_not_there_is_not_the_disk_of_the_system() {
        for (path, start) in [
            ("/home/me/a.png", "/"), ("/media/me/USB/shots/a.png", "/media/me/USB"), ("/run/media/me/USB/a.png", "/run/media/me/USB"),
            ("/mnt/b/a.png", "/mnt/b"), ("/Volumes/USB/a.png", "/Volumes/USB"), ("/mnt/a.png", "/"), ("/media/a.png", "/"), ("a.png", ""),
        ] {
            assert_eq!(root(path), Path::new(start), "{path}");
        }
        assert!(is_root_there("/a.png") && !is_root_there("/media/nobody/not there/a.png"));
    }

    #[cfg(windows)]
    #[test]
    fn finds_the_start_of_a_path() {
        assert_eq!(root(r"Q:\shots\a.png"), Path::new(r"Q:\"));
        assert_eq!(root(r"\\server\share\a.png"), Path::new(r"\\server\share\"));
        assert_eq!(root("a.png"), Path::new(""));
        assert!(is_within(r"C:\Stickers\a.gif", r"c:\stickers"));
        assert!(!is_within(r"C:\Stickers-Archive\a.gif", r"C:\Stickers"));
        assert!(!is_within(r"C:\Stickers\..\a.gif", r"C:\Stickers"));
        assert!(!is_within(r"C:\a.gif", ""));
    }
}
