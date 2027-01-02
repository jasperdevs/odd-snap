use crate::names::{Folders, Names};
use crate::place::Copy;
use crate::windows;
use std::io::Result;
use std::path::PathBuf;

pub use crate::windows::{pass_on, pipe_name, use_app_id, Listener};

/// The copy that runs.
pub fn this_copy(names: &Names) -> Result<Copy> {
    windows::this_copy(names, windows::REGISTRY)
}

/// The folder that Windows gives the Store copy for its data.
pub fn store_data() -> Result<PathBuf> {
    Ok(windows::store_data()?)
}

/// The lock. Keep it until the program ends, on the thread that took it.
pub struct OnlyOne {
    _lock: windows::OnlyOne,
}

impl OnlyOne {
    /// `None` when another copy has it. Waits a moment, for one that is just ending.
    pub fn take(names: &Names) -> Result<Option<Self>> {
        Ok(windows::OnlyOne::take(names)?.map(|lock| Self { _lock: lock }))
    }
}

/// What the system knows about the program. Never changes entries of another copy that still exists.
pub struct Entries<'a>(windows::Entries<'a>);

impl<'a> Entries<'a> {
    pub fn new(copy: &'a Copy, names: &'a Names, folders: &Folders) -> Self {
        Self(windows::Entries::new(copy, names, folders))
    }

    /// Not for the Store copy, which has [`StoreStart`], and not from a build folder.
    pub fn can_start_with_system(&self) -> bool {
        !self.0.copy.leaves_windows_alone()
    }

    pub fn can_have_shortcut(&self) -> bool {
        !self.0.copy.leaves_windows_alone()
    }

    /// At every start, on another thread. Everything is tried, and the first error is given.
    pub fn at_start(&self, starts_with_system: bool, has_shortcut: bool) -> Result<()> {
        Ok(self.0.at_start(starts_with_system, has_shortcut)?)
    }

    pub fn set_starts_with_system(&self, on: bool) -> Result<()> {
        Ok(self.0.set_starts_with_windows(on)?)
    }

    pub fn set_shortcut(&self, on: bool) -> Result<()> {
        Ok(self.0.set_shortcut(on)?)
    }

    pub fn remove_all(&self) -> Result<()> {
        Ok(self.0.remove_all()?)
    }
}

/// Starting with Windows, for the Store copy. See [`windows::StoreStart`].
pub struct StoreStart {
    /// As in the manifest.
    pub task: String,
}

impl StoreStart {
    pub fn is_on(&self) -> Result<bool> {
        Ok(self.task().is_on()?)
    }

    /// Gives what it is after that. Not on the thread of the windows.
    pub fn set(&self, on: bool) -> Result<bool> {
        Ok(self.task().set(on)?)
    }

    pub fn was_it() -> bool {
        windows::StoreStart::was_it()
    }

    fn task(&self) -> windows::StoreStart {
        windows::StoreStart { task: self.task.clone() }
    }
}
