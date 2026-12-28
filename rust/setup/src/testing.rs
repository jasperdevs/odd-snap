//! A made-up program in a folder of its own. Nothing here touches the real one.

use crate::names::{Folders, Names};
use crate::place::{Copy, Known};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

pub struct Temp(PathBuf);

impl Temp {
    pub fn new() -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let folder = format!("oddsnap-rust-setup-{}-{}", std::process::id(), NUMBER.fetch_add(1, Ordering::Relaxed));
        let folder = std::env::temp_dir().join(folder);
        fs::create_dir_all(&folder).unwrap();
        // Without the short names of Windows, such as RUNNER~1.
        let folder = fs::canonicalize(&folder).unwrap();
        Self(folder.to_str().and_then(|folder| folder.strip_prefix(r"\\?\")).map_or(folder.clone(), PathBuf::from))
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn folders(&self) -> Folders {
        Folders { app_data: self.path("Roaming"), local_app_data: self.path("Local"), pictures: self.path("Pictures") }
    }

    pub fn names(&self) -> Names {
        let own = self.0.file_name().unwrap().to_string_lossy().into_owned();
        Names {
            title: "OddSnapRustTest".into(),
            package: "Test.OddSnapRustTest".into(),
            program: "OddSnapRustTest.exe".into(),
            older: vec!["OddSnapRustOld".into()],
            lock: format!("{own}-lock"),
            pipe: format!("{own}-pipe-"),
            ..Names::oddsnap()
        }
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn manifest(version: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?>\n<package>\n<metadata>\n<id>Test.OddSnapRustTest</id>\n<title>Test</title>\n<version>{version}</version>\n\
         <channel>win-x64</channel>\n<shortcutAmuid>velopack.Test</shortcutAmuid>\n</metadata>\n</package>"
    )
}

/// The folders as the installer or the portable zip makes them.
pub fn install(root: &Path, version: &str, is_portable: bool) -> Copy {
    let program = root.join("current").join("OddSnapRustTest.exe");
    fs::create_dir_all(root.join("current")).unwrap();
    fs::write(root.join("current").join("sq.version"), manifest(version)).unwrap();
    fs::write(&program, "program").unwrap();
    fs::write(root.join("Update.exe"), "old updater").unwrap();
    if is_portable {
        fs::write(root.join(".portable"), "").unwrap();
    }
    Copy::find(&program, Known::default())
}

fn unix_program(temp: &Temp, folder: &Path, updater: &str, version: &str, image: Option<&Path>) -> Copy {
    fs::create_dir_all(folder).unwrap();
    for (name, content) in [("OddSnapRustTest", "program"), (updater, "old updater"), ("sq.version", &manifest(version))] {
        fs::write(folder.join(name), content).unwrap();
    }
    Copy::find(&folder.join("OddSnapRustTest"), Known { image, updates: Some(&temp.path("velopack")), ..Known::default() })
}

/// An AppImage, with what is in it mounted beside it.
pub fn app_image(temp: &Temp, name: &str, version: &str) -> Copy {
    let image = temp.path(name);
    fs::write(&image, "image").unwrap();
    unix_program(temp, &temp.path(&format!("mount {name}")).join("usr/bin"), "UpdateNix", version, Some(&image))
}

pub fn bundle(temp: &Temp, name: &str, version: &str) -> Copy {
    unix_program(temp, &temp.path(name).join("Contents/MacOS"), "UpdateMac", version, None)
}

/// An update as the release has it.
pub fn package(version: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    let updater = format!("updater of {version}");
    for (name, content) in [
        ("Test.OddSnapRustTest.nuspec", manifest(version).as_str()),
        ("lib/app/OddSnapRustTest.exe", "new program"),
        ("lib/app/Squirrel.exe", &updater),
    ] {
        zip.start_file(name, options).unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// The C# code, to compare texts with.
pub fn sources_of_the_app() -> String {
    fn read(folder: &Path, all: &mut String) {
        for entry in fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                read(&path, all);
            } else if path.extension().is_some_and(|ending| ending == "cs") {
                all.push_str(&fs::read_to_string(path).unwrap());
            }
        }
    }
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/OddSnap");
    let mut all = String::new();
    ["App", "Services", "UI"].iter().for_each(|part| read(&app.join(part), &mut all));
    all
}
