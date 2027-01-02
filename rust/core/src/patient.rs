//! Opens files and puts finished ones in their place. On Windows virus scanners, backup programs and those that keep
//! folders in the cloud hold a new file for a moment, and nobody else can move it then, and sometimes not read it.

use std::fs::File;
use std::io::{Read, Result};
use std::path::Path;
use std::time::Duration;

/// Like `std::fs::rename`, but waits a moment while another program holds one of the two. Less than a second in all.
pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<()> {
    let (from, to) = (from.as_ref(), to.as_ref());
    // Access denied is also what a file says that is just being deleted.
    patiently(&[5, SHARING, LOCKED], || std::fs::rename(from, to))
}

/// Like `File::open`, but waits as long.
pub fn open(path: impl AsRef<Path>) -> Result<File> {
    patiently(&[SHARING, LOCKED], || File::open(path.as_ref()))
}

/// Like `std::fs::read`, but waits as long.
pub fn read(path: impl AsRef<Path>) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    open(path)?.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// What Windows says while another program has the file, or a part of it, for itself.
const SHARING: i32 = 32;
const LOCKED: i32 = 33;

fn patiently<T>(held: &[i32], act: impl Fn() -> Result<T>) -> Result<T> {
    for wait in [20, 50, 100, 200, 400] {
        match act() {
            Err(error) if cfg!(windows) && error.raw_os_error().is_some_and(|code| held.contains(&code)) => std::thread::sleep(Duration::from_millis(wait)),
            done => return done,
        }
    }
    act()
}

#[cfg(all(test, windows))]
mod tests {
    use std::os::windows::fs::OpenOptionsExt;

    #[test]
    fn it_waits_for_a_program_that_holds_the_file_for_a_moment() {
        let folder = std::env::temp_dir().join(format!("oddsnap_patient_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (new, place) = (folder.join("new"), folder.join("place"));
        for held in [&new, &place] {
            std::fs::write(&new, "new").unwrap();
            std::fs::write(&place, "old").unwrap();
            let file = std::fs::File::options().read(true).share_mode(1).open(held).unwrap();
            assert!(std::fs::rename(&new, &place).is_err());
            let other = std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(150));
                drop(file);
            });
            super::rename(&new, &place).unwrap();
            other.join().unwrap();
            assert_eq!(std::fs::read_to_string(&place).unwrap(), "new");
        }
        let file = std::fs::File::options().read(true).share_mode(0).open(&place).unwrap();
        assert!(std::fs::read(&place).is_err());
        let other = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            drop(file);
        });
        assert_eq!(super::read(&place).unwrap(), b"new");
        other.join().unwrap();
        // One that is not there is no reason to wait.
        let began = std::time::Instant::now();
        assert!(super::read(folder.join("none")).is_err() && began.elapsed().as_millis() < 20);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
