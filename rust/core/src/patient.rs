//! Puts finished files in their place. On Windows virus scanners, backup programs and those that keep folders in the
//! cloud hold a new file for a moment, and nobody else can move it then.

use std::io::Result;
use std::path::Path;
use std::time::Duration;

/// Like `std::fs::rename`, but waits a moment while another program holds one of the two. Less than a second in all.
pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<()> {
    let (from, to) = (from.as_ref(), to.as_ref());
    for wait in [20, 50, 100, 200, 400] {
        match std::fs::rename(from, to) {
            Err(error) if is_held(&error) => std::thread::sleep(Duration::from_millis(wait)),
            done => return done,
        }
    }
    std::fs::rename(from, to)
}

/// Access denied, a sharing violation or a locked part. The first is also what a file says that is just being deleted.
fn is_held(error: &std::io::Error) -> bool {
    cfg!(windows) && matches!(error.raw_os_error(), Some(5 | 32 | 33))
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
        std::fs::remove_dir_all(folder).unwrap();
    }
}
