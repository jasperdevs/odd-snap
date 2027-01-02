//! What Linux and macOS know about the program: starting with them, and the menu of a Linux desktop.

use super::entry_texts::{agent, desktop, program_of_agent, program_of_desktop, Entry};
use super::System;
use crate::files::{is_inside, same};
use crate::names::{Folders, Names};
use crate::place::{Copy, Kind};
use std::fs;
use std::io::{ErrorKind, Result};
use std::path::{Path, PathBuf};

/// Such as `include_bytes!` gives. Only Linux needs it: the bundle of a Mac has its own.
#[cfg(any(target_os = "linux", test))]
const ICON: &[u8] = include_bytes!("../../../../src/OddSnap.Desktop/Assets/oddsnap.png");
#[cfg(not(any(target_os = "linux", test)))]
const ICON: &[u8] = &[];

/// What the system knows about the program. Never changes entries of another copy that still exists.
pub struct Entries<'a> {
    pub copy: &'a Copy,
    pub names: &'a Names,
    folders: Folders,
    system: System,
}

impl<'a> Entries<'a> {
    #[cfg(unix)]
    pub fn new(copy: &'a Copy, names: &'a Names, folders: &Folders) -> Self {
        Self { copy, names, folders: folders.clone(), system: System::HERE }
    }

    /// Not from a build folder.
    pub fn can_start_with_system(&self) -> bool {
        !self.copy.leaves_windows_alone()
    }

    /// Every program in the Applications folder of a Mac is in its list already.
    pub fn can_have_shortcut(&self) -> bool {
        self.system == System::Linux && !self.copy.leaves_windows_alone()
    }

    /// At every start, on another thread. Corrects the paths, so entries that another copy wrote now start this one.
    /// Everything is tried, and the first error is given.
    pub fn at_start(&self, starts_with_system: bool, has_shortcut: bool) -> Result<()> {
        self.set_starts_with_system(starts_with_system).and(self.set_shortcut(has_shortcut))
    }

    /// Counts from the next time the user signs in.
    pub fn set_starts_with_system(&self, on: bool) -> Result<()> {
        if !self.can_start_with_system() {
            return Ok(());
        }
        let path = self.startup();
        if !on {
            return self.remove(&path).map(drop);
        }
        let program = self.copy.program.to_string_lossy();
        let text = match self.system {
            System::Linux => desktop(self.names, &program, Entry::Startup),
            System::Mac => agent(self.names, &program),
        };
        write(&path, text.as_bytes())
    }

    /// The entry in the menu, which is also what the list of programs is made from.
    pub fn set_shortcut(&self, on: bool) -> Result<()> {
        if !self.can_have_shortcut() {
            return Ok(());
        }
        if on {
            let text = desktop(self.names, &self.copy.program.to_string_lossy(), Entry::Menu);
            // The picture first: desktops look for it as soon as the entry is there.
            return write(&self.icon(), ICON).and(write(&self.menu(), text.as_bytes()));
        }
        if self.remove(&self.menu())? {
            delete(&self.icon())?;
        }
        Ok(())
    }

    /// Before `remove_data` and `remove_program`.
    pub fn remove_all(&self) -> Result<()> {
        // With this one KDE lets the program take pictures of the screen.
        let pictures = if self.can_have_shortcut() { self.remove(&self.kde()).map(drop) } else { Ok(()) };
        self.set_starts_with_system(false).and(self.set_shortcut(false)).and(pictures)
    }

    /// Says whether it is gone.
    fn remove(&self, path: &Path) -> Result<bool> {
        let text = match fs::read(path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(true),
            Err(error) => return Err(error),
        };
        let program = match self.system {
            System::Linux => program_of_desktop(&text),
            System::Mac => program_of_agent(&text),
        };
        if !self.may_remove(program.as_deref().map(Path::new)) {
            return Ok(false);
        }
        delete(path).map(|()| true)
    }

    /// True when it starts this copy, or one that is gone.
    fn may_remove(&self, program: Option<&Path>) -> bool {
        let Some(program) = program else { return true };
        // The entry for KDE has the program inside of the AppImage.
        let is_in_image = || self.copy.kind == Kind::AppImage && is_inside(program, &self.copy.root);
        !program.exists() || same(program, &self.copy.program) || is_in_image()
    }

