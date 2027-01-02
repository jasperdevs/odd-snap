//! What happens before the app: which copy this is, what it was started for, and that only one runs.

use crate::windows_app;
use oddsnap_history as history;
use oddsnap_setup::here::{pass_on, pipe_name, store_data, this_copy, use_app_id, Entries, Listener, OnlyOne, StoreStart};
use oddsnap_setup::{remove_data, remove_program, start, updates, Asked, Copy, Folders, Hook, Kind, Names, Places, Start};
use std::path::PathBuf;
use std::process::ExitCode;

/// Builds with `ODDSNAP_RELEASED` are the real OddSnap, for releases and for GitHub's machines. Until the switch any
/// other build has other names and a folder of its own, so it touches nothing of the OddSnap that is installed.
pub const IS_RELEASED: bool = option_env!("ODDSNAP_RELEASED").is_some();

/// Releases say which one they are.
pub const VERSION: &str = match option_env!("ODDSNAP_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

#[derive(Clone)]
pub struct Program {
    pub names: Names,
    pub copy: Copy,
    pub folders: Folders,
    pub places: Places,
}

fn names() -> Names {
    let real = Names::oddsnap();
    if IS_RELEASED {
        return real;
    }
    Names {
        title: "OddSnap Rust test".into(),
        package: "JasperDevs.OddSnapRustTest".into(),
        older: Vec::new(),
        lock: "OddSnapRustTest_SingleInstance".into(),
        pipe: "OddSnapRustTest_Activation_".into(),
        ..real
    }
}

impl Program {
    fn find(settings: Option<PathBuf>) -> std::io::Result<Self> {
        let names = names();
        let copy = this_copy(&names)?;
        let folders = Folders::of_this_user()?;
        let store = (copy.kind == Kind::Store).then(store_data).and_then(Result::ok);
        let places = match settings.or_else(|| (!IS_RELEASED).then(|| folders.app_data.join("OddSnap Rust test").join("settings.json"))) {
            Some(settings) => Places {
                is_portable: true,
                data: settings.with_file_name(""),
                history: settings.with_file_name("History"),
                captures: settings.with_file_name("Screenshots"),
            },
            None => Places::of(&copy, &names, &folders, store),
        };
        Ok(Self { names, copy, folders, places })
    }

    pub fn entries(&self) -> Entries<'_> {
        Entries::new(&self.copy, &self.names, &self.folders)
    }

    /// Where settings of older versions can be, the newest first. A portable copy only knows its own folder.
    pub fn older_settings(&self) -> Vec<PathBuf> {
        if self.places.is_portable {
            return Vec::new();
        }
        let names = std::iter::once(&self.names.title).chain(&self.names.older);
        names.map(|name| self.folders.app_data.join(name).join("settings.json")).collect()
    }

    pub fn history(&self) -> history::Places {
        // A portable copy only knows its own folder.
        let earlier = match self.places.is_portable {
            true => Vec::new(),
            false => vec![
                self.folders.app_data.join("OddSnap").join("history"),
                self.folders.app_data.join("Yoink").join("history"),
                self.folders.pictures.join("Yoink History"),
            ],
        };
        history::Places { folder: self.places.history.clone(), drawings: self.places.data.join("drawings"), earlier }
    }

    /// Everything but captures and history. All that can go goes, and the first problem is given.
    pub fn uninstall(&self) -> Result<(), String> {
        if !IS_RELEASED {
            return Err("This is a test version.".into());
        }
        oddsnap_desktop::shortcuts::forget();
        let entries = self.entries().remove_all().map_err(|why| why.to_string());
        let data = remove_data(&self.copy, &self.places).map_err(|why| why.to_string());
        let program = remove_program(&self.copy, &self.names, oddsnap_desktop::files::recycle).map_err(|why| why.to_string());
        entries.and(data).and(program)
    }
}

