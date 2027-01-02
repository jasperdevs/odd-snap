//! Files for captures that are not saved, for other programs.

use oddsnap_core::file_name;
use oddsnap_core::image::Image;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::Duration;

/// Up to this many pixels the file is there before anyone notices the wait.
const MOST_TO_WAIT_FOR: usize = 4_000_000;

enum State {
    Writing { task: JoinHandle<std::result::Result<PathBuf, String>>, is_small: bool },
    There(PathBuf),
    Failed(String),
}

/// A file for a picture that was not saved, so it can be dragged. Written as soon as the preview is there, and deleted
/// when this is dropped.
pub struct TemporaryFile {
    state: RefCell<Option<State>>,
    was_dropped: std::cell::Cell<bool>,
}

impl TemporaryFile {
    pub fn prepare(picture: &Image) -> Self {
        let picture = picture.clone();
        let is_small = picture.pixels.len() <= MOST_TO_WAIT_FOR;
        let random: String = (0..4).map(|_| file_name::random()).collect();
        let path = std::env::temp_dir().join(format!("oddsnap_toast_drag_{random}.png"));
        let task = std::thread::spawn(move || {
            let bytes = picture.png().ok_or("this picture cannot be saved in that format")?;
            std::fs::write(&path, bytes).map_err(|error| {
                let _ = std::fs::remove_file(&path);
                error.to_string()
            })?;
            Ok(path)
        });
        Self { state: RefCell::new(Some(State::Writing { task, is_small })), was_dropped: Default::default() }
    }

    /// An error when a large one is not ready yet. The user can try again a moment later.
    pub fn path(&self) -> std::result::Result<PathBuf, String> {
        let mut state = self.state.borrow_mut();
        if matches!(&*state, Some(State::Writing { task, is_small: false }) if !task.is_finished()) {
            return Err("Preparing the preview file. Try dragging again in a moment.".into());
        }
        let now = match state.take() {
            Some(State::Writing { task, .. }) => match task.join() {
                Ok(Ok(path)) => State::There(path),
                Ok(Err(why)) => State::Failed(why),
                Err(_) => State::Failed("No preview file is available to drag.".into()),
            },
            Some(other) => other,
            None => State::Failed("No preview file is available to drag.".into()),
        };
        let path = match &now {
            State::There(path) => Ok(path.clone()),
            State::Failed(why) => Err(why.clone()),
            State::Writing { .. } => unreachable!("it was waited for"),
        };
        *state = Some(now);
        path
    }

    /// The app that got it may read it later, so it stays for a while after the preview is gone.
    pub fn was_dropped(&self) {
        self.was_dropped.set(true);
    }
}

impl TemporaryFile {
    /// When OddSnap ends: no other thread could still delete it after that.
    pub fn end(&self) {
        let _ = self.path_when_done();
    }

    fn path_when_done(&self) -> Option<PathBuf> {
        if let Some(State::Writing { is_small, .. }) = &mut *self.state.borrow_mut() {
            *is_small = true;
        }
        self.path().ok()
    }
}

impl Drop for TemporaryFile {
    fn drop(&mut self) {
        match self.state.take() {
            Some(State::There(path)) if self.was_dropped.get() => delete_later(path),
            Some(State::There(path)) => {
                let _ = std::fs::remove_file(path);
            }
            Some(State::Writing { task, .. }) => {
                // Closing a preview does not wait for its file.
                std::thread::spawn(move || {
                    if let Ok(Ok(path)) = task.join() {
                        let _ = std::fs::remove_file(path);
                    }
                });
            }
            _ => {}
        }
    }
}

/// For a file that another program may still open. It stays when OddSnap ends before that.
pub fn delete_later(path: PathBuf) {
    std::thread::spawn(move || delete_after(&path, Duration::from_secs(10 * 60), Duration::from_secs(60)));
}

/// Tries three times, because the other program can have it open. True when it is gone.
fn delete_after(path: &Path, wait: Duration, again: Duration) -> bool {
    std::thread::sleep(wait);
    (0..3).any(|attempt| {
        if attempt > 0 {
            std::thread::sleep(again);
        }
        !path.exists() || std::fs::remove_file(path).is_ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn picture(width: i32, height: i32) -> Image {
        Image { pixels: (0..width * height).map(|i| 0xFF00_0000 | ((i as u32).wrapping_mul(7919) & 0xFF_FFFF)).collect(), width, height }
    }

    #[test]
    fn the_file_goes_with_the_preview() {
        let file = TemporaryFile::prepare(&picture(50, 40));
        let path = file.path().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), picture(50, 40).png().unwrap());
        assert_eq!(file.path().unwrap(), path);
        drop(file);
        assert!(!path.exists());

        // It is not even written yet when everything ends.
        let file = TemporaryFile::prepare(&picture(3000, 2500));
        file.end();
        let path = file.path().unwrap();
        assert!(path.exists());
        drop(file);
        assert!(!path.exists());

        // An app that got it still has time to read it.
        let file = TemporaryFile::prepare(&picture(5, 4));
        let path = file.path().unwrap();
        file.was_dropped();
        drop(file);
        assert!(path.exists());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_large_picture_does_not_hold_up_the_window() {
        let file = TemporaryFile::prepare(&picture(4000, 2500));
        let until = Instant::now() + Duration::from_secs(60);
        let path = loop {
            match file.path() {
                Ok(path) => break path,
                Err(why) => assert_eq!(why, "Preparing the preview file. Try dragging again in a moment."),
            }
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(5));
        };
        drop(file);
        assert!(!path.exists());
    }
}
