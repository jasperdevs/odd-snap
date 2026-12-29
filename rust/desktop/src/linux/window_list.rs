//! The windows of all programs. Of those on Wayland only the ones that use X are known.

use super::x::{self, X};
use super::{bus, is_wayland, surface};
use crate::events::Handle;
use bus::Place;
use oddsnap_core::capture::Window;
use oddsnap_core::geometry::{Point, Rect};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use zbus::blocking::connection::Builder;
use zbus::blocking::Connection;
use zbus::zvariant::OwnedObjectPath;

struct Found {
    window: u32,
    area: Rect,
}

/// The top one first.
fn find(x: &X) -> Vec<Found> {
    let mut all = x.numbers(x.root, "_NET_CLIENT_LIST_STACKING");
    // Not every window manager has that list, or has it from the start.
    if all.is_empty() {
        all = x.numbers(x.root, "_NET_CLIENT_LIST");
    }
    let desktop = x.number(x.root, "_NET_CURRENT_DESKTOP").unwrap_or(0);
    let is_seen = |window: &u32| {
        !x.has(*window, "_NET_WM_STATE", "_NET_WM_STATE_HIDDEN")
            && !x.has(*window, "_NET_WM_WINDOW_TYPE", "_NET_WM_WINDOW_TYPE_DESKTOP")
            && x.number(*window, "_NET_WM_DESKTOP").is_none_or(|on| on == desktop || on == u32::MAX)
    };
    all.into_iter().rev().filter(is_seen).filter_map(|window| Some(Found { window, area: seen_area(x, window)? })).collect()
}

/// The title bar is around it, and a shadow that the program draws itself is inside of it.
fn seen_area(x: &X, window: u32) -> Option<Rect> {
    let mut area = x.area(window)?;
    for (name, sign) in [("_NET_FRAME_EXTENTS", 1), ("_GTK_FRAME_EXTENTS", -1)] {
        if let [left, right, top, bottom] = x.numbers(window, name)[..] {
            let [left, right, top, bottom] = [left, right, top, bottom].map(|side| side as i32 * sign);
            area = Rect::new(area.x - left, area.y - top, area.w + left + right, area.h + top + bottom);
        }
    }
    Some(area)
}

pub fn all(area: Rect, except: Handle) -> Vec<Window> {
    const SMALLEST: i32 = 2;
    let Some(x) = x::any() else { return Vec::new() };
    let counts = |found: &Found| {
        let seen = found.area.intersect(area);
        seen.w > SMALLEST && seen.h > SMALLEST && u64::from(found.window) != except.0 && !surface::is_kept_out(found.window)
    };
    let in_picture = |found: Found| {
        let seen = found.area.intersect(area);
        Window { area: Rect { x: seen.x - area.x, y: seen.y - area.y, ..seen }, can_be_taken: true }
    };
    find(x).into_iter().filter(counts).map(in_picture).collect()
}

pub fn at(area: Rect) -> Option<Handle> {
    find(x::any()?).into_iter().find(|found| found.area == area).map(|found| Handle(found.window.into()))
}

pub fn active() -> Option<u32> {
    let x = x::any()?;
    let ask = || x.number(x.root, "_NET_ACTIVE_WINDOW").filter(|window| *window != 0);
    let mut window = ask();
    if window.is_some_and(surface::was_hidden) {
        // The window manager still has to give the keyboard to the one below.
        let end = Instant::now() + Duration::from_millis(500);
        while window.is_none_or(surface::was_hidden) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
            window = ask();
        }
    }
    window
}

pub fn in_front(except: Handle) -> Result<(Handle, Rect), &'static str> {
    const NOTHING: &str = "Couldn't find the active window. Focus a visible app window and try again.";
    let x = x::any().ok_or(NOTHING)?;
    let window = active().ok_or(NOTHING)?;
    if u64::from(window) == except.0 || surface::is_kept_out(window) {
        return Err("OddSnap cannot capture its own capture controls. Focus another visible window and try again.");
    }
    let found = find(x).into_iter().find(|found| found.window == window && !found.area.is_empty());
    let found = found.ok_or("The active window is not a regular capturable window. Focus a visible app window or use region capture.")?;
    Ok((Handle(window.into()), found.area))
}

pub fn activate(window: Handle) {
    let id = window.0 as u32;
    if surface::is_ours(id) {
        surface::activate(window);
    } else if let Some(x) = x::any() {
        x.ask(id, "_NET_ACTIVE_WINDOW", [2, 0, 0, 0, 0]);
        x.flush();
    }
}

type Part = (String, OwnedObjectPath);

/// The programs say it there for people who cannot see them.
fn readers() -> Option<&'static Connection> {
    static READERS: OnceLock<Option<Connection>> = OnceLock::new();
    let open = || {
        let place = Place { service: "org.a11y.Bus", path: "/org/a11y/bus", interface: "org.a11y.Bus" };
        let address: String = bus::ask(bus::session()?, place, "GetAddress", &()).ok()?;
        Builder::address(address.as_str()).ok()?.method_timeout(Duration::from_millis(200)).build().ok()
    };
    READERS.get_or_init(open).as_ref()
}

pub fn parts_around(window: Handle, at: Point) -> Vec<Rect> {
    let process = x::any().filter(|_| !is_wayland()).and_then(|x| x.number(window.0 as u32, "_NET_WM_PID"));
    process.and_then(|process| find_parts(process, at)).unwrap_or_default()
}

fn find_parts(process: u32, at: Point) -> Option<Vec<Rect>> {
    const COMPONENT: &str = "org.a11y.atspi.Component";
    const DEEPEST: usize = 40;
    let (bus, end) = (readers()?, Instant::now() + Duration::from_millis(400));
    let children = |(service, path): &Part| -> Vec<Part> {
        bus::ask(bus, Place { service, path: path.as_str(), interface: "org.a11y.atspi.Accessible" }, "GetChildren", &()).unwrap_or_default()
    };
    let area = |(service, path): &Part| -> Option<Rect> {
        let (x, y, w, h) = bus::ask::<(i32, i32, i32, i32)>(bus, Place { service, path: path.as_str(), interface: COMPONENT }, "GetExtents", &(0u32,)).ok()?;
        Some(Rect::new(x, y, w, h))
    };
    let registry = ("org.a11y.atspi.Registry".to_owned(), OwnedObjectPath::try_from("/org/a11y/atspi/accessible/root").ok()?);
    let system = Place { service: "org.freedesktop.DBus", path: "/org/freedesktop/DBus", interface: "org.freedesktop.DBus" };
    let is_it = |program: &Part| bus::ask::<u32>(bus, system, "GetConnectionUnixProcessID", &(&program.0,)).is_ok_and(|owner| owner == process);
    let windows = children(&registry).into_iter().take_while(|_| Instant::now() < end).filter(is_it).flat_map(|program| children(&program));
    let mut current = windows.take_while(|_| Instant::now() < end).find(|window| area(window).is_some_and(|area| area.contains(at)))?;
    let mut parts = Vec::new();
    for _ in 0..DEEPEST {
        let (service, path) = &current;
        let place = Place { service, path: path.as_str(), interface: COMPONENT };
        let Ok(next) = bus::ask::<Part>(bus, place, "GetAccessibleAtPoint", &(at.x, at.y, 0u32)) else { break };
        if next.1.as_str().ends_with("/null") || next == current || Instant::now() >= end {
            break;
        }
        current = next;
        parts.extend(area(&current).filter(|area| !area.is_empty() && area.contains(at)));
    }
    Some(parts)
}
