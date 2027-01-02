//! Linux and macOS. What only thinks, and what only works with files, is also there for tests on Windows.

pub mod entries;
mod entry_texts;
pub mod places;
mod processes;
#[cfg(unix)]
pub mod single;
mod socket;

#[cfg(unix)]
pub use processes::stop_programs_in;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Linux,
    Mac,
}

impl System {
    #[cfg(unix)]
    pub const HERE: Self = if cfg!(target_os = "macos") { Self::Mac } else { Self::Linux };
}

#[cfg(unix)]
mod user {
    use crate::names::Folders;
    use std::ffi::{CStr, OsStr, OsString};
    use std::io::Result;
    use std::os::unix::ffi::OsStrExt;
    use std::path::PathBuf;

    /// The name and the home folder of the user, as the system has them.
    fn entry() -> Option<(OsString, PathBuf)> {
        let mut buffer = vec![0; 16 * 1024];
        let mut found = std::ptr::null_mut();
        // SAFETY: the system fills in the struct, with texts that are in the buffer. Its length comes with it, and both
        // are there until the texts were copied. `found` stays null when there is no such user.
        unsafe {
            let mut user = std::mem::zeroed::<libc::passwd>();
            libc::getpwuid_r(libc::geteuid(), &mut user, buffer.as_mut_ptr(), buffer.len(), &mut found);
            if found.is_null() {
                return None;
            }
            let text = |text: *const libc::c_char| OsStr::from_bytes(CStr::from_ptr(text).to_bytes()).to_owned();
            Some((text(user.pw_name), text(user.pw_dir).into()))
        }
    }

    pub fn home() -> PathBuf {
        let set = std::env::var_os("HOME").filter(|home| !home.is_empty()).map(PathBuf::from);
        set.or_else(|| entry().map(|(_, home)| home)).unwrap_or_else(|| "/".into())
    }

    pub fn name() -> String {
        let name = entry().map(|(name, _)| name).or_else(|| std::env::var_os("USER"));
        name.unwrap_or_default().to_string_lossy().into_owned()
    }

    impl Folders {
        pub fn of_this_user() -> Result<Self> {
            let read = |path: &std::path::Path| std::fs::read(path).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
            Ok(super::places::folders(super::System::HERE, &home(), &|name| std::env::var_os(name), &read))
        }
    }
}
#[cfg(unix)]
pub use user::{home, name as user_name};
