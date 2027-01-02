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
    /// The one file that Linux has. It is mounted somewhere else every time it is started.
    AppImage,
    /// `OddSnap.app` on macOS.
    Bundle,
    /// Only the program, on Linux or macOS, such as from a package of the distribution. It is not portable.
    Bare,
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
    /// What starts it. For an AppImage that is the image.
    pub program: PathBuf,
    /// For an installed or portable copy the folder with Update.exe. Updates replace `current` in it, with the program.
    /// For an AppImage the folder inside of it, with the program and UpdateNix. For macOS the bundle, `OddSnap.app`.
    pub root: PathBuf,
    /// Only for a copy that was made with `vpk` and can update itself.
    pub package: Option<Package>,
    /// Where updates wait. Empty when there is no package.
    pub updates: PathBuf,
}

/// What the system says about the program that runs.
#[derive(Clone, Copy, Debug, Default)]
pub struct Known<'a> {
    /// The folder of the Store package that it runs in.
    pub store_folder: Option<&'a Path>,
    /// Where an old installation registered itself.
    pub old_install: Option<&'a Path>,
    /// `APPIMAGE`, which every AppImage gets. Programs that it starts have it too.
    pub image: Option<&'a Path>,
    /// Only on Linux and macOS: where the updater keeps the packages of all programs.
    pub updates: Option<&'a Path>,
}

