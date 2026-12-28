//! What Windows knows about the program: starting with it, the Start menu and the list of apps.

use super::registry::{self, Value};
use super::shortcut;
use crate::files::same;
use crate::names::{Folders, Names};
use crate::place::{Copy, Kind};
use std::path::{Path, PathBuf};
use windows::core::Result;

/// Never changes entries of another copy that still exists.
pub struct Entries<'a> {
    pub copy: &'a Copy,
    pub names: &'a Names,
    pub start_menu: PathBuf,
    /// The key with `Run` and `Uninstall`.
    pub registry: String,
}

pub const REGISTRY: &str = r"Software\Microsoft\Windows\CurrentVersion";

impl<'a> Entries<'a> {
    pub fn new(copy: &'a Copy, names: &'a Names, folders: &Folders) -> Self {
        let start_menu = folders.app_data.join(r"Microsoft\Windows\Start Menu\Programs");
        Self { copy, names, start_menu, registry: REGISTRY.to_owned() }
    }

    /// At every start, on another thread: shortcuts can take a quarter of a second. Corrects the paths, so entries
    /// that another copy wrote now start this one. The first error is given, but everything is tried.
    pub fn at_start(&self, starts_with_windows: bool, has_shortcut: bool) -> Result<()> {
        let list = self.update_list_of_apps();
        list.and(self.set_starts_with_windows(starts_with_windows)).and(self.set_shortcut(has_shortcut))
    }

    /// Not for the Store copy, which has `StoreStart`.
    pub fn set_starts_with_windows(&self, on: bool) -> Result<()> {
        if self.copy.leaves_windows_alone() {
            return Ok(());
        }
        let run = self.run();
        if on {
            let program = format!("\"{}\"", self.copy.program.display());
            registry::write(&run, &[(&self.names.title, Value::Text(&program))])
        } else if self.may_remove(registry::read(&run, &self.names.title).as_deref().map(Path::new)) {
            registry::delete_value(&run, &self.names.title)
        } else {
            Ok(())
        }
    }

