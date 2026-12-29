//! Gives memory back once nothing happens, because OddSnap runs all day.

use super::{events, is_idle, record, this_pc, App};
use std::cell::Cell;
use std::time::{Duration, Instant};

pub(super) const REST: usize = 6;
const AFTER: u32 = 10_000;
const AT_MOST_EVERY: Duration = Duration::from_secs(20);
/// With "Fast capture" it is only given back above this.
const MUCH: u64 = 384 * 1024 * 1024;

thread_local! {
    static LAST: Cell<Option<Instant>> = const { Cell::new(None) };
    /// It was given back while the settings were open, which use much themselves.
    static WITH_SETTINGS: Cell<bool> = const { Cell::new(false) };
}

/// After everything that uses memory. Doing more puts it off.
pub(super) fn wait() {
    events::timer(REST, AFTER);
}

/// False when it has to be tried again later.
pub(super) fn rest(app: &App) -> bool {
    let is_used = app.overlay.is_open() || !is_idle(app) || record::is_writing(app) || app.uploads.are_running();
    if is_used || this_pc::is_in_front() {
        return false;
    }
    // It is done once behind another window, and again when they are closed.
    let settings_are_open = !super::settings::owner().is_null();
    if WITH_SETTINGS.replace(settings_are_open && WITH_SETTINGS.get()) && settings_are_open {
        return false;
    }
    if LAST.get().is_some_and(|last| last.elapsed() < AT_MOST_EVERY) {
        return false;
    }
    // Then everything stays ready.
    if app.values.borrow().is_on("FastCapture") && this_pc::memory_in_use().is_none_or(|bytes| bytes < MUCH) {
        return !settings_are_open;
    }
    WITH_SETTINGS.set(settings_are_open);
    LAST.set(Some(Instant::now()));
    app.overlay.give_memory_back();
    this_pc::give_memory_back();
    !settings_are_open
}
