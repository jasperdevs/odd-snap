//! Questions, and the dialog of the Mac for a folder.

use crate::later::{guarded, later};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::{ns_string, NSString, NSURL};
use std::cell::RefCell;

type Then = Box<dyn FnOnce()>;

/// Asks one after another and then runs `then`, unless one gets a no. Each is a title, a text, yes and no.
pub fn ask(window: &Retained<NSWindow>, questions: Vec<[String; 4]>, danger: bool, then: impl FnOnce() + 'static) {
    ask_next(window.clone(), questions, danger, Box::new(then));
}

fn ask_next(window: Retained<NSWindow>, mut questions: Vec<[String; 4]>, danger: bool, then: Then) {
    if questions.is_empty() {
        return then();
    }
    let [title, text, yes, no] = questions.remove(0).map(|text| NSString::from_str(&text));
    let alert = NSAlert::new(window.mtm());
    alert.setMessageText(&title);
    alert.setInformativeText(&text);
    let yes = alert.addButtonWithTitle(&yes);
    let no = alert.addButtonWithTitle(&no);
    if danger {
        alert.setAlertStyle(NSAlertStyle::Warning);
        yes.setHasDestructiveAction(true);
        // Enter does not remove anything by accident.
        yes.setKeyEquivalent(ns_string!(""));
    }
    no.setKeyEquivalent(ns_string!("\u{1b}"));
    let rest = RefCell::new(Some((window.clone(), questions, then)));
    let block = RcBlock::new(move |answer: NSModalResponse| {
        guarded(|| {
            // The next one comes when this one is off the window.
            if let (true, Some((window, questions, then))) = (answer == NSAlertFirstButtonReturn, rest.take()) {
                later(move || ask_next(window, questions, danger, then));
            }
        });
    });
    alert.beginSheetModalForWindow_completionHandler(&window, Some(&block));
}

/// `None` when the user changed their mind.
pub fn choose_folder(owner: u64, old: &str) -> Result<Option<String>, String> {
    let here = MainThreadMarker::new().ok_or("Only the main thread can ask for a folder.")?;
    if let Some(window) = NSApplication::sharedApplication(here).windowWithWindowNumber(owner as isize) {
        window.makeKeyAndOrderFront(None);
    }
    let panel = NSOpenPanel::openPanel(here);
    panel.setCanChooseFiles(false);
    panel.setCanChooseDirectories(true);
    panel.setCanCreateDirectories(true);
    if !old.is_empty() {
        panel.setDirectoryURL(Some(&NSURL::fileURLWithPath_isDirectory(&NSString::from_str(old), true)));
    }
    if panel.runModal() != NSModalResponseOK {
        return Ok(None);
    }
    Ok(panel.URL().and_then(|url| url.path()).map(|path| path.to_string()))
}
