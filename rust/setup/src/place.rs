//! Which copy of the program this is, and where it keeps its files.

use crate::files::{is_inside, same};
use crate::names::{Folders, Names};
use semver::Version;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// By the installer, in `%LOCALAPPDATA%\JasperDevs.OddSnap`.
    Installed,
    /// The zip. It has the same folders as an installed one, and a file `.portable`.
    Portable,
    /// From the Microsoft Store, which installs, updates and removes it.
    Store,
    /// In `Programs\OddSnap`, where versions before the installer put themselves.
    OldInstall,
    /// Only the program, somewhere. It counts as portable.
    Loose,
}

/// What `sq.version` next to the program says.
#[derive(Clone, Debug, PartialEq)]
pub struct Package {
    pub id: String,
    pub version: Version,
    pub channel: String,
    /// What Windows groups the windows of the program by. The shortcut of the installer has it too.
    pub app_id: String,
}

impl Package {
    pub(crate) fn read(manifest: &str) -> Option<Self> {
        let tag = |name: &str| {
            let (_, rest) = manifest.split_once(&format!("<{name}>"))?;
            Some(rest.split_once(&format!("</{name}>"))?.0.trim().to_owned())
        };
        Some(Self {
            id: tag("id")?,
            version: Version::parse(&tag("version")?).ok()?,
            channel: tag("channel").unwrap_or_default(),
            app_id: tag("shortcutAmuid").unwrap_or_default(),
        })
    }
}

#[derive(Clone, Debug)]
pub struct Copy {
    pub kind: Kind,
    pub program: PathBuf,
    /// For an installed or portable copy the folder with Update.exe. Updates replace `current` in it, with the program.
    pub root: PathBuf,
    /// Only for an installed or portable copy.
    pub package: Option<Package>,
}

/// What Windows says about the program that runs.
#[derive(Clone, Copy, Debug, Default)]
pub struct Known<'a> {
    /// The folder of the Store package that it runs in.
    pub store_folder: Option<&'a Path>,
    /// Where an old installation registered itself.
    pub old_install: Option<&'a Path>,
}

impl Copy {
    pub fn find(program: &Path, known: Known) -> Self {
        let folder = program.parent().unwrap_or(Path::new("")).to_owned();
        let copy = |kind, root: &Path, package| Self { kind, program: program.to_owned(), root: root.to_owned(), package };
        // The package folder alone doesn't tell: a program that a packaged one started counts as part of that package.
        if known.store_folder.is_some_and(|store| is_inside(program, store)) {
            return copy(Kind::Store, &folder, None);
        }
        if let (Some(root), Ok(manifest)) = (folder.parent(), fs::read_to_string(folder.join("sq.version"))) {
            let package = Package::read(&manifest).filter(|_| root.join("Update.exe").exists());
            if package.is_some() {
                let kind = if root.join(".portable").exists() { Kind::Portable } else { Kind::Installed };
                return copy(kind, root, package);
            }
        }
        let is_old = !is_build(program) && known.old_install.is_some_and(|old| old.is_dir() && same(old, &folder));
        copy(if is_old { Kind::OldInstall } else { Kind::Loose }, &folder, None)
    }

    pub fn updater(&self) -> PathBuf {
        self.root.join("Update.exe")
    }

    pub fn packages(&self) -> PathBuf {
        self.root.join("packages")
    }

    /// The others open the page with the installer.
    pub fn can_update_itself(&self) -> bool {
        self.package.is_some()
    }

    /// Windows lists and starts the Store copy itself, and one from a build folder must not take over from the
    /// installed one.
    pub fn leaves_windows_alone(&self) -> bool {
        self.kind == Kind::Store || is_build(&self.program)
    }
}

fn is_build(path: &Path) -> bool {
    let path = format!("{}\\", path.to_string_lossy().replace('/', "\\").to_lowercase());
    ["\\bin\\debug\\", "\\bin\\release\\", "\\obj\\", "\\target\\debug\\", "\\target\\release\\", "\\target\\trial\\"]
        .iter()
        .any(|part| path.contains(part))
}

