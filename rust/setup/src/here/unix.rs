use crate::names::Names;
use crate::place::{Copy, Known};
use crate::unix::places;
use std::io::{Error, ErrorKind, Result};
use std::path::PathBuf;

pub use crate::unix::entries::Entries;
pub use crate::unix::single::{pass_on, pipe_name, Listener, OnlyOne};

/// The copy that runs.
pub fn this_copy(_names: &Names) -> Result<Copy> {
    let image = std::env::var_os("APPIMAGE").filter(|path| !path.is_empty()).map(PathBuf::from);
    let updates = places::updates(crate::unix::System::HERE, &crate::unix::home());
    Ok(Copy::find(&std::env::current_exe()?, Known { image: image.as_deref(), updates: Some(&updates), ..Known::default() }))
}

/// Only Windows groups windows by a name that the program gives. The others know it by its entry or its bundle.
pub fn use_app_id(_copy: &Copy) {}

fn no_store() -> Error {
    Error::new(ErrorKind::Unsupported, "Only Windows has the Microsoft Store.")
}

/// Never asked for: no copy here is from the Store.
pub fn store_data() -> Result<PathBuf> {
    Err(no_store())
}

/// Only for the copy from the Microsoft Store, so here it is off and stays off.
pub struct StoreStart {
    pub task: String,
}

impl StoreStart {
    pub fn is_on(&self) -> Result<bool> {
        Ok(false)
    }

    pub fn set(&self, _on: bool) -> Result<bool> {
        Err(no_store())
    }

    pub fn was_it() -> bool {
        false
    }
}