/// `settings` is only for tests, which run beside everything else.
const LONGEST_START: std::time::Duration = std::time::Duration::from_secs(30);

pub fn run(arguments: &[String], settings: Option<PathBuf>, made_up: bool) -> ExitCode {
    let is_apart = settings.is_some() || made_up;
    let Ok(program) = Program::find(settings) else { return ExitCode::FAILURE };
    if is_apart {
        let result = windows_app::run(program, Asked::from_arguments(arguments), false, made_up, |_| {});
        return finish(result);
    }
    let normal = match start(&program.copy, arguments) {
        Start::Hook(hook) => {
            if hook == Hook::Uninstall {
                // It has to end with 0 whatever happened, or the updater stops.
                let _ = program.entries().remove_all();
            }
            return ExitCode::SUCCESS;
        }
        Start::Uninstall => return if program.uninstall().is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE },
        Start::Update(package) => {
            // The updater ends every copy, and what is not saved there would be lost. Then the next start does it.
            let runs = matches!(OnlyOne::take(&program.names), Ok(None));
            if !runs && updates::apply(&program.copy, &package, Some(arguments)).is_ok() {
                return ExitCode::SUCCESS;
            }
            // This version still works, and what was asked for is passed on below.
            oddsnap_setup::Normal { asked: Asked::from_arguments(arguments), ..Default::default() }
        }
        Start::Normal(normal) => normal,
    };
    let pipe = pipe_name(&program.names);
    let began = std::time::Instant::now();
    let lock = loop {
        let lock = OnlyOne::take(&program.names);
        if !matches!(lock, Ok(None)) {
            break lock;
        }
        // Started by Windows at sign-in, when another copy was there first. Nobody asked for the settings then.
        if program.copy.kind == Kind::Store && StoreStart::was_it() {
            return ExitCode::SUCCESS;
        }
        let settings = || Asked { command: oddsnap_setup::Command::OpenSettings, picture: None };
        // Nobody hears it while the other copy is still starting, which takes long on a busy computer, or is just ending.
        // In the end one of them does it.
        if pass_on(&pipe, &normal.asked.clone().unwrap_or_else(settings).message()).is_ok() || began.elapsed() > LONGEST_START {
            return ExitCode::SUCCESS;
        }
    };
    use_app_id(&program.copy);
    program.places.rescue_old_data(&program.copy, &program.names);
    let mut listener = None;
    let result = windows_app::run(program, normal.asked, normal.show_setup, false, |hear| listener = Listener::start(pipe, hear).ok());
    // Nobody passes anything on any more, and only then another copy may start.
    drop(listener);
    drop(lock);
    if let Some(command) = windows_app::begins_again() {
        let started = std::env::current_exe().and_then(|own| std::process::Command::new(own).arg(command).env_remove("ODDSNAP_NO_SETTINGS").spawn());
        if let Err(why) = started {
            eprintln!("{why}");
        }
    }
    finish(result)
}

/// After the app has saved its data, isolated copies need the same Windows shutdown as the installed one.
fn finish(result: ExitCode) -> ExitCode {
    #[cfg(windows)]
    if result == ExitCode::SUCCESS && !cfg!(test) {
        oddsnap_desktop::this_pc::end_now();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_version_stays_away_from_the_real_one() {
        let (test, real) = (names(), Names::oddsnap());
        // Look at this again at the switch.
        const { assert!(!IS_RELEASED) };
        assert!(test.title != real.title && test.lock != real.lock && test.pipe != real.pipe && test.package != real.package);
        let program = Program::find(None).unwrap();
        assert!(program.places.data.ends_with("OddSnap Rust test") && program.places.history.starts_with(&program.places.data));
        assert!(program.uninstall().is_err() && program.history().earlier.is_empty());
        assert!(program.older_settings().iter().all(|file| file.parent().unwrap().ends_with("OddSnap Rust test")));
        // It never starts with Windows either.
        assert!(program.copy.leaves_windows_alone());
    }
}
