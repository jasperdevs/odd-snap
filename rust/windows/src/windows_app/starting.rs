//! Starting with the system, the entry in its menu, and removing OddSnap.

use super::*;
use crate::program::IS_RELEASED;
use oddsnap_setup::here::StoreStart;
use oddsnap_setup::Kind as Installed;

const STARTS: &str = "StartWithWindows";
const SHORTCUT: &str = "CreateStartMenuShortcut";

/// A test version never touches what the system knows about the real one.
fn is_real(app: &App) -> bool {
    IS_RELEASED && !app.made_up
}

fn set_starts(program: &Program, on: bool) -> Result<(), String> {
    if program.copy.kind != Installed::Store {
        return program.entries().set_starts_with_system(on).map_err(|why| why.to_string());
    }
    // Windows must not be asked on the thread of the windows.
    let start = StoreStart { task: program.names.startup_task.clone() };
    match std::thread::spawn(move || start.set(on)).join() {
        Ok(Ok(is_on)) if is_on || !on => Ok(()),
        Ok(Ok(_)) => Err("OddSnap is turned off under Startup apps in Windows Settings. Turn it on there.".into()),
        Ok(Err(why)) => Err(why.to_string()),
        Err(_) => Err(String::new()),
    }
}

/// What the user switched in the settings. False when the system did not take it, and then the old one is back.
pub(super) fn switched(app: &App, new: &Values) -> bool {
    if !is_real(app) {
        return true;
    }
    let is_other = |name: &str| app.values.borrow().is_on(name) != new.is_on(name);
    if is_other(STARTS) {
        if let Err(why) = set_starts(&app.program, new.is_on(STARTS)) {
            let _ = set_starts(&app.program, !new.is_on(STARTS));
            let body = "The previous startup setting was restored. Check Settings -> General and try again.";
            app.tell_error("Startup setting failed", body, &app.text(&why));
            return false;
        }
    }
    if is_other(SHORTCUT) {
        let set = |on| app.program.entries().set_shortcut(on);
        if let Err(why) = set(new.is_on(SHORTCUT)) {
            let _ = set(!new.is_on(SHORTCUT));
            app.tell_error("Shortcut setting failed", "The previous shortcut setting was restored.", &why.to_string());
            return false;
        }
    }
    true
}

/// Other settings are in place, or this is the start. Nothing waits for it.
pub(super) fn follow(app: &App, is_first_start: bool) {
    let program = &app.program;
    // The Store copy is also turned on and off in Windows Settings, so after the first start that decides.
    if !is_real(app) || (program.copy.kind == Installed::Store && !is_first_start) {
        return;
    }
    let (starts, has_shortcut) = (app.values.borrow().is_on(STARTS), app.values.borrow().is_on(SHORTCUT));
    let (program, log) = (program.clone(), app.log.clone());
    std::thread::spawn(move || {
        let result = match program.copy.kind {
            Installed::Store => set_starts(&program, starts),
            _ => program.entries().at_start(starts, has_shortcut).map_err(|why| why.to_string()),
        };
        if let Err(why) = result {
            log.error(&format!("startup.sync-entries: {why}"));
        }
    });
}

/// Whether the button does anything.
pub(super) fn can_remove() -> bool {
    IS_RELEASED
}

/// The user said yes. What there is goes when everything has ended.
pub(super) fn remove(app: &Rc<App>) {
    if !is_real(app) {
        return;
    }
    if app.program.copy.kind == Installed::Store {
        // Windows removes it, with its data.
        files::open(oddsnap_setup::texts::LIST_OF_APPS);
        return;
    }
    let app = app.clone();
    edit::may_quit(&app.clone(), move |quits| {
        if quits {
            app.removes.set(true);
            app.tell("Uninstalling", "OddSnap will close and remove its files.");
            record::end(&app);
            is_ready_to_leave(&app);
        }
    });
}