/// Where everything is kept.
#[derive(Clone, Debug, PartialEq)]
pub struct Places {
    /// Everything is next to the program, and nothing anywhere else.
    pub is_portable: bool,
    /// Settings, logs and the parts that are downloaded later.
    pub data: PathBuf,
    pub history: PathBuf,
    /// Where captures are saved unless the user chose another folder.
    pub captures: PathBuf,
}

impl Places {
    /// `store_data` is the folder that Windows gives the Store copy. The usual one would only look right to itself.
    pub fn of(copy: &Copy, names: &Names, folders: &Folders, store_data: Option<PathBuf>) -> Self {
        let usual = folders.app_data.join(&names.title);
        let in_windows = |data| Self {
            is_portable: false,
            data,
            history: folders.pictures.join(format!("{} History", names.title)),
            captures: folders.pictures.join(&names.title),
        };
        match copy.kind {
            Kind::Store => in_windows(store_data.unwrap_or(usual)),
            Kind::Installed | Kind::OldInstall => in_windows(usual),
            // Before 0.10 a portable copy kept everything where an installed one does. It stays there, or people who
            // update would start over.
            Kind::Portable if has_older_data(names, folders) => in_windows(usual),
            Kind::Portable | Kind::Loose => {
                let mut data = copy.root.join(&names.title);
                // On Linux and macOS the program has that name.
                if data.is_file() {
                    data = copy.root.join(format!("{} Data", names.title));
                }
                Self { is_portable: true, history: data.join("History"), captures: copy.root.join("Screenshots"), data }
            }
        }
    }

    pub fn settings(&self) -> PathBuf {
        self.data.join("settings.json")
    }

    pub fn logs(&self) -> PathBuf {
        self.data.join("logs")
    }

    /// Some portable versions had their data in the folder that updates replace. Moves it out, before anything is read.
    pub fn rescue_old_data(&self, copy: &Copy, names: &Names) {
        let old = copy.root.join("current").join(&names.title);
        if self.is_portable && copy.kind == Kind::Portable && old.is_dir() && !self.data.exists() {
            // If it fails the old data stays where it was.
            let _ = fs::rename(old, &self.data);
        }
    }
}