impl Copy {
    pub fn find(program: &Path, known: Known) -> Self {
        let folder = program.parent().unwrap_or(Path::new("")).to_owned();
        if let Some(updates) = known.updates {
            return Self::find_without_windows(program, folder, known.image, updates);
        }
        let copy = |kind, root: &Path, package: Option<Package>| {
            let updates = if package.is_some() { root.join("packages") } else { PathBuf::new() };
            Self { kind, program: program.to_owned(), root: root.to_owned(), package, updates }
        };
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

    fn find_without_windows(program: &Path, folder: PathBuf, image: Option<&Path>, updates: &Path) -> Self {
        let package = |updater: &str| {
            let package = Package::read(&fs::read_to_string(folder.join("sq.version")).ok()?)?;
            folder.join(updater).exists().then_some(package)
        };
        let copy = |kind, program: &Path, root: &Path, package: Option<Package>| {
            let updates = package.as_ref().map(|package| updates.join(&package.id).join("packages")).unwrap_or_default();
            Self { kind, program: program.to_owned(), root: root.to_owned(), package, updates }
        };
        // A program that was started from another AppImage has that one in `APPIMAGE`. In `/usr/bin` it is not mounted.
        let is_mounted = folder.ends_with("usr/bin") && folder.ancestors().nth(3).is_some();
        if let Some(image) = image.filter(|_| is_mounted) {
            return copy(Kind::AppImage, image, &folder, package("UpdateNix").filter(|_| image.is_file()));
        }
        let bundle = folder.ancestors().nth(2).filter(|bundle| bundle.extension().is_some_and(|ending| ending == "app"));
        if let Some(bundle) = bundle.filter(|_| folder.ends_with("Contents/MacOS")) {
            return copy(Kind::Bundle, program, bundle, package("UpdateMac"));
        }
        copy(if is_build(program) { Kind::Loose } else { Kind::Bare }, program, &folder, None)
    }

    /// The program that puts updates in place.
    pub fn updater(&self) -> PathBuf {
        match self.kind {
            Kind::AppImage => self.root.join("UpdateNix"),
            Kind::Bundle => self.root.join("Contents/MacOS/UpdateMac"),
            _ => self.root.join("Update.exe"),
        }
    }

    pub fn packages(&self) -> PathBuf {
        self.updates.clone()
    }

    /// The others open the page with the installer.
    pub fn can_update_itself(&self) -> bool {
        self.package.is_some()
    }

    /// Windows lists and starts the Store copy itself, and one from a build folder must not take over from the
    /// installed one. The same counts on every system.
    pub fn leaves_windows_alone(&self) -> bool {
        self.kind == Kind::Store || is_build(&self.program)
    }
}

fn is_build(path: &Path) -> bool {
    let path = format!("{}\\", path.to_string_lossy().replace('/', "\\").to_lowercase());
    if ["\\bin\\debug\\", "\\bin\\release\\", "\\obj\\"].iter().any(|part| path.contains(part)) {
        return true;
    }
    // With --target Cargo puts the target triple before the profile. pack.sh uses target/released as its root.
    path.split("\\target\\").skip(1).any(|tail| {
        let mut parts = tail.strip_prefix("released\\").unwrap_or(tail).split('\\');
        let first = parts.next().unwrap_or_default();
        let profile = if first.matches('-').count() >= 2 { parts.next().unwrap_or_default() } else { first };
        matches!(profile, "debug" | "release" | "trial")
    })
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
        let usual_places = |data| Self {
            is_portable: false,
            data,
            history: folders.pictures.join(format!("{} History", names.title)),
            captures: folders.pictures.join(&names.title),
        };
        match copy.kind {
            Kind::Store => usual_places(store_data.unwrap_or(usual)),
            Kind::Installed | Kind::OldInstall | Kind::AppImage | Kind::Bundle | Kind::Bare => usual_places(usual),
            // Before 0.10 a portable copy kept everything where an installed one does. It stays there, or people who
            // update would start over.
            Kind::Portable if has_older_data(names, folders) => usual_places(usual),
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
    use crate::testing::{app_image, bundle, install, Temp};

    #[cfg(windows)]
    #[test]
    fn only_the_copy_in_its_own_package_folder_is_the_one_of_the_store() {
        let store = Path::new(r"C:\Program Files\WindowsApps\Jasper.OddSnap_1.10.22.0_x64__abc");
        let other = Path::new(r"C:\Program Files\WindowsApps\Microsoft.PowerShell_7_x64__abc");
        let is_store = |folder, program: &str| Copy::find(Path::new(program), Known { store_folder: folder, ..Known::default() }).kind == Kind::Store;
        let installed = r"C:\Users\nobody\AppData\Local\JasperDevs.OddSnap\current\OddSnap.exe";
        assert!(is_store(Some(store), r"C:\Program Files\WindowsApps\Jasper.OddSnap_1.10.22.0_x64__abc\OddSnap.exe"));
        assert!(is_store(Some(store), r"c:\program files\windowsapps\jasper.oddsnap_1.10.22.0_x64__abc\ODDSNAP.EXE"));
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

    fn without_windows<'a>(temp: &'a Temp, image: Option<&'a Path>, updates: &'a Path) -> impl Fn(&str) -> Copy + 'a {
        move |program| Copy::find(&temp.path(program), Known { image, updates: Some(updates), ..Known::default() })
    }

    #[test]
    fn an_app_image_is_known_by_its_file() {
        let temp = Temp::new();
        let copy = app_image(&temp, "OddSnap a.AppImage", "1.0.0");
        assert_eq!((copy.kind, copy.program.clone()), (Kind::AppImage, temp.path("OddSnap a.AppImage")));
        assert_eq!(copy.updater(), copy.root.join("UpdateNix"));
        assert_eq!(copy.packages(), temp.path("velopack").join("Test.OddSnapRustTest").join("packages"));
        assert!(copy.can_update_itself() && !copy.leaves_windows_alone());
        let places = Places::of(&copy, &temp.names(), &temp.folders(), None);
        assert_eq!((places.is_portable, places.data), (false, temp.path("Roaming").join("OddSnapRustTest")));

        // The variable of another AppImage, such as a terminal.
        let (image, updates) = (temp.path("OddSnap a.AppImage"), temp.path("velopack"));
        let find = without_windows(&temp, Some(&image), &updates);
        assert_eq!(find("home/OddSnap").kind, Kind::Bare);
        assert_eq!(Copy::find(Path::new("/usr/bin/oddsnap"), Known { image: Some(&image), updates: Some(&updates), ..Known::default() }).kind, Kind::Bare);
        // Taken out of the image.
        assert_eq!(without_windows(&temp, None, &updates)("mount-1.0.0/usr/bin/OddSnapRustTest").kind, Kind::Bare);
        fs::remove_file(&image).unwrap();
        let gone = find(&format!("{}/OddSnapRustTest", copy.root.strip_prefix(temp.path("")).unwrap().display()));
        assert!(gone.kind == Kind::AppImage && !gone.can_update_itself());
    }

    #[test]
    fn a_bundle_is_known_by_its_folders() {
        let temp = Temp::new();
        let copy = bundle(&temp, "OddSnapRustTest.app", "1.0.0");
        assert_eq!((copy.kind, copy.root.clone()), (Kind::Bundle, temp.path("OddSnapRustTest.app")));
        assert!(copy.updater().exists() && copy.can_update_itself());
        assert_eq!(copy.packages(), temp.path("velopack").join("Test.OddSnapRustTest").join("packages"));
        assert!(!Places::of(&copy, &temp.names(), &temp.folders(), None).is_portable);
        fs::remove_file(copy.updater()).unwrap();
        let updates = temp.path("velopack");
        let find = without_windows(&temp, None, &updates);
        let without = find("OddSnapRustTest.app/Contents/MacOS/OddSnapRustTest");
        assert!(without.kind == Kind::Bundle && !without.can_update_itself() && without.packages() == Path::new(""));
        assert_eq!(find("Contents/MacOS/OddSnap").kind, Kind::Bare);
    }

    #[test]
    fn without_windows_only_a_build_keeps_its_data_beside_it() {
        let temp = Temp::new();
        let updates = temp.path("velopack");
        let find = without_windows(&temp, None, &updates);
        let is_portable = |copy: &Copy| Places::of(copy, &temp.names(), &temp.folders(), None).is_portable;
        let (built, bare) = (find("rust/target/release/OddSnap"), find("opt/OddSnap"));
        assert!(built.kind == Kind::Loose && is_portable(&built) && built.leaves_windows_alone());
        assert!(bare.kind == Kind::Bare && !is_portable(&bare) && !bare.leaves_windows_alone());
    }

    #[test]
    fn copies_from_a_build_folder_leave_windows_alone() {
        for (program, is) in [
            (r"C:\code\odd-snap\src\OddSnap\bin\Debug\net10.0\OddSnap.exe", true),
            (r"C:\code\odd-snap\rust\target\release\OddSnap.exe", true),
            ("C:/code/odd-snap/rust/target/trial/OddSnap.exe", true),
            (r"C:\code\odd-snap\rust\target\i686-pc-windows-msvc\debug\deps\tests.exe", true),
            (r"C:\code\odd-snap\rust\target\released\x86_64-pc-windows-msvc\release\oddsnap-rust.exe", true),
            ("/home/a/odd-snap/rust/target/aarch64-unknown-linux-gnu/trial/oddsnap-rust", true),
            ("/home/a/target/downloads/release/OddSnap", false),
            ("/home/a/odd-snap/src/OddSnap.Desktop/bin/Release/net9.0/OddSnap", true),
            (r"D:\Tools\OddSnap\current\OddSnap.exe", false),
        ] {
            assert_eq!(is_build(Path::new(program)), is, "{program}");
        }
    }
}