    fn startup(&self) -> PathBuf {
        match self.system {
            System::Linux => self.folders.app_data.join("autostart").join(format!("{}.desktop", self.names.id())),
            // Beside `Application Support`.
            System::Mac => self.folders.app_data.with_file_name("LaunchAgents").join(format!("{}.plist", self.names.id())),
        }
    }

    fn menu(&self) -> PathBuf {
        self.folders.local_app_data.join("applications").join(format!("{}.desktop", self.names.id()))
    }

    fn kde(&self) -> PathBuf {
        self.folders.local_app_data.join("applications").join(format!("{}.pictures.desktop", self.names.id()))
    }

    fn icon(&self) -> PathBuf {
        self.folders.local_app_data.join("icons/hicolor/512x512/apps").join(format!("{}.png", self.names.id()))
    }
}

/// Desktops notice every change, so one that is right stays as it is.
fn write(path: &Path, content: &[u8]) -> Result<()> {
    if fs::read(path).is_ok_and(|old| old == content) {
        return Ok(());
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, content)
}

/// One that is not there is no error.
fn delete(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{app_image, bundle, Temp};

    fn entries<'a>(copy: &'a Copy, names: &'a Names, temp: &Temp, system: System) -> Entries<'a> {
        Entries { copy, names, folders: temp.folders(), system }
    }

    #[test]
    fn linux_gets_an_entry_in_the_menu_and_one_for_the_start() {
        let temp = Temp::new();
        let (names, copy) = (temp.names(), app_image(&temp, "OddSnap a.AppImage", "1.0.0"));
        let ours = entries(&copy, &names, &temp, System::Linux);
        ours.at_start(true, true).unwrap();
        let (config, data) = (temp.path("Roaming"), temp.path("Local"));
        let menu = data.join("applications/com.test.oddsnaprusttest.desktop");
        let startup = config.join("autostart/com.test.oddsnaprusttest.desktop");
        let icon = data.join("icons/hicolor/512x512/apps/com.test.oddsnaprusttest.png");
        for entry in [&menu, &startup] {
            let program = program_of_desktop(&fs::read_to_string(entry).unwrap()).unwrap();
            // The image, and not what is in it.
            assert_eq!(Path::new(&program), temp.path("OddSnap a.AppImage"));
        }
        assert!(fs::read(&icon).unwrap().starts_with(b"\x89PNG"));
        let kde = data.join("applications/com.test.oddsnaprusttest.pictures.desktop");
        fs::write(&kde, desktop(&names, &copy.root.join("OddSnapRustTest").to_string_lossy(), Entry::Menu)).unwrap();
        ours.set_shortcut(false).unwrap();
        assert!(!menu.exists() && !icon.exists() && startup.exists() && kde.exists());
        ours.remove_all().unwrap();
        assert!(!startup.exists() && !kde.exists());
        ours.remove_all().unwrap();
    }

    #[test]
    fn entries_of_another_copy_stay_while_it_is_there() {
        let temp = Temp::new();
        let names = temp.names();
        let (one, two) = (app_image(&temp, "one.AppImage", "1.0.0"), app_image(&temp, "two.AppImage", "1.0.0"));
        let (ours, theirs) = (entries(&one, &names, &temp, System::Linux), entries(&two, &names, &temp, System::Linux));
        theirs.at_start(true, true).unwrap();
        ours.at_start(false, false).unwrap();
        assert!(ours.menu().exists() && ours.startup().exists() && ours.icon().exists());
        // Turned on here, they start this one.
        ours.at_start(true, true).unwrap();
        theirs.at_start(false, false).unwrap();
        assert!(ours.menu().exists() && ours.startup().exists());
        fs::remove_file(&one.program).unwrap();
        theirs.at_start(false, false).unwrap();
        assert!(!ours.menu().exists() && !ours.startup().exists() && !ours.icon().exists());
    }

    #[test]
    fn a_mac_only_gets_an_agent() {
        let temp = Temp::new();
        let (names, copy) = (temp.names(), bundle(&temp, "OddSnapRustTest.app", "1.0.0"));
        let ours = entries(&copy, &names, &temp, System::Mac);
        assert!(ours.can_start_with_system() && !ours.can_have_shortcut());
        ours.at_start(true, true).unwrap();
        let agent = temp.path("LaunchAgents").join("com.test.oddsnaprusttest.plist");
        assert_eq!(program_of_agent(&fs::read_to_string(&agent).unwrap()).unwrap(), copy.program.to_string_lossy());
        assert!(!temp.path("Local").exists());
        ours.remove_all().unwrap();
        assert!(!agent.exists());
    }
}
