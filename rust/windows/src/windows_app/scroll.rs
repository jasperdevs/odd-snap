//! Scrolling captures in the app.

use super::*;
use oddsnap_core::prompt::Prompt;

pub(super) fn start(app: &App) {
    let Some(monitor) = monitor_under_pointer() else { return };
    let failed = || app.tell_error("Scroll capture error", "OddSnap could not start scrolling capture. Try again with a visible scrollable window.", &app.why_not.take());
    overlay::was_escape_pressed();
    let all_monitors = app.settings.borrow().all_monitors;
    let Some((picture, area)) = app.grab_to_choose(&monitor, all_monitors) else { return failed() };
    let prompt = Prompt {
        text: app.text("Drag to select scrolling area"),
        monitor: Rect::new(monitor.area.x - area.x, monitor.area.y - area.y, monitor.area.w, monitor.area.h),
        formats: Vec::new(),
        chosen: 0,
        icon: "check",
        takes_windows: false,
        smallest: 20,
        right_button_cancels: false,
    };
    app.area.set(area);
    let start = Start { tool: "rect", names: Vec::new(), right_to_left: false, adjust: None, prompt: Some(prompt), settings: edit::settings_of_app(), words: edit::words() };
    let is_open = app.overlay.open(&monitor, area, picture, &app.settings.borrow(), start);
    if !is_open {
        failed();
    }
}

/// `area` is on the screen.
pub(super) fn chosen(app: &App, area: Rect) {
    let texts = app.texts.borrow().clone();
    let sounds = app.sounds.clone();
    let is_open = scrolling::start(scrolling::Start {
        area,
        manual: app.values.borrow().int("ScrollingCaptureMode") == 1,
        ui_scale: app.settings.borrow().ui_scale,
        text: Box::new(move |text| texts.translate(text).into_owned()),
        frames: record::screen(app, area),
        stopped: Box::new(move || sounds.play(Heard::RecordStop)),
        done: Box::new(|page| run_here(move |app| done(app, page))),
    });
    if is_open {
        app.sounds.play(Heard::RecordStart);
    } else {
        app.tell_error("Scroll capture error", "OddSnap could not start scrolling capture. Try again with a visible scrollable window.", "");
    }
}

fn done(app: &App, page: Result<Image, String>) {
    match page {
        Ok(page) => keep(app, page),
        Err(why) => {
            let body = "OddSnap could not finish the scrolling capture. Try a smaller scroll area or a visible scrollable window.";
            app.tell_error("Scroll capture error", body, &why);
        }
    }
}