    pub fn set_shortcut(&self, on: bool) -> Result<()> {
        if self.copy.leaves_windows_alone() {
            return Ok(());
        }
        let path = self.shortcut();
        if on {
            return shortcut::write(&path, &self.copy.program, &self.names.description);
        }
        if path.exists() && self.may_remove(shortcut::target(&path).ok().as_deref()) {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }

    /// The installer makes its own entry, with the name of the package. A second one would show the program twice.
    fn update_list_of_apps(&self) -> Result<()> {
        if self.copy.leaves_windows_alone() {
            return Ok(());
        }
        let folder = self.copy.program.parent().unwrap_or(Path::new(""));
        let entry = self.entry();
        match self.copy.kind {
            Kind::Installed => registry::delete_key(&entry),
            Kind::OldInstall => self.write_entry(&entry, folder),
            // They are not installed, so they are not in the list.
            _ if registry::read(&entry, "InstallLocation").is_some_and(|at| same(Path::new(&at), folder)) => registry::delete_key(&entry),
            _ => Ok(()),
        }
    }

    fn write_entry(&self, entry: &str, folder: &Path) -> Result<()> {
        let program = self.copy.program.display().to_string();
        let uninstall = format!("\"{program}\" --uninstall");
        let (issues, latest) = (format!("{}/issues", self.names.website), format!("{}/latest", self.names.releases()));
        let folder = folder.display().to_string();
        let texts = [
            ("DisplayName", &self.names.title),
            ("Publisher", &self.names.publisher),
            ("InstallLocation", &folder),
            ("DisplayIcon", &program),
            ("UninstallString", &uninstall),
            ("QuietUninstallString", &uninstall),
            ("URLInfoAbout", &self.names.website),
            ("URLUpdateInfo", &latest),
            ("HelpLink", &issues),
        ];
        let mut values: Vec<_> = texts.into_iter().map(|(name, text)| (name, Value::Text(text))).collect();
        values.extend([("NoModify", Value::Number(1)), ("NoRepair", Value::Number(1))]);
        registry::write(entry, &values)
    }

    /// For the hook before the installed copy is removed, and before `updates::remove`.
    pub fn remove_all(&self) -> Result<()> {
        let list = match self.copy.kind {
            Kind::OldInstall if !self.copy.leaves_windows_alone() => registry::delete_key(&self.entry()),
            _ => self.update_list_of_apps(),
        };
        list.and(self.set_starts_with_windows(false)).and(self.set_shortcut(false))
    }

    /// True when it starts this copy, or one that is gone.
    fn may_remove(&self, registered: Option<&Path>) -> bool {
        let Some(registered) = registered else { return true };
        let text = registered.to_string_lossy();
        let program = Path::new(text.trim().trim_matches('"'));
        program.as_os_str().is_empty() || !program.exists() || same(program, &self.copy.program)
    }

    fn run(&self) -> String {
        format!(r"{}\Run", self.registry)
    }

    fn entry(&self) -> String {
        format!(r"{}\Uninstall\{}", self.registry, self.names.title)
    }

    fn shortcut(&self) -> PathBuf {
        self.start_menu.join(format!("{}.lnk", self.names.title))
    }
}

/// Where a version before the installer put itself.
pub(super) fn old_install(names: &Names, registry: &str) -> Option<PathBuf> {
    let at = registry::read(&format!(r"{registry}\Uninstall\{}", names.title), "InstallLocation")?;
    (!at.trim().is_empty()).then(|| PathBuf::from(at))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{install, Temp};
    use std::fs;

    /// A key of its own for each test, that is gone after it.
    struct Key(String);

    impl Key {
        fn new(name: &str) -> Self {
            Self(format!(r"Software\OddSnapRustTest\{name}-{}", std::process::id()))
        }
    }

    impl Drop for Key {
        fn drop(&mut self) {
            let _ = registry::delete_key(&self.0);
            // The last test takes the key around it along: this only works when it is empty.
            // SAFETY: only takes a text.
            let _ = unsafe {
                windows::Win32::System::Registry::RegDeleteKeyW(
                    windows::Win32::System::Registry::HKEY_CURRENT_USER,
                    windows::core::w!(r"Software\OddSnapRustTest"),
                )
            };
        }
    }

    #[test]
    fn entries_are_corrected_and_only_the_own_ones_removed() {
        let (temp, key) = (Temp::new(), Key::new("own"));
        let names = temp.names();
        let entries = |copy| Entries { copy, names: &names, start_menu: temp.path("Start Menu"), registry: key.0.clone() };
        let installed = install(&temp.path("installed"), "1.0.0", false);
        let portable = install(&temp.path("portable"), "1.0.0", true);
        let (ours, theirs) = (entries(&installed), entries(&portable));
        let run = || registry::read(&ours.run(), "OddSnapRustTest");

        ours.at_start(true, true).unwrap();
        assert_eq!(run().unwrap(), format!("\"{}\"", installed.program.display()));
        assert!(same(&shortcut::target(&ours.shortcut()).unwrap(), &installed.program));

        // The installed one is still there, so these are not the portable one's to remove.
        theirs.at_start(false, false).unwrap();
        assert!(run().is_some() && ours.shortcut().exists());

        // Turned on there, they start that one.
        theirs.at_start(true, true).unwrap();
        assert_eq!(run().unwrap(), format!("\"{}\"", portable.program.display()));
        assert!(same(&shortcut::target(&ours.shortcut()).unwrap(), &portable.program));

        // One that is gone can go.
        fs::remove_dir_all(&portable.root).unwrap();
        ours.at_start(false, false).unwrap();
        assert!(run().is_none() && !ours.shortcut().exists());
        ours.remove_all().unwrap();
    }

    #[test]
    fn there_is_never_a_second_entry_in_the_list_of_apps() {
        let (temp, key) = (Temp::new(), Key::new("list"));
        let names = temp.names();
        let entries = |copy| Entries { copy, names: &names, start_menu: temp.path("Start Menu"), registry: key.0.clone() };
        let installed = install(&temp.path("installed"), "1.0.0", false);
        let old = Copy { kind: Kind::OldInstall, package: None, ..installed.clone() };
        let loose = Copy { kind: Kind::Loose, ..old.clone() };
        let elsewhere = Copy { program: temp.path("elsewhere").join("OddSnapRustTest.exe"), ..loose.clone() };
        let is_listed = || old_install(&names, &key.0).is_some();

        entries(&old).at_start(false, false).unwrap();
        assert!(same(&old_install(&names, &key.0).unwrap(), old.program.parent().unwrap()));
        let uninstall = registry::read(&entries(&old).entry(), "UninstallString").unwrap();
        assert_eq!(uninstall, format!("\"{}\" --uninstall", old.program.display()));
        entries(&elsewhere).at_start(false, false).unwrap();
        assert!(is_listed());
        entries(&loose).at_start(false, false).unwrap();
        assert!(!is_listed());

        entries(&old).at_start(false, false).unwrap();
        entries(&installed).at_start(false, false).unwrap();
        assert!(!is_listed());
        entries(&old).at_start(false, false).unwrap();
        entries(&old).remove_all().unwrap();
        assert!(!is_listed());
    }

    #[test]
    fn copies_of_the_store_and_from_a_build_folder_write_nothing() {
        let (temp, key) = (Temp::new(), Key::new("none"));
        let names = temp.names();
        let installed = install(&temp.path("installed"), "1.0.0", false);
        let store = Copy { kind: Kind::Store, ..installed.clone() };
        let built = Copy { program: r"C:\code\target\release\OddSnapRustTest.exe".into(), ..installed };
        for copy in [&store, &built] {
            let entries = Entries { copy, names: &names, start_menu: temp.path("Start Menu"), registry: key.0.clone() };
            entries.at_start(true, true).unwrap();
            assert!(registry::read(&entries.run(), "OddSnapRustTest").is_none() && !entries.shortcut().exists());
        }
    }
}
