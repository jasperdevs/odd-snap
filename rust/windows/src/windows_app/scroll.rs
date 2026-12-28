//! Scrolling captures in the app.

use super::*;
use crate::scrolling;
use oddsnap_core::prompt::Prompt;

/// A page is ready, or there is none. It brings a `Result<Image, String>`.
pub(super) const PAGE: u32 = WM_APP + 6;

pub(super) fn start(app: &App) {
    let Some(monitor) = Monitor::under_pointer() else { return };
    let Some((picture, area)) = app.grab(&monitor, app.settings.borrow().all_monitors) else {
        return app.tell_error("Scroll capture error", "OddSnap could not start scrolling capture. Try again with a visible scrollable window.", "");
    };
    let prompt = Prompt {
        text: app.text("Drag to select scrolling area"),
        monitor: Rect::new(monitor.area.x - area.x, monitor.area.y - area.y, monitor.area.w, monitor.area.h),
        formats: Vec::new(),
        chosen: 0,
        icon: "check",
        takes_windows: false,
        smallest: 20,
    };
    app.area.set(area);
    let start = Start { tool: "rect", tip: &|_| String::new(), adjust: None, prompt: Some(prompt), settings: edit::settings_of_app(), words: edit::words() };
    app.overlay.open(&monitor, area, picture, &app.settings.borrow(), start);
}

/// `area` is on the screen.
pub(super) fn chosen(app: &App, area: Rect) {
    let texts = app.texts.borrow().clone();
    let window = TRAY_WINDOW.get() as isize;
    let sounds = app.sounds.clone();
    let is_open = scrolling::start(scrolling::Start {
        area,
        manual: app.values.borrow().int("ScrollingCaptureMode") == 1,
        ui_scale: app.settings.borrow().ui_scale,
        text: Box::new(move |text| texts.translate(text).into_owned()),
        frames: record::screen(app, area),
        stopped: Box::new(move || sounds.play(Heard::RecordStop)),
        done: Box::new(move |page| {
            let page = Box::into_raw(Box::new(page));
            // SAFETY: as in `in_background`.
            unsafe {
                if PostMessageW(window as HWND, PAGE, 0, page as LPARAM) == 0 {
                    drop(Box::from_raw(page));
                }
            }
        }),
    });
    if is_open {
        app.sounds.play(Heard::RecordStart);
    } else {
        app.tell_error("Scroll capture error", "OddSnap could not start scrolling capture. Try again with a visible scrollable window.", "");
    }
}

pub(super) fn done(app: &App, page: Result<Image, String>) {
    match page {
        Ok(page) => keep(app, page),
        Err(why) => {
            let body = "OddSnap could not finish the scrolling capture. Try a smaller scroll area or a visible scrollable window.";
            app.tell_error("Scroll capture error", body, &why);
        }
    }
}
