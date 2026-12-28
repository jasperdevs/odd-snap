//! The quick toolbar: when it opens, and what its buttons start.

use super::{begin_with, capture_tools, fullscreen, is_idle, later, App, APP};
use crate::screen::{self, Monitor};
use crate::quick_bar;
use crate::text::WindowsFonts;
use oddsnap_core::quick_bar::QuickBar;
use oddsnap_core::tools::Tool;

pub(super) fn toggle(app: &App) {
    if quick_bar::close() || app.overlay.is_open() || !is_idle(app) {
        return;
    }
    let Some(monitor) = Monitor::under_pointer() else { return };
    app.read_settings();
    let settings = app.settings.borrow().clone();
    // It takes the keyboard, and menus of other apps close then. So the screen is taken before, unless it has to wait.
    let frozen = if settings.delay == 0 { app.grab(&monitor, true) } else { None };
    let tools: Vec<(Tool, String)> = capture_tools(app).into_iter().map(|tool| (tool, app.text(tool.label))).collect();
    let tip = |(tool, label): &(Tool, String)| match app.shortcut(tool.id) {
        Some(shortcut) => format!("{label} ({shortcut})"),
        None => label.clone(),
    };
    let tips: Vec<String> = tools.iter().map(tip).collect();
    let (look, right_to_left) = (screen::look(monitor.scale * settings.ui_scale), app.texts.borrow().language.right_to_left);
    let make = |fonts: &mut WindowsFonts| QuickBar::new(tools, look, monitor.work, right_to_left, fonts);
    quick_bar::open(make, &app.text("Capture"), &tips, move |chosen| {
        let Some(app) = APP.with(|app| app.borrow().clone()) else { return };
        match (chosen, frozen) {
            (Some("_fullscreen"), Some((pixels, area))) if is_idle(&app) => {
                begin_with(&app, "_fullscreen", |app| fullscreen(app, Some((&pixels, area))));
            }
            (Some(tool), _) => later(tool),
            (None, _) => {}
        }
    });
}
