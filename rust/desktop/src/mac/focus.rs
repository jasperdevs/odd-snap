//! Gives the keyboard back. macOS leaves it with a program in the menu bar whose last window is gone, and then nobody gets
//! the keys.

use super::events::post;
use super::kit::app;
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWindow, NSWindowStyleMask, NSWorkspace};
use std::cell::Cell;

thread_local! {
    /// The program that had the keyboard before OddSnap.
    static BEFORE: Cell<Option<i32>> = const { Cell::new(None) };
}

fn in_front() -> Option<i32> {
    NSWorkspace::sharedWorkspace().frontmostApplication().map(|program| program.processIdentifier())
}

/// This program had the keyboard until now.
pub fn had_it(process: i32) {
    if process > 0 && process != std::process::id() as i32 {
        BEFORE.set(Some(process));
    }
}

/// Before OddSnap takes it: the numbers of its windows that are open then. None when it has the keyboard already.
pub fn takes() -> Option<Vec<isize>> {
    let app = app();
    if app.isActive() {
        return None;
    }
    if let Some(process) = in_front() {
        had_it(process);
    }
    Some(app.windows().iter().filter(|window| window.isVisible()).map(|window| window.windowNumber()).collect())
}

/// After a window is gone. Not when another one needs the keyboard now: one that is not in `known`, or without that, any with
/// a title. What goes on now can still open one, so this waits for the end of it.
pub fn give_back(known: Option<Vec<isize>>) {
    post(Box::new(move || {
        let Some(process) = BEFORE.get() else { return };
        let app = app();
        let needs_it = |window: &NSWindow| {
            let counts = match &known {
                Some(known) => !known.contains(&window.windowNumber()),
                None => window.styleMask().contains(NSWindowStyleMask::Titled),
            };
            counts && window.isVisible() && window.canBecomeKeyWindow()
        };
        // After a very short time OddSnap may only be about to get it.
        let has_it = app.isActive() || known.is_some() && in_front() == Some(process);
        if !has_it || app.modalWindow().is_some() || app.windows().iter().any(|window| needs_it(&window)) {
            return;
        }
        if let Some(program) = NSRunningApplication::runningApplicationWithProcessIdentifier(process) {
            program.activateWithOptions(NSApplicationActivationOptions(0));
        }
    }));
}
