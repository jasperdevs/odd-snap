//! Where things are, the same as .NET finds them: the C# version left its files there.

use super::System;
use crate::names::Folders;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

type Variables<'a> = &'a dyn Fn(&str) -> Option<OsString>;

/// Only whole paths count.
fn whole(path: OsString) -> Option<PathBuf> {
    path.as_encoded_bytes().starts_with(b"/").then(|| path.into())
}

pub fn folders(system: System, home: &Path, variable: Variables, read: &dyn Fn(&Path) -> Option<String>) -> Folders {
    if system == System::Mac {
        let support = home.join("Library/Application Support");
        return Folders { app_data: support.clone(), local_app_data: support, pictures: home.join("Pictures") };
    }
    let folder = |name: &str| variable(name).and_then(whole);
    let config = folder("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
    // In many languages this folder has another name.
    let chosen = || read(&config.join("user-dirs.dirs")).and_then(|text| pictures(&text, home));
    Folders {
        pictures: folder("XDG_PICTURES_DIR").or_else(chosen).unwrap_or_else(|| home.join("Pictures")),
        local_app_data: folder("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share")),
        app_data: config,
    }
}

/// From `user-dirs.dirs`, which has lines like `XDG_PICTURES_DIR="$HOME/Bilder"`.
fn pictures(text: &str, home: &Path) -> Option<PathBuf> {
    text.lines().find_map(|line| {
        let value = line.trim_start().strip_prefix("XDG_PICTURES_DIR")?.trim_start().strip_prefix('=')?;
        let (path, _) = value.trim_start().strip_prefix('"')?.split_once('"')?;
        match path.strip_prefix("$HOME/") {
            Some(rest) => Some(home.join(rest.trim_start_matches('/'))),
            None => path.starts_with('/').then(|| path.into()),
        }
    })
}

/// Where the updater keeps packages. There is a folder with the name of the package in it.
pub fn updates(system: System, home: &Path) -> PathBuf {
    match system {
        System::Linux => "/var/tmp/velopack".into(),
        System::Mac => home.join("Library/Caches/velopack"),
    }
}

/// For the lock. The one for programs that run is emptied when the user signs out.
pub fn runtime(variable: Variables) -> PathBuf {
    variable("XDG_RUNTIME_DIR").and_then(whole).unwrap_or_else(|| temporary(variable))
}

/// As .NET has it.
pub fn temporary(variable: Variables) -> PathBuf {
    variable("TMPDIR").filter(|path| !path.is_empty()).unwrap_or_else(|| "/tmp".into()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(system: System, variables: &[(&str, &str)], user_dirs: &str) -> Folders {
        let variable = |name: &str| variables.iter().find(|(other, _)| *other == name).map(|(_, value)| value.into());
        folders(system, Path::new("/home/a"), &variable, &|path| {
            assert!(path.ends_with("user-dirs.dirs"));
            (!user_dirs.is_empty()).then(|| user_dirs.to_owned())
        })
    }

    #[test]
    fn linux_has_the_folders_of_the_xdg_rules() {
        let usual = find(System::Linux, &[("XDG_CONFIG_HOME", ""), ("XDG_DATA_HOME", "not/whole")], "");
        assert_eq!(usual.app_data, Path::new("/home/a/.config"));
        assert_eq!(usual.local_app_data, Path::new("/home/a/.local/share"));
        assert_eq!(usual.pictures, Path::new("/home/a/Pictures"));
        let others = [("XDG_CONFIG_HOME", "/c"), ("XDG_DATA_HOME", "/d"), ("XDG_PICTURES_DIR", "/p")];
        let set = find(System::Linux, &others, "XDG_PICTURES_DIR=\"/other\"");
        assert_eq!((set.app_data, set.local_app_data, set.pictures), ("/c".into(), "/d".into(), "/p".into()));
    }

    #[test]
    fn pictures_can_have_another_name() {
        for (line, folder) in [
            ("XDG_PICTURES_DIR=\"$HOME/Bilder\"", "/home/a/Bilder"),
            ("# XDG_PICTURES_DIR=\"/no\"\n  XDG_PICTURES_DIR = \"/media/Meine Bilder\" # x", "/media/Meine Bilder"),
            ("XDG_MUSIC_DIR=\"/m\"\nXDG_PICTURES_DIR=\"relative\"", "/home/a/Pictures"),
            ("XDG_PICTURES_DIR=\"$HOME/open", "/home/a/Pictures"),
            ("XDG_PICTURES_DIR=\"\"", "/home/a/Pictures"),
        ] {
            assert_eq!(find(System::Linux, &[], line).pictures, Path::new(folder), "{line}");
        }
    }

    #[test]
    fn a_mac_keeps_everything_in_the_library() {
        let mac = find(System::Mac, &[("XDG_CONFIG_HOME", "/c")], "");
        assert_eq!(mac.app_data, Path::new("/home/a/Library/Application Support"));
        assert_eq!((mac.local_app_data, mac.pictures), (mac.app_data, "/home/a/Pictures".into()));
        assert_eq!(updates(System::Mac, Path::new("/home/a")), Path::new("/home/a/Library/Caches/velopack"));
        assert_eq!(updates(System::Linux, Path::new("/home/a")), Path::new("/var/tmp/velopack"));
    }

    #[test]
    fn the_lock_is_in_the_folder_of_the_user_when_there_is_one() {
        assert_eq!(runtime(&|name| (name == "XDG_RUNTIME_DIR").then(|| "/run/user/1000".into())), Path::new("/run/user/1000"));
        assert_eq!(runtime(&|name| (name == "TMPDIR").then(|| "/var/folders/x/T/".into())), Path::new("/var/folders/x/T"));
        assert_eq!(runtime(&|_| None), Path::new("/tmp"));
    }
}
