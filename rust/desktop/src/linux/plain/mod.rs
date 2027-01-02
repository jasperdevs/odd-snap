//! The parts of Linux that only think and need nothing of Linux, so their tests run on every system.

pub mod custom_shortcuts;
pub mod entries;
pub mod gstreamer;
pub mod kde_picture;
pub mod keys;
pub mod places;
pub mod pulse_devices;
pub mod read_files;
pub mod sound_thread;
pub mod tesseract;
pub mod trash;
pub mod tray_menu;
pub mod tray_picture;
pub mod uris;

/// Keeps the answer of another thread. This is asked again after it was there, when nothing more can come, and that must
/// not count as a no.
pub fn is_answered<T>(answer: &std::sync::mpsc::Receiver<Option<T>>, found: &mut Option<Option<T>>) -> bool {
    use std::sync::mpsc::TryRecvError;
    if found.is_none() {
        *found = match answer.try_recv() {
            Ok(done) => Some(done),
            Err(TryRecvError::Disconnected) => Some(None),
            Err(TryRecvError::Empty) => None,
        };
    }
    found.is_some()
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_answer_stays_when_it_is_asked_for_again() {
        let (tell, answer) = std::sync::mpsc::channel();
        let mut found = None;
        assert!(!super::is_answered(&answer, &mut found));
        tell.send(Some(5)).unwrap();
        drop(tell);
        assert!(super::is_answered(&answer, &mut found) && super::is_answered(&answer, &mut found));
        assert_eq!(found, Some(Some(5)));
        let mut nothing = None;
        assert!(super::is_answered(&answer, &mut nothing) && nothing == Some(None));
    }
}
