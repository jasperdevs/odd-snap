//! The same list of functions on every system. What goes wrong is always a [`std::io::Error`].
//!
//! - [`this_copy`], [`use_app_id`], [`store_data`], and [`crate::Folders::of_this_user`]
//! - [`OnlyOne`], [`pipe_name`], [`pass_on`], [`Listener`]
//! - [`Entries`], and [`StoreStart`] for the copy from the Microsoft Store
//! - [`crate::remove_data`] and [`crate::remove_program`]

#[cfg(windows)]
#[path = "windows.rs"]
mod system;
#[cfg(unix)]
#[path = "unix.rs"]
mod system;

pub use system::{pass_on, pipe_name, store_data, this_copy, use_app_id, Entries, Listener, OnlyOne, StoreStart};

/// Fails to compile when a system has another list.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{install, Temp};
    use crate::{Copy, Folders, Names};
    use std::io::Result;
    use std::path::PathBuf;

    #[test]
    fn every_system_has_the_same_functions() {
        let _: fn(&Names) -> Result<Copy> = this_copy;
        let _: fn(&Copy) = use_app_id;
        let _: fn() -> Result<PathBuf> = store_data;
        let _: fn(&Names) -> Result<Option<OnlyOne>> = OnlyOne::take;
        let _: fn(&Names) -> String = pipe_name;
        let _: fn(&str, &str) -> Result<()> = pass_on;
        let _ = |pipe: String, heard: fn(&str)| -> Result<Listener> { Listener::start(pipe, heard) };
        let _: fn() -> Result<Folders> = Folders::of_this_user;
        let _: fn(&StoreStart) -> Result<bool> = StoreStart::is_on;
        let _: fn(&StoreStart, bool) -> Result<bool> = StoreStart::set;
        let _: fn() -> bool = StoreStart::was_it;
    }

    #[test]
    fn a_copy_from_a_build_folder_changes_nothing() {
        let temp = Temp::new();
        let (names, folders) = (temp.names(), temp.folders());
        let copy = Copy { program: temp.path("target").join("release").join("OddSnapRustTest"), ..install(&temp.path("app"), "1.0.0", false) };
        let entries = Entries::new(&copy, &names, &folders);
        assert!(!entries.can_start_with_system() && !entries.can_have_shortcut());
        entries.at_start(true, true).unwrap();
        entries.set_starts_with_system(true).unwrap();
        entries.set_shortcut(true).unwrap();
        entries.remove_all().unwrap();
        assert!(!folders.app_data.exists() && !folders.local_app_data.exists());
    }

    #[test]
    fn the_copy_that_runs_is_this_test() {
        let copy = this_copy(&Temp::new().names()).unwrap();
        assert!(copy.leaves_windows_alone() && !copy.can_update_itself());
        assert_eq!(copy.program, std::env::current_exe().unwrap());
    }
}
