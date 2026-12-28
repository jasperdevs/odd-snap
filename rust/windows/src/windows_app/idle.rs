//! Gives memory back once nothing happens, because OddSnap runs all day.

use super::{events, is_idle, this_pc, App};
use crate::recording;

pub(super) const REST: usize = 6;
const AFTER: u32 = 10_000;

/// After everything that uses memory. Doing more puts it off.
pub(super) fn wait() {
    events::timer(REST, AFTER);
}

/// False when it has to be tried again later.
pub(super) fn rest(app: &App) -> bool {
    let is_used = app.overlay.is_open() || recording::is_open() || !is_idle(app) || app.working.borrow().iter().any(|thread| !thread.is_finished()) || app.uploads.are_running();
    if is_used || this_pc::is_in_front() {
        return false;
    }
    // Then everything stays ready.
    if app.values.borrow().is_on("FastCapture") {
        return true;
    }
    *app.card.borrow_mut() = None;
    this_pc::give_memory_back();
    true
}
