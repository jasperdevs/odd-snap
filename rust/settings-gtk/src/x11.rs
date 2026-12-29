//! What GTK 4 cannot do: put a window somewhere, and keep it above the others. OddSnap runs with X11, also in Wayland.

use gdk4_x11::{X11Monitor, X11Surface};
use gtk4::prelude::*;
use oddsnap_core::geometry::{Point, Rect};
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::*;
use x11rb::wrapper::ConnectionExt as _;

/// The number that a window has for the rest of the system. 0 when it has none.
pub fn number(window: &impl IsA<gtk4::Native>) -> u64 {
    window.surface().and_then(|surface| surface.downcast::<X11Surface>().ok()).map_or(0, |surface| surface.xid())
}

/// Before it is shown: not in the list of windows, and it does not take the keyboard from anyone.
pub fn stay_quiet(window: &gtk4::Window) {
    WidgetExt::realize(window);
    if let Some(surface) = window.surface().and_then(|surface| surface.downcast::<X11Surface>().ok()) {
        surface.set_skip_taskbar_hint(true);
        surface.set_skip_pager_hint(true);
        surface.set_user_time(0);
    }
}

/// How high a window can be on the smallest monitor, without the panels of the desktop. Before a window is shown nobody
/// knows on which monitor it will be.
pub fn free_height() -> Option<i32> {
    let all = gtk4::gdk::Display::default()?.monitors();
    let high = |n: u32| {
        let monitor = all.item(n)?.downcast::<gtk4::gdk::Monitor>().ok()?;
        let area = monitor.downcast_ref::<X11Monitor>().map_or_else(|| monitor.geometry(), |monitor| monitor.workarea());
        Some(area.height()).filter(|height| *height > 0)
    };
    (0..all.n_items()).filter_map(high).min()
}

fn atom(server: &impl Connection, name: &str) -> Option<u32> {
    Some(server.intern_atom(false, name.as_bytes()).ok()?.reply().ok()?.atom)
}

/// After it is shown. Without X11 the system decides, and that is all right too.
pub fn keep_above(window: &gtk4::Window) {
    let number = number(window) as u32;
    if number == 0 {
        return;
    }
    let send = || {
        let (server, screen) = x11rb::connect(None).ok()?;
        let root = server.setup().roots[screen].root;
        let (state, above) = (atom(&server, "_NET_WM_STATE")?, atom(&server, "_NET_WM_STATE_ABOVE")?);
        let message = ClientMessageEvent::new(32, number, state, [1, above, 0, 1, 0]);
        server.send_event(false, root, EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT, message).ok()?;
        server.sync().ok()
    };
    // The window then is where the system puts it.
    let _ = send();
}

/// Once the window manager has the window, and has put it somewhere. Before that it would forget another place.
pub fn when_managed(window: &gtk4::Window, run: impl Fn(&gtk4::Window) + 'static) {
    let (window, tries) = (window.clone(), std::cell::Cell::new(0));
    let is_managed = |number: u32| {
        let (server, _) = x11rb::connect(None).ok()?;
        let state = server.get_property(false, number, atom(&server, "WM_STATE")?, AtomEnum::ANY, 0, 1).ok()?.reply().ok()?;
        (state.type_ != 0).then_some(())
    };
    gtk4::glib::timeout_add_local(std::time::Duration::from_millis(30), move || {
        tries.set(tries.get() + 1);
        let number = number(&window) as u32;
        // Some managers do not say it.
        if number != 0 && is_managed(number).is_none() && tries.get() < 50 {
            return gtk4::glib::ControlFlow::Continue;
        }
        run(&window);
        gtk4::glib::ControlFlow::Break
    });
}

