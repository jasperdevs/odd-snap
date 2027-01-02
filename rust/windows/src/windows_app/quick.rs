//! The quick toolbar: when it opens, and what its buttons start.

use super::{begin_with, capture_tools, fullscreen, is_idle, later, may_capture, monitor_under_pointer, quick_bar, screen, App, APP};
use oddsnap_core::text::Fonts;
use oddsnap_core::quick_bar::QuickBar;
use oddsnap_core::tools::Tool;

pub(super) fn toggle(app: &App) {
    if quick_bar::close() || app.overlay.is_open() || !is_idle(app) || !may_capture() {
        return;
    }
    let Some(monitor) = monitor_under_pointer() else { return };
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
    let make = |fonts: &mut dyn Fonts| QuickBar::new(tools, look, monitor.work, right_to_left, fonts);
    quick_bar::open(look, make, &app.text("Capture"), &tips, move |chosen| {
        let Some(app) = APP.with(|app| app.borrow().clone()) else { return };
        match (chosen, frozen) {
            (Some("_fullscreen"), Some((picture, area))) if is_idle(&app) => {
                begin_with(&app, "_fullscreen", |app| fullscreen(app, Some((&picture, area))));
            }
            (Some(tool), _) => later(tool),
            (None, _) => {}
        }
    });
}