fn has_older_data(names: &Names, folders: &Folders) -> bool {
    std::iter::once(&names.title).chain(&names.older).any(|name| folders.app_data.join(name).join("settings.json").is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{install, Temp};

    #[test]
    fn only_the_copy_in_its_own_package_folder_is_the_one_of_the_store() {
        let store = Path::new(r"C:\Program Files\WindowsApps\Jasper.OddSnap_1.10.22.0_x64__abc");
        let other = Path::new(r"C:\Program Files\WindowsApps\Microsoft.PowerShell_7_x64__abc");
        let is_store = |folder, program: &str| Copy::find(Path::new(program), Known { store_folder: folder, ..Known::default() }).kind == Kind::Store;
        let installed = r"C:\Users\nobody\AppData\Local\JasperDevs.OddSnap\current\OddSnap.exe";
        assert!(is_store(Some(store), r"C:\Program Files\WindowsApps\Jasper.OddSnap_1.10.22.0_x64__abc\OddSnap.exe"));
        assert!(!cfg!(windows) || is_store(Some(store), r"c:\program files\windowsapps\jasper.oddsnap_1.10.22.0_x64__abc\ODDSNAP.EXE"));
        assert!(!is_store(None, installed));
        // Started from a packaged terminal.
        assert!(!is_store(Some(other), installed));
        assert!(!is_store(Some(store), r"C:\Program Files\WindowsApps\Jasper.OddSnap_1.10.22.0_x64__abc2\OddSnap.exe"));
    }

    #[test]
    fn each_kind_of_copy_keeps_its_files_in_its_place() {
        let temp = Temp::new();
        let (names, folders) = (temp.names(), temp.folders());
        let places = |copy: &Copy| Places::of(copy, &names, &folders, None);

        let installed = install(&temp.path("installed"), "1.0.0", false);
        assert_eq!((installed.kind, installed.package.as_ref().unwrap().channel.as_str()), (Kind::Installed, "win-x64"));
        let usual = places(&installed);
        assert_eq!(usual.settings(), folders.app_data.join("OddSnapRustTest").join("settings.json"));
        assert_eq!(usual.history, folders.pictures.join("OddSnapRustTest History"));
        assert_eq!(usual.captures, folders.pictures.join("OddSnapRustTest"));

        let portable = install(&temp.path("portable"), "1.0.0", true);
        let beside = places(&portable);
        assert!(beside.is_portable && portable.kind == Kind::Portable);
        assert_eq!(beside.data, portable.root.join("OddSnapRustTest"));
        assert_eq!(beside.history, beside.data.join("History"));
        assert_eq!(beside.captures, portable.root.join("Screenshots"));

        let program = temp.path("alone").join("OddSnapRustTest.exe");
        fs::create_dir_all(temp.path("alone")).unwrap();
        let loose = Copy::find(&program, Known::default());
        assert_eq!((loose.kind, places(&loose).data), (Kind::Loose, temp.path("alone").join("OddSnapRustTest")));
        let alone = temp.path("alone");
        assert_eq!(Copy::find(&program, Known { old_install: Some(&alone), ..Known::default() }).kind, Kind::OldInstall);
        let gone = temp.path("gone");
        assert_eq!(Copy::find(&program, Known { old_install: Some(&gone), ..Known::default() }).kind, Kind::Loose);
    }

    // 0.10 gave the portable copy a folder of its own, and everyone who updated one lost their settings and history.
    #[test]
    fn a_portable_copy_keeps_the_data_that_earlier_versions_left() {
        for (folder, keeps) in [(Some("OddSnapRustTest"), true), (Some("OddSnapRustOld"), true), (None, false)] {
            let temp = Temp::new();
            let (names, folders) = (temp.names(), temp.folders());
            fs::create_dir_all(folders.app_data.join("Something else")).unwrap();
            if let Some(folder) = folder {
                fs::create_dir_all(folders.app_data.join(folder)).unwrap();
                fs::write(folders.app_data.join(folder).join("settings.json"), "{}").unwrap();
            }
            let portable = install(&temp.path("portable"), "1.0.0", true);
            assert_eq!(!Places::of(&portable, &names, &folders, None).is_portable, keeps);
        }
    }

    #[test]
    fn data_is_moved_out_of_the_folder_that_updates_replace() {
        let temp = Temp::new();
        let (names, folders) = (temp.names(), temp.folders());
        let portable = install(&temp.path("portable"), "1.0.0", true);
        let old = portable.root.join("current").join("OddSnapRustTest");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("settings.json"), "mine").unwrap();
        let places = Places::of(&portable, &names, &folders, None);
        places.rescue_old_data(&portable, &names);
        assert_eq!(fs::read_to_string(places.settings()).unwrap(), "mine");
        assert!(!old.exists());
        // Never over what is there.
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("settings.json"), "other").unwrap();
        places.rescue_old_data(&portable, &names);
        assert_eq!(fs::read_to_string(places.settings()).unwrap(), "mine");
    }

    #[test]
    fn copies_from_a_build_folder_leave_windows_alone() {
        for (program, is) in [
            (r"C:\code\odd-snap\src\OddSnap\bin\Debug\net10.0\OddSnap.exe", true),
            (r"C:\code\odd-snap\rust\target\release\OddSnap.exe", true),
            ("C:/code/odd-snap/rust/target/trial/OddSnap.exe", true),
            (r"D:\Tools\OddSnap\current\OddSnap.exe", false),
        ] {
            assert_eq!(is_build(Path::new(program)), is, "{program}");
        }
    }
}