/// The monitors, each with the part of it that the panels of the desktop leave free. GTK leaves out those that are only a
/// part of a real one, as people have them on a very wide screen.
fn monitors(server: &impl Connection, root: Window) -> Option<Vec<(Rect, Rect)>> {
    let numbers = |name: &str| -> Vec<i32> {
        let found = atom(server, name).and_then(|name| server.get_property(false, root, name, AtomEnum::CARDINAL, 0, 1024).ok()?.reply().ok());
        found.iter().flat_map(|found| found.value32().into_iter().flatten()).map(|n| n as i32).collect()
    };
    let areas = |name: &str| -> Vec<Rect> { numbers(name).chunks_exact(4).map(|part| Rect::new(part[0], part[1], part[2], part[3])).collect() };
    let desktop = numbers("_NET_CURRENT_DESKTOP").first().copied().unwrap_or(0);
    let mut free = areas(&format!("_GTK_WORKAREAS_D{desktop}"));
    if free.is_empty() {
        // For all monitors together.
        free = areas("_NET_WORKAREA").get(desktop as usize).copied().into_iter().collect();
    }
    let all = server.randr_get_monitors(root, true).ok()?.reply().ok()?.monitors;
    let both = all.iter().map(|one| {
        let area = Rect::new(one.x.into(), one.y.into(), one.width.into(), one.height.into());
        let parts = free.iter().map(|free| free.intersect(area)).filter(|free| !free.is_empty());
        (area, parts.max_by_key(|free| i64::from(free.w) * i64::from(free.h)).unwrap_or(area))
    });
    Some(both.collect())
}

/// In the middle of the monitor with the mouse, as far as the panels of the desktop leave it free.
pub fn to_middle(window: &gtk4::Window) {
    let number = number(window) as u32;
    if number == 0 {
        return;
    }
    let send = || {
        let (server, screen) = x11rb::connect(None).ok()?;
        let root = server.setup().roots[screen].root;
        let mouse = server.query_pointer(root).ok()?.reply().ok()?;
        let mouse = Point { x: mouse.root_x.into(), y: mouse.root_y.into() };
        let (_, free) = monitors(&server, root)?.into_iter().find(|(area, _)| area.contains(mouse))?;
        let size = server.get_geometry(number).ok()?.reply().ok()?;
        let middle = |from: i32, room: i32, size: u16| from + ((room - i32::from(size)) / 2).max(0);
        let at = (middle(free.x, free.w, size.width), middle(free.y, free.h, size.height));
        server.configure_window(number, &ConfigureWindowAux::new().x(at.0).y(at.1)).ok()?;
        server.sync().ok()
    };
    // The window then is where the system puts it.
    let _ = send();
}

/// Into the corner at the bottom right of what the panels of the desktop leave free. `edge` is how far from it.
pub fn to_corner(window: &gtk4::Window, edge: i32) {
    let number = number(window) as u32;
    let Some(monitor) = window.surface().and_then(|surface| RootExt::display(window).monitor_at_surface(&surface)) else { return };
    let (of, dots) = (monitor.geometry(), window.scale_factor());
    let send = || {
        let (server, screen) = x11rb::connect(None).ok()?;
        let root = server.setup().roots[screen].root;
        let work = server.get_property(false, root, atom(&server, "_NET_WORKAREA")?, AtomEnum::CARDINAL, 0, 4).ok()?.reply().ok();
        let work: Vec<i32> = work.iter().flat_map(|work| work.value32().into_iter().flatten()).map(|n| n as i32).collect();
        // It is for all monitors together, so only what is on this one counts.
        let (mut right, mut bottom) = ((of.x() + of.width()) * dots, (of.y() + of.height()) * dots);
        if let [x, y, width, height] = work[..] {
            (right, bottom) = (right.min(x + width), bottom.min(y + height));
        }
        let size = server.get_geometry(number).ok()?.reply().ok()?;
        let at = (right - i32::from(size.width) - edge * dots, bottom - i32::from(size.height) - edge * dots);
        server.configure_window(number, &ConfigureWindowAux::new().x(at.0).y(at.1)).ok()?;
        server.sync().ok()
    };
    if number != 0 {
        let _ = send();
    }
}
