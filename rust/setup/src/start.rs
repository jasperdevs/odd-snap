//! What the program was started for. This is asked first of all, before settings, windows or the lock.

use crate::commands::Asked;
use crate::place::{Copy, Kind};
use crate::updates;
use std::path::PathBuf;

/// The updater starts the program for a moment, to let it do something, and waits until it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hook {
    /// Right after it was installed.
    Installed,
    /// The new version, right after an update.
    Updated,
    /// The old version, right before an update.
    Obsolete,
    /// Before it is removed.
    Uninstall,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Start {
    /// Do what there is to do and end with 0, within 15 seconds, without a window or a sound. Only `Uninstall` has
    /// something to do.
    Hook(Hook),
    /// Remove the program and its data, without a question.
    Uninstall,
    /// An update that was downloaded is waiting. Give it to `updates::apply` with the arguments, and end.
    Update(PathBuf),
    Normal(Normal),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Normal {
    pub asked: Option<Asked>,
    /// Show setup again.
    pub show_setup: bool,
    /// The updater started it, after an update.
    pub is_updated: bool,
}

/// The updater sets these for the program that it starts.
const RESTARTED: &str = "VELOPACK_RESTART";
const FIRST_RUN: &str = "VELOPACK_FIRSTRUN";

/// Call it once, first of all, with the arguments after the program.
pub fn start(copy: &Copy, arguments: &[String]) -> Start {
    let is_updated = std::env::var_os(RESTARTED).is_some();
    // Programs that this one starts must not get them.
    std::env::remove_var(RESTARTED);
    std::env::remove_var(FIRST_RUN);
    read(copy, arguments, is_updated)
}

fn read(copy: &Copy, arguments: &[String], is_updated: bool) -> Start {
    let has = |word: &str| arguments.iter().any(|argument| argument.eq_ignore_ascii_case(word));
    if copy.kind != Kind::Store {
        if let Some(hook) = arguments.first().and_then(|argument| hook(argument)) {
            return Start::Hook(hook);
        }
        if has("--uninstall") || has("/uninstall") {
            return Start::Uninstall;
        }
        // An update that can't be put in place would otherwise be tried again and again.
        if let Some(package) = updates::waiting(copy).filter(|_| !is_updated) {
            return Start::Update(package);
        }
    }
    Start::Normal(Normal { asked: Asked::from_arguments(arguments), show_setup: has("--post-install"), is_updated })
}

fn hook(argument: &str) -> Option<Hook> {
    match argument.to_ascii_lowercase().as_str() {
        "--veloapp-install" => Some(Hook::Installed),
        "--veloapp-updated" => Some(Hook::Updated),
        "--veloapp-obsolete" => Some(Hook::Obsolete),
        "--veloapp-uninstall" => Some(Hook::Uninstall),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::Command;
    use crate::testing::{install, package, Temp};

    fn started(copy: &Copy, arguments: &[&str], is_updated: bool) -> Start {
        read(copy, &arguments.iter().map(|&a| a.to_owned()).collect::<Vec<_>>(), is_updated)
    }

    #[test]
    fn the_updater_gets_what_it_waits_for() {
        let temp = Temp::new();
        let copy = install(&temp.path("app"), "1.0.0", false);
        for (argument, hook) in [
            ("--veloapp-install", Hook::Installed),
            ("--veloapp-updated", Hook::Updated),
            ("--veloapp-obsolete", Hook::Obsolete),
            ("--veloapp-uninstall", Hook::Uninstall),
        ] {
            assert_eq!(started(&copy, &[argument, "1.0.0"], false), Start::Hook(hook));
        }
        assert_eq!(started(&copy, &["/UNINSTALL"], false), Start::Uninstall);
        // The Store does all of that itself.
        let store = Copy { kind: Kind::Store, ..copy };
        assert_eq!(started(&store, &["--uninstall"], false), Start::Normal(Normal::default()));
    }

    #[test]
    fn a_normal_start_knows_what_was_asked() {
        let temp = Temp::new();
        let copy = install(&temp.path("app"), "1.0.0", false);
        assert_eq!(started(&copy, &[], true), Start::Normal(Normal { is_updated: true, ..Normal::default() }));
        let asked = Some(Asked { command: Command::Fullscreen, picture: None });
        assert_eq!(started(&copy, &["--Post-Install", "fullscreen"], false), Start::Normal(Normal { asked, show_setup: true, is_updated: false }));
    }

    #[test]
    fn a_waiting_update_comes_first_but_only_once() {
        let temp = Temp::new();
        let copy = install(&temp.path("app"), "1.0.0", false);
        std::fs::create_dir_all(copy.packages()).unwrap();
        let kept = copy.packages().join("a-1.0.0-full.nupkg");
        std::fs::write(kept, package("1.0.0")).unwrap();
        assert_eq!(started(&copy, &[], false), Start::Normal(Normal::default()));
        let waiting = copy.packages().join("a-1.0.1-full.nupkg");
        std::fs::write(&waiting, package("1.0.1")).unwrap();
        assert_eq!(started(&copy, &["fullscreen"], false), Start::Update(waiting));
        assert_eq!(started(&copy, &["--veloapp-obsolete", "1.0.0"], false), Start::Hook(Hook::Obsolete));
        assert!(matches!(started(&copy, &[], true), Start::Normal(_)));
    }
}
