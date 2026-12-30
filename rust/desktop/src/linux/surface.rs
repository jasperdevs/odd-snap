//! The windows that OddSnap draws itself. Small ones belong to nobody, so the window manager does not move them.

use super::typing::{self, Typed};
use super::x::{self, Memory, X};
use super::{clipboard, dragging, events, flash, is_desktop, is_wayland, menu, screen, shortcuts};
use crate::events::{Event, Handle, NO_WINDOW};
use crate::plain::keys::Layout;
use crate::plain::places;
use crate::surface::{InCaptures, Input, Kind, Listener, Start};
use gtk4::glib::{self, ControlFlow, Priority, SourceId};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::Color;
use oddsnap_core::readable::Readable;
use oddsnap_drawing::Modifiers;
use oddsnap_editor::{Cursor, MouseButton};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::properties::{AspectRatio, WmSizeHints, WmSizeHintsSpecification};
use x11rb::protocol::randr::{ConnectionExt as _, NotifyMask};
use x11rb::protocol::render::{self, ConnectionExt as _};
use x11rb::protocol::shape::SK;
use x11rb::protocol::xfixes::ConnectionExt as _;
use x11rb::protocol::xinput::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{self, *};
use x11rb::protocol::Event as Happened;

const TWICE: u32 = 500;
const SAME_PLACE: i32 = 4;
/// Below what X says, so a picture is only drawn when everything that happened is known.
const DRAWS: Priority = Priority::HIGH_IDLE;

struct Own {
    start: Start,
    listener: Rc<Listener>,
    /// The inside of it on the screen.
    area: Rect,
    is_shown: bool,
    /// What it looks like, kept by X, and how large that is.
    picture: Option<(Pixmap, (i32, i32))>,
    gc: Gcontext,
    fill: Option<Color>,
    opacity: f32,
    cursor: Option<Cursor>,
    caret: Option<Rect>,
    timers: HashMap<usize, SourceId>,
    wants_draw: Option<Option<SourceId>>,
    last_draw: Option<Instant>,
    /// Hidden for the user, but not for the system yet.
    is_leaving: bool,
    takes_files: bool,
}

#[derive(Default)]
struct Mouse {
    /// Which buttons are held, and where they were pressed.
    held: HashSet<u8>,
    on: Window,
    last: Option<(u8, Window, Point, u32)>,
    clicks: u32,
}

thread_local! {
    static OPEN: RefCell<BTreeMap<Window, Own>> = const { RefCell::new(BTreeMap::new()) };
    static MOUSE: RefCell<Mouse> = RefCell::default();
    static KEYS: RefCell<HashSet<u8>> = RefCell::default();
    static FOCUS: Cell<Handle> = const { Cell::new(NO_WINDOW) };
    /// The window that asked for the keyboard last.
    static WANTS_KEYS: Cell<Handle> = const { Cell::new(NO_WINDOW) };
    static LAYOUT: RefCell<Option<Rc<Layout>>> = const { RefCell::new(None) };
    static CURSORS: RefCell<Vec<(Option<Cursor>, xproto::Cursor)>> = const { RefCell::new(Vec::new()) };
    static MEMORY: RefCell<Option<Memory>> = const { RefCell::new(None) };
    static FRAMES: RefCell<HashMap<bool, [i32; 4]>> = RefCell::default();
    static RAISES: Cell<bool> = const { Cell::new(false) };
    /// The window that has the pointer, although one that lets it through took it.
    static COVERED: Cell<Handle> = const { Cell::new(NO_WINDOW) };
    /// The free windows that were there before the capture screen, see `put_under`.
    static UNDER: RefCell<Vec<Window>> = const { RefCell::new(Vec::new()) };
}

/// The windows that pictures of the screen should not have, for any thread.
struct Kept {
    /// Nothing for one of GTK, which is moved without us.
    area: Option<Rect>,
    is_shown: bool,
    in_captures: InCaptures,
    /// How many pictures are being taken without it.
    hidden: usize,
    /// The parts that are there, when nothing can be see-through.
    shape: Option<Vec<Rect>>,
}

static KEPT: Mutex<BTreeMap<Window, Kept>> = Mutex::new(BTreeMap::new());
static KEEPS_OUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn kept<T>(act: impl FnOnce(&mut BTreeMap<Window, Kept>) -> T) -> T {
    act(&mut KEPT.lock().unwrap_or_else(PoisonError::into_inner))
}

fn with<T>(window: Handle, act: impl FnOnce(&mut Own) -> T) -> Option<T> {
    OPEN.with_borrow_mut(|open| open.get_mut(&(window.0 as Window)).map(act))
}

fn id(window: Handle) -> Window {
    window.0 as Window
}

fn handle_of(window: Window) -> Handle {
    Handle(window.into())
}

pub fn send(window: Handle, input: Input) -> bool {
    let listener = with(window, |own| own.listener.clone());
    listener.is_some_and(|listener| listener(window, input))
}

pub fn send_all(input: &Input) {
    let all: Vec<Window> = OPEN.with_borrow(|open| open.keys().copied().collect());
    for window in all {
        send(handle_of(window), input.clone());
    }
}

pub fn is_ours(window: Window) -> bool {
    OPEN.with_borrow(|open| open.contains_key(&window))
}

/// Those that never are in a picture of the screen, so a capture does not take them for one of the windows.
pub fn is_kept_out(window: Window) -> bool {
    kept(|all| all.get(&window).is_some_and(|kept| is_out(kept.in_captures)))
}

/// One of ours that was just hidden can have the keyboard for a moment longer, as far as the window manager says.
pub fn was_hidden(window: Window) -> bool {
    OPEN.with_borrow(|open| open.get(&window).is_some_and(|own| !own.is_shown))
}

/// Whether one of those is at this place of the screen now.
pub fn has_kept_out(at: Point) -> bool {
    kept(|all| all.values().any(|kept| kept.is_shown && kept.area.is_some_and(|area| area.contains(at))))
}

fn is_out(in_captures: InCaptures) -> bool {
    match in_captures {
        InCaptures::Always => false,
        InCaptures::Usually => KEEPS_OUT.load(std::sync::atomic::Ordering::Relaxed),
        InCaptures::Never => true,
    }
}

/// The window of ours that has the keyboard.
pub fn focused() -> Handle {
    FOCUS.get()
}

pub fn start(x: &X) {
    let all = NotifyMask::SCREEN_CHANGE | NotifyMask::CRTC_CHANGE | NotifyMask::OUTPUT_CHANGE;
    let _ = x.c.randr_select_input(x.root, all);
    let _ = x.c.change_window_attributes(x.root, &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE));
    x.flush();
}

pub fn can_blend() -> bool {
    x::any().is_some_and(|x| x.blended.is_some() && x.owner_of(&format!("_NET_WM_CM_S{}", x.screen)) != 0)
}

fn sizes(start: &Start, area: Rect) -> WmSizeHints {
    let limit = |size: (i32, i32)| (size.0 > 0 && size.1 > 0).then_some(size);
    let (smallest, largest) = if let Kind::Titled { smallest, largest, .. } = &start.kind { (limit(*smallest), limit(*largest)) } else { (None, None) };
    WmSizeHints {
        position: Some((WmSizeHintsSpecification::UserSpecified, area.x, area.y)),
        size: Some((WmSizeHintsSpecification::UserSpecified, area.w, area.h)),
        min_size: smallest,
        max_size: largest,
        size_increment: None,
        aspect: None::<(AspectRatio, AspectRatio)>,
        base_size: None,
        // The place is that of the inside, and not of the frame.
        win_gravity: Some(Gravity::STATIC),
    }
}

pub fn open(start: Start, listener: Rc<Listener>) -> Option<Handle> {
    let x = x::main()?;
    let area = Rect { w: start.area.w.max(1), h: start.area.h.max(1), ..start.area };
    let window = x.c.generate_id().ok()?;
    let is_free = start.kind == Kind::Float;
    let mut about = CreateWindowAux::new().border_pixel(0).background_pixel(0).bit_gravity(Gravity::NORTH_WEST).override_redirect(u32::from(is_free)).event_mask(
        EventMask::EXPOSURE
            | EventMask::STRUCTURE_NOTIFY
            | EventMask::KEY_PRESS
            | EventMask::KEY_RELEASE
            | EventMask::BUTTON_PRESS
            | EventMask::BUTTON_RELEASE
            | EventMask::POINTER_MOTION
            | EventMask::ENTER_WINDOW
            | EventMask::LEAVE_WINDOW
            | EventMask::FOCUS_CHANGE
            | EventMask::PROPERTY_CHANGE,
    );
    let mut visual = x11rb::COPY_FROM_PARENT;
    if let Some((blended, colors)) = x.blended {
        visual = blended;
        about = about.colormap(colors);
    }
    let (w, h) = (area.w as u16, area.h as u16);
    let made = x.c.create_window(x.depth, window, x.root, area.x as i16, area.y as i16, w, h, 0, WindowClass::INPUT_OUTPUT, visual, &about);
    made.ok()?.check().inspect_err(|error| super::log("window", error)).ok()?;

    x.set_text(window, "WM_CLASS", "STRING", b"OddSnap\0OddSnap\0");
    x.set_atoms(window, "WM_PROTOCOLS", &["WM_DELETE_WINDOW", "_NET_WM_PING", "WM_TAKE_FOCUS"]);
    x.set_numbers(window, "_NET_WM_PID", "CARDINAL", &[std::process::id()]);
    let _ = sizes(&start, area).set_normal_hints(&x.c, window);
    let mut title = "OddSnap";
    match &start.kind {
        // KDE fades other free windows in, which would take longer than what most of them are there for.
        Kind::Float => x.set_atoms(window, "_NET_WM_WINDOW_TYPE", &["_NET_WM_WINDOW_TYPE_UTILITY"]),
        Kind::Cover => x.set_numbers(window, "_MOTIF_WM_HINTS", "_MOTIF_WM_HINTS", &[2, 0, 0, 0, 0]),
        Kind::Titled { title: own, owner, is_tool, .. } => {
            title = own;
            let kind = if *is_tool { "UTILITY" } else if owner.is_null() { "NORMAL" } else { "DIALOG" };
            x.set_atoms(window, "_NET_WM_WINDOW_TYPE", &[&format!("_NET_WM_WINDOW_TYPE_{kind}")]);
            if !owner.is_null() {
                x.set_numbers(window, "WM_TRANSIENT_FOR", "WINDOW", &[id(*owner)]);
            }
        }
    }
    write_title(x, window, title);
    if !start.blends {
        say_solid(x, window, area);
    }
    if start.is_click_through {
        set_shape(x, window, SK::INPUT, Some(&[]));
    }
    let kept_out = Kept { area: Some(area), is_shown: false, in_captures: start.in_captures, hidden: 0, shape: None };
    if start.in_captures != InCaptures::Always {
        kept(|all| all.insert(window, kept_out));
    }
    let own = Own {
        listener, area, is_shown: false, picture: None, gc: x.new_gc(window), fill: None, opacity: 1.0, cursor: Some(Cursor::Arrow), caret: None, timers: HashMap::new(),
        wants_draw: None, last_draw: None, is_leaving: false, takes_files: false, start,
    };
    OPEN.with_borrow_mut(|open| open.insert(window, own));
    apply_cursor(x, window, Some(Cursor::Arrow));
    Some(handle_of(window))
}

/// It can have see-through parts, but has none, so what is behind it does not have to be drawn. It has to be the true size:
/// what is said to be solid next to it is black on GNOME, where the shadow of the frame would be.
fn say_solid(x: &X, window: Window, area: Rect) {
    if x.blended.is_some() {
        x.set_numbers(window, "_NET_WM_OPAQUE_REGION", "CARDINAL", &[0, 0, area.w as u32, area.h as u32]);
    }
}

/// All of it again with None.
fn set_shape(x: &X, window: Window, kind: SK, parts: Option<&[Rect]>) {
    let Some(parts) = parts else {
        let _ = x.c.xfixes_set_window_shape_region(window, kind, 0, 0, 0u32);
        return;
    };
    let Ok(region) = x.c.generate_id() else { return };
    let part = |part: &Rect| Rectangle { x: part.x as i16, y: part.y as i16, width: part.w as u16, height: part.h as u16 };
    let _ = x.c.xfixes_create_region(region, &parts.iter().map(part).collect::<Vec<_>>());
    let _ = x.c.xfixes_set_window_shape_region(window, kind, 0, 0, region);
    let _ = x.c.xfixes_destroy_region(region);
}

pub fn close(window: Handle) {
    let Some(x) = x::main() else { return };
    let Some(own) = OPEN.with_borrow_mut(|open| open.remove(&id(window))) else { return };
    // What belongs to it goes with it.
    while let Some(child) = child_of(window) {
        close(child);
    }
    kept(|all| all.remove(&id(window)));
    for (_, timer) in own.timers {
        timer.remove();
    }
    if let Some(Some(waits)) = own.wants_draw {
        waits.remove();
    }
    if FOCUS.get() == window {
        FOCUS.set(NO_WINDOW);
        typing::leave();
    }
    MOUSE.with_borrow_mut(|mouse| if mouse.on == id(window) { mouse.held.clear() });
    if let Some((picture, _)) = own.picture {
        let _ = x.c.free_pixmap(picture);
    }
    let _ = x.c.free_gc(own.gc);
    let _ = x.c.destroy_window(id(window));
    x.flush();
    // The window manager gives the keyboard to any window, but the user was in this one.
    if let Kind::Titled { owner, .. } = &own.start.kind {
        if own.is_shown && !owner.is_null() {
            activate(*owner);
        }
    }
    (own.listener)(window, Input::Gone);
}

/// The window that is open and belongs to this one. Until it is closed this one takes no input.
fn child_of(window: Handle) -> Option<Handle> {
    let belongs = |own: &Own| own.is_shown && matches!(&own.start.kind, Kind::Titled { owner, .. } if *owner == window);
    OPEN.with_borrow(|open| open.iter().find(|(_, own)| belongs(own)).map(|(window, _)| handle_of(*window)))
}

pub fn show(window: Handle, activates: bool) {
    let Some(x) = x::main() else { return };
    let Some((kind, area, was_shown, in_captures)) = with(window, |own| (own.start.kind.clone(), own.area, std::mem::replace(&mut own.is_shown, true), own.start.in_captures)) else { return };
    if with(window, |own| std::mem::take(&mut own.is_leaving)) == Some(true) {
        let _ = x.c.configure_window(id(window), &ConfigureWindowAux::new().x(area.x).y(area.y));
    }
    if !was_shown {
        kept(|all| all.get_mut(&id(window)).map(|kept| kept.is_shown = true));
        // What it looks like is there from the start, so it never flashes empty.
        let first = with(window, |own| own.picture.filter(|_| own.opacity >= 1.0).map(|(picture, _)| picture)).flatten();
        if let Some(picture) = first {
            let _ = x.c.change_window_attributes(id(window), &ChangeWindowAttributesAux::new().background_pixmap(picture));
        }
        if kind == Kind::Cover {
            let others = OPEN.with_borrow(|open| open.iter().filter(|(_, own)| own.is_shown && own.start.kind == Kind::Float).map(|(window, _)| *window).collect());
            UNDER.set(others);
        }
        let above = (kind == Kind::Cover).then(|| prepare_cover(x, id(window), area)).flatten();
        if let Kind::Titled { owner, is_on_top, is_tool, .. } = &kind {
            // The window manager takes these away when a window is hidden.
            let mut state = Vec::new();
            for (is_so, names) in [(*is_on_top, &["ABOVE"][..]), (*is_tool, &["SKIP_TASKBAR", "SKIP_PAGER"]), (!owner.is_null(), &["MODAL"])] {
                state.extend(names.iter().filter(|_| is_so).map(|name| x.atom(&format!("_NET_WM_STATE_{name}"))));
            }
            x.set_numbers(id(window), "_NET_WM_STATE", "ATOM", &state);
        }
        if kind == Kind::Float {
            let _ = x.c.configure_window(id(window), &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE));
        } else {
            let time = if activates { x11rb::CURRENT_TIME } else { 0 };
            if !activates {
                x.set_numbers(id(window), "_NET_WM_USER_TIME", "CARDINAL", &[time]);
            } else {
                x.remove(id(window), "_NET_WM_USER_TIME");
            }
        }
        let _ = x.c.map_window(id(window));
        if let Some(edges) = above {
            ask_for_cover(x, id(window), edges);
        }
        if first.is_none() {
            present(x, window, None);
        }
        if in_captures != InCaptures::Always && kept(|all| all.get(&id(window)).is_some_and(|kept| kept.hidden > 0)) {
            vanish(x, id(window));
        }
        x.flush();
        if with(window, |own| own.wants_draw.is_some()) == Some(true) {
            plan_draw(window);
        }
    }
    if activates {
        activate(window);
    }
}

/// A window as large as a monitor goes above the panels only as a full screen one. As a tool window it also comes without
/// the animation that other windows get, which would be in the way of a capture.
fn prepare_cover(x: &X, window: Window, area: Rect) -> Option<[u32; 4]> {
    let monitors = x.monitor_areas();
    let covered = places::covered(&monitors, area);
    // On Wayland KDE says that a full screen window can be on several monitors, and then puts it on one.
    let stretches = covered > 1 && is_wayland() && is_desktop("KDE");
    let kind = if stretches {
        "_KDE_NET_WM_WINDOW_TYPE_CRITICAL_NOTIFICATION"
    } else if covered > 0 && is_gnome(x) {
        // GNOME only gives the whole screen to normal windows.
        "_NET_WM_WINDOW_TYPE_NORMAL"
    } else {
        "_NET_WM_WINDOW_TYPE_UTILITY"
    };
    x.set_atoms(window, "_NET_WM_WINDOW_TYPE", &[kind]);
    let mut state = vec!["_NET_WM_STATE_ABOVE", "_NET_WM_STATE_SKIP_TASKBAR", "_NET_WM_STATE_SKIP_PAGER"];
    // Without this a full screen window gets one monitor, however large it was. Openbox does not know it.
    let is_known = covered < 2 || x.has(x.root, "_NET_SUPPORTED", "_NET_WM_FULLSCREEN_MONITORS");
    let edges = places::edges(&monitors, area).filter(|_| !stretches && is_known);
    if let Some(edges) = edges {
        x.set_numbers(window, "_NET_WM_FULLSCREEN_MONITORS", "CARDINAL", &edges);
        state.push("_NET_WM_STATE_FULLSCREEN");
    }
    x.set_atoms(window, "_NET_WM_STATE", &state);
    edges
}

/// Before it is shown the window manager reads the properties, and after that it wants to be asked.
fn ask_for_cover(x: &X, window: Window, edges: [u32; 4]) {
    let (above, full) = (x.atom("_NET_WM_STATE_ABOVE"), x.atom("_NET_WM_STATE_FULLSCREEN"));
    x.ask(window, "_NET_WM_STATE", [1, full, 0, 1, 0]);
    // XFCE puts it over the others that are above everything only when this comes last.
    x.ask(window, "_NET_WM_STATE", [0, above, 0, 1, 0]);
    x.ask(window, "_NET_WM_STATE", [1, above, 0, 1, 0]);
    let [top, bottom, left, right] = edges;
    x.ask(window, "_NET_WM_FULLSCREEN_MONITORS", [top, bottom, left, right, 1]);
}

/// GNOME and the desktops that use its window manager.
fn is_gnome(x: &X) -> bool {
    let manager = x.number(x.root, "_NET_SUPPORTING_WM_CHECK");
    let name = manager.and_then(|manager| x.text(manager, "_NET_WM_NAME")).unwrap_or_default().to_lowercase();
    name.contains("gnome") || name.contains("mutter")
}

/// KDE gives the mouse to the window on top, even where that one lets it through, and nobody has it any more when that one
/// goes away while a button is held.
fn keeps_windows_for_mouse(x: &X) -> bool {
    is_wayland() && is_desktop("KDE") && super::input::state(x).is_some_and(|state| state & 0x700 != 0)
}

pub fn hide(window: Handle) {
    let Some(x) = x::main() else { return };
    if with(window, |own| std::mem::replace(&mut own.is_shown, false)) != Some(true) {
        return;
    }
    kept(|all| all.get_mut(&id(window)).map(|kept| kept.is_shown = false));
    if with(window, |own| own.start.kind == Kind::Cover) == Some(true) {
        UNDER.take().into_iter().for_each(|other| come_back(x, other));
    }
    if keeps_windows_for_mouse(x) {
        const FAR: i32 = 30000;
        with(window, |own| own.is_leaving = true);
        let _ = x.c.configure_window(id(window), &ConfigureWindowAux::new().x(FAR).y(FAR));
        glib::timeout_add_local(Duration::from_millis(50), move || {
            let is_leaving = with(window, |own| own.is_leaving) == Some(true);
            if is_leaving && keeps_windows_for_mouse(x) {
                return ControlFlow::Continue;
            }
            if is_leaving {
                let place = with(window, |own| {
                    own.is_leaving = false;
                    own.area
                });
                withdraw(x, window);
                if let Some(place) = place {
                    let _ = x.c.configure_window(id(window), &ConfigureWindowAux::new().x(place.x).y(place.y));
                    x.flush();
                }
            }
            ControlFlow::Break
        });
    } else {
        withdraw(x, window);
    }
    x.flush();
}

/// Free windows are above all that the window manager has, whatever is asked for. So a pin or a preview would be over the
/// capture screen and take the mouse there. The picture on it has them already, so they are away while it is there.
fn put_under(x: &X) {
    for window in UNDER.with_borrow(Clone::clone) {
        if with(handle_of(window), |own| own.is_shown) == Some(true) {
            let _ = x.c.unmap_window(window);
        }
    }
    x.flush();
}

fn come_back(x: &X, window: Window) {
    if with(handle_of(window), |own| own.is_shown) == Some(true) {
        let _ = x.c.map_window(window);
        present(x, handle_of(window), None);
    }
}

fn withdraw(x: &X, window: Handle) {
    let _ = x.c.unmap_window(id(window));
    // As the rules for window managers want it, so one that hid it already hears of it too.
    let event = UnmapNotifyEvent { response_type: UNMAP_NOTIFY_EVENT, sequence: 0, event: x.root, window: id(window), from_configure: false };
    let _ = x.c.send_event(false, x.root, EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT, event);
}

pub fn draw(window: Handle, pixels: &[u32], size: (i32, i32), part: Rect) {
    let Some(x) = x::main() else { return };
    let all = Rect::new(0, 0, size.0, size.1);
    if all.is_empty() || pixels.len() != size.0 as usize * size.1 as usize {
        return;
    }
    let Some((before, gc, is_solid, area)) = with(window, |own| (own.picture, own.gc, !own.start.blends, own.area)) else { return };
    let (picture, part) = match before.filter(|(_, kept)| *kept == size) {
        Some((picture, _)) => (picture, part.intersect(all)),
        None => {
            let Ok(picture) = x.c.generate_id() else { return };
            let _ = x.c.create_pixmap(x.depth, picture, id(window), size.0 as u16, size.1 as u16);
            (picture, all)
        }
    };
    if !is_solid {
        cut(x, id(window), pixels, size.0);
    }
    MEMORY.with_borrow_mut(|memory| x.write(picture, gc, pixels, size.0, part, is_solid, memory));
    if before.is_none_or(|(old, _)| old != picture) {
        with(window, |own| {
            own.picture = Some((picture, size));
            own.fill = None;
            (own.area.w, own.area.h) = size;
        });
        // X shows this one by itself wherever the window gets larger, so there is no empty part for a moment.
        let _ = x.c.change_window_attributes(id(window), &ChangeWindowAttributesAux::new().background_pixmap(picture));
        if let Some((old, _)) = before {
            let _ = x.c.free_pixmap(old);
        }
        if (area.w, area.h) != size {
            resized(window, Rect { w: size.0, h: size.1, ..area });
            let _ = x.c.configure_window(id(window), &ConfigureWindowAux::new().width(size.0 as u32).height(size.1 as u32));
        }
    }
    present(x, window, Some(part));
    x.flush();
}

/// Without a compositor what is see-through would be black. So the window is only where its picture is.
fn cut(x: &X, window: Window, pixels: &[u32], width: i32) {
    let parts = (!can_blend()).then(|| places::solid_parts(pixels, width));
    let is_there = kept(|all| {
        let Some(kept) = all.get_mut(&window) else { return true };
        let is_same = kept.shape == parts;
        kept.shape.clone_from(&parts);
        !is_same && kept.hidden == 0
    });
    if is_there {
        set_shape(x, window, SK::BOUNDING, parts.as_deref());
    }
}

/// The window manager decides about shadows, and gives none to these.
pub fn add_shadow(_window: Handle) {}

pub fn set_glass(_window: Handle, _look: &oddsnap_core::look::Look, _area: Rect, _solid: &[Rect]) {}

pub fn fill(window: Handle, color: Color) {
    let Some(x) = x::main() else { return };
    let old = with(window, |own| {
        own.fill = Some(color);
        own.picture.take()
    });
    if let Some(Some((old, _))) = old {
        let _ = x.c.free_pixmap(old);
    }
    if color.a < 255 && with(window, |own| own.start.blends) == Some(true) {
        // Nothing of it is solid, so without a compositor it is not there.
        cut(x, id(window), &[0], 1);
    }
    present(x, window, None);
    x.flush();
}

/// Shows what was drawn, or the part of it.
fn present(x: &X, window: Handle, part: Option<Rect>) {
    let Some((picture, fill, gc, opacity, is_solid, area)) = with(window, |own| (own.picture, own.fill, own.gc, own.opacity, !own.start.blends, own.area)) else { return };
    let part = part.unwrap_or(Rect::new(0, 0, area.w, area.h));
    if let Some(color) = fill {
        let alpha = if is_solid { 1.0 } else { f32::from(color.a) / 255.0 } * opacity;
        let [a, r, g, b] = [255.0, f32::from(color.r), f32::from(color.g), f32::from(color.b)].map(|channel| (channel * alpha + 0.5) as u32);
        let _ = x.c.change_window_attributes(id(window), &ChangeWindowAttributesAux::new().background_pixel(a << 24 | r << 16 | g << 8 | b));
        let _ = x.c.clear_area(false, id(window), 0, 0, 0, 0);
        return;
    }
    let Some((picture, _)) = picture else { return };
    let (px, py, w, h) = (part.x as i16, part.y as i16, part.w as u16, part.h as u16);
    match x.format.filter(|_| opacity < 1.0 && x.depth == 32) {
        None => drop(x.c.copy_area(picture, id(window), gc, px, py, px, py, w, h)),
        Some(format) => drop(fade(x, picture, id(window), format, opacity, (px, py, w, h))),
    }
}

/// Not every compositor makes a window see-through when it is asked to, so its own colors get weaker.
fn fade(x: &X, from: Pixmap, to: Window, format: render::Pictformat, opacity: f32, (px, py, w, h): (i16, i16, u16, u16)) -> Result<(), x11rb::errors::ReplyOrIdError> {
    let alpha = (opacity.clamp(0.0, 1.0) * f32::from(u16::MAX)) as u16;
    let source = render::PictureWrapper::create_picture(&x.c, from, format, &Default::default())?;
    let shown = render::PictureWrapper::create_picture(&x.c, to, format, &Default::default())?;
    let level = render::PictureWrapper::create_solid_fill(&x.c, render::Color { red: 0, green: 0, blue: 0, alpha })?;
    x.c.render_composite(render::PictOp::SRC, source.picture(), level.picture(), shown.picture(), px, py, 0, 0, px, py, w, h)?;
    Ok(())
}

pub fn want_draw(window: Handle) {
    if with(window, |own| own.wants_draw.is_none().then(|| own.wants_draw = Some(None)).is_some()) == Some(true) {
        plan_draw(window);
    }
}

/// Not while the window is hidden: then `show` does this.
fn plan_draw(window: Handle) {
    let every = Duration::from_secs_f64(1.0 / f64::from(screen::refresh_rate()));
    let wait = with(window, |own| {
        let waits_already = !matches!(own.wants_draw, Some(None));
        (own.is_shown && !waits_already).then(|| own.last_draw.map_or(Duration::ZERO, |last| every.saturating_sub(last.elapsed())))
    });
    let Some(Some(wait)) = wait else { return };
    let act = move || {
        let is_shown = with(window, |own| {
            own.wants_draw = (!own.is_shown).then_some(None);
            own.last_draw = Some(Instant::now());
            own.is_shown
        });
        if is_shown == Some(true) {
            send(window, Input::Draw);
        }
        ControlFlow::Break
    };
    let source = if wait.is_zero() { glib::idle_add_local_full(DRAWS, act) } else { glib::timeout_add_local_full(wait, DRAWS, act) };
    with(window, |own| own.wants_draw = Some(Some(source)));
}

pub fn set_opacity(window: Handle, opacity: f32) {
    let Some(x) = x::main() else { return };
    let changed = with(window, |own| std::mem::replace(&mut own.opacity, opacity.clamp(0.0, 1.0)) != own.opacity);
    if changed != Some(true) {
        return;
    }
    // X would show its picture at full strength wherever something was in front of it.
    let picture = with(window, |own| own.picture.map_or(0, |(picture, _)| picture)).unwrap_or(0);
    let _ = match opacity < 1.0 || picture == 0 {
        true => x.c.change_window_attributes(id(window), &ChangeWindowAttributesAux::new().background_pixel(0)),
        false => x.c.change_window_attributes(id(window), &ChangeWindowAttributesAux::new().background_pixmap(picture)),
    };
    present(x, window, None);
    x.flush();
}

/// Remembers it for everyone who asks. Whether something changed.
fn resized(window: Handle, area: Rect) -> bool {
    kept(|all| all.get_mut(&id(window)).map(|kept| kept.area = Some(area)));
    let Some((before, is_solid)) = with(window, |own| (std::mem::replace(&mut own.area, area), !own.start.blends)) else { return false };
    if let Some(x) = x::main().filter(|_| is_solid && (before.w, before.h) != (area.w, area.h)) {
        say_solid(x, id(window), area);
    }
    before != area
}

pub fn place(window: Handle, area: Rect) {
    let Some(x) = x::main() else { return };
    let area = Rect { w: area.w.max(1), h: area.h.max(1), ..area };
    let Some((before, start)) = with(window, |own| (own.area, own.start.clone())) else { return };
    if before == area {
        return;
    }
    resized(window, area);
    if start.kind != Kind::Float {
        let _ = sizes(&start, area).set_normal_hints(&x.c, id(window));
    }
    if with(window, |own| own.is_leaving) != Some(true) {
        let to = ConfigureWindowAux::new().x(area.x).y(area.y).width(area.w as u32).height(area.h as u32);
        let _ = x.c.configure_window(id(window), &to);
    }
    if (before.w, before.h) != (area.w, area.h) {
        present(x, window, None);
        send(window, Input::Resized(area.w, area.h));
    }
    x.flush();
}

pub fn area(window: Handle) -> Rect {
    with(window, |own| own.area).unwrap_or(Rect::EMPTY)
}

/// The window manager only says it for a window. So there is one for a moment, which nobody sees.
pub fn frame(_scale: f32, can_be_sized: bool) -> [i32; 4] {
    if let Some(known) = FRAMES.with_borrow(|frames| frames.get(&can_be_sized).copied()) {
        return known;
    }
    const USUAL: [i32; 4] = [0, 37, 0, 0];
    let Some(x) = x::main() else { return USUAL };
    let size = if can_be_sized { (0, 0) } else { (400, 300) };
    let kind = Kind::Titled { title: String::new(), smallest: size, largest: size, owner: NO_WINDOW, is_on_top: false, is_tool: false };
    let start = Start { kind, area: Rect::new(0, 0, 400, 300), blends: false, is_click_through: false, in_captures: InCaptures::Always, right_to_left: false };
    let Some(window) = open(start, Rc::new(|_, _| false)) else { return USUAL };
    x.ask(id(window), "_NET_REQUEST_FRAME_EXTENTS", [0; 5]);
    let end = Instant::now() + Duration::from_millis(200);
    let mut found = None;
    while found.is_none() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(5));
        found = read_frame(x, id(window));
    }
    close(window);
    let found = found.unwrap_or(USUAL);
    FRAMES.with_borrow_mut(|frames| frames.insert(can_be_sized, found));
    found
}

/// Left, top, right, bottom.
fn read_frame(x: &X, window: Window) -> Option<[i32; 4]> {
    let [left, right, top, bottom] = x.numbers(window, "_NET_FRAME_EXTENTS")[..] else { return None };
    Some([left, top, right, bottom].map(|side| side as i32))
}

pub fn scale(_window: Handle) -> f32 {
    screen::scale()
}

pub fn activate(window: Handle) {
    let Some(x) = x::main() else { return };
    if let Some(child) = child_of(window) {
        activate(child);
        return;
    }
    if !ask_for_keys(x, window) || WANTS_KEYS.replace(window) == window {
        return;
    }
    // When a window of ours closed right before, the window manager can give the keyboard to another program after this one
    // got it. A pin closes when its picture opens in the editor, and the capture screen before the bar beside an area comes.
    // Some window managers take longer than others.
    for (n, after) in [300, 700, 1200].into_iter().enumerate() {
        glib::timeout_add_local_once(Duration::from_millis(after), move || {
            if WANTS_KEYS.get() == window {
                if n == 2 {
                    WANTS_KEYS.set(NO_WINDOW);
                }
                if FOCUS.get() != window && child_of(window).is_none() {
                    ask_for_keys(x, window);
                }
            }
        });
    }
}

/// The user does something in this window or menu now, so one that asked for the keyboard before does not ask again. A pin
/// that had just come took it from a menu that was opened after it, and the menu closed.
pub fn keep_keys_for(window: Handle) {
    if WANTS_KEYS.get() != window {
        WANTS_KEYS.set(NO_WINDOW);
    }
}

/// False when it is not shown.
fn ask_for_keys(x: &X, window: Handle) -> bool {
    let shown = with(window, |own| (own.start.kind == Kind::Float, own.is_shown));
    match shown {
        // The window manager does not give the keyboard to a free one.
        Some((true, true)) => {
            x.wait();
            let _ = x.c.set_input_focus(InputFocus::PARENT, id(window), x11rb::CURRENT_TIME);
        }
        Some((false, true)) => {
            // It was only minimized if it is not there any more.
            let _ = x.c.map_window(id(window));
            x.ask(id(window), "_NET_ACTIVE_WINDOW", [2, 0, 0, 0, 0]);
        }
        _ => return false,
    }
    x.flush();
    true
}

pub fn raise(window: Handle) {
    let Some(x) = x::main() else { return };
    let _ = x.c.configure_window(id(window), &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE));
    let was_under = UNDER.with_borrow_mut(|under| under.iter().position(|one| *one == id(window)).map(|n| under.remove(n)));
    if was_under.is_some() {
        come_back(x, id(window));
    }
    x.flush();
    let is_free = with(window, |own| own.start.kind == Kind::Float && own.is_shown) == Some(true);
    if is_free && is_gnome(x) && !RAISES.replace(true) {
        // GNOME keeps free windows in the order they appeared in, whatever they ask for. So this one appears once more.
        glib::timeout_add_local_once(Duration::ZERO, move || {
            RAISES.set(false);
            if with(window, |own| own.is_shown) == Some(true) {
                let _ = x.c.unmap_window(id(window));
                let _ = x.c.map_window(id(window));
                present(x, window, None);
                if FOCUS.get() == window {
                    activate(window);
                }
                x.flush();
            }
        });
    }
}

fn write_title(x: &X, window: Window, title: &str) {
    x.set_text(window, "_NET_WM_NAME", "UTF8_STRING", title.as_bytes());
    // Only for those that do not know the other one.
    x.set_text(window, "WM_NAME", "UTF8_STRING", title.as_bytes());
}

pub fn set_title(window: Handle, title: &str) {
    if let Some(x) = x::main().filter(|_| is_ours(id(window))) {
        write_title(x, id(window), title);
        x.flush();
    }
}

/// The window managers have no more than light and dark for a title bar.
pub fn color_title(window: Handle, _color: Color, is_dark: bool) {
    if let Some(x) = x::main().filter(|_| is_ours(id(window))) {
        x.set_text(id(window), "_GTK_THEME_VARIANT", "UTF8_STRING", if is_dark { b"dark" } else { b"light" });
        x.flush();
    }
}

pub fn set_cursor(window: Handle, cursor: Option<Cursor>) {
    if let (Some(x), Some(true)) = (x::main(), with(window, |own| std::mem::replace(&mut own.cursor, cursor) != cursor)) {
        apply_cursor(x, id(window), cursor);
        x.flush();
    }
}

fn apply_cursor(x: &X, window: Window, cursor: Option<Cursor>) {
    let known = CURSORS.with_borrow(|all| all.iter().find(|(known, _)| *known == cursor).map(|(_, made)| *made));
    let made = known.unwrap_or_else(|| {
        let made = make_cursor(x, cursor).unwrap_or(0);
        CURSORS.with_borrow_mut(|all| all.push((cursor, made)));
        made
    });
    let _ = x.c.change_window_attributes(window, &ChangeWindowAttributesAux::new().cursor(made));
}

/// The size or the theme changed.
pub fn reload_cursors() {
    let Some(x) = x::main() else { return };
    for (_, cursor) in CURSORS.take() {
        let _ = x.c.free_cursor(cursor);
    }
    let all: Vec<(Window, Option<Cursor>)> = OPEN.with_borrow(|open| open.iter().map(|(window, own)| (*window, own.cursor)).collect());
    for (window, cursor) in all {
        apply_cursor(x, window, cursor);
    }
    x.flush();
}

fn make_cursor(x: &X, cursor: Option<Cursor>) -> Option<xproto::Cursor> {
    // Every theme has some of these names.
    let names: &[&str] = match cursor {
        None => return picture_cursor(x, &[0], 1, 0),
        Some(Cursor::Turn) => {
            let size = (screen::scale() * 24.0).round().max(24.0) as i32;
            return picture_cursor(x, &turn_pixels(size), size, size / 2);
        }
        Some(Cursor::Arrow) => &["default", "left_ptr"],
        Some(Cursor::Hand) => &["pointer", "hand2"],
        Some(Cursor::Cross) => &["crosshair", "cross"],
        Some(Cursor::Text) => &["text", "xterm"],
        Some(Cursor::Move) => &["all-scroll", "fleur"],
        Some(Cursor::Sideways) => &["ew-resize", "sb_h_double_arrow"],
        Some(Cursor::UpAndDown) => &["ns-resize", "sb_v_double_arrow"],
        Some(Cursor::Falling) => &["nwse-resize", "bottom_right_corner"],
        Some(Cursor::Rising) => &["nesw-resize", "bottom_left_corner"],
    };
    let resources = super::cosmic_cursor::resources(x);
    let handle = x11rb::cursor::Handle::new(&x.c, x.screen, &resources).ok()?.reply().ok()?;
    names.iter().filter_map(|name| handle.load_cursor(&x.c, name).ok()).find(|cursor| *cursor != 0)
}

/// `pixels` are multiplied by how solid they are.
fn picture_cursor(x: &X, pixels: &[u32], size: i32, middle: i32) -> Option<xproto::Cursor> {
    let format = x.format.filter(|_| x.depth == 32)?;
    let (picture, cursor) = (x.c.generate_id().ok()?, x.c.generate_id().ok()?);
    x.c.create_pixmap(32, picture, x.root, size as u16, size as u16).ok()?;
    let gc = x.new_gc(picture);
    x.write(picture, gc, pixels, size, Rect::new(0, 0, size, size), false, &mut None);
    let source = render::PictureWrapper::create_picture(&x.c, picture, format, &Default::default()).ok()?;
    x.c.render_create_cursor(cursor, source.picture(), middle as u16, middle as u16).ok()?;
    let _ = x.c.free_gc(gc);
    let _ = x.c.free_pixmap(picture);
    Some(cursor)
}

/// An arrow that goes around, black with a white line around it.
fn turn_pixels(size: i32) -> Vec<u32> {
    let icon = size * 3 / 4;
    let mask = oddsnap_core::icons::IconCache::default().get("rotateRight", false, icon).to_vec();
    let start = (size - icon) / 2;
    let cover = |x: i32, y: i32| {
        let (x, y) = (x - start, y - start);
        if (0..icon).contains(&x) && (0..icon).contains(&y) { u32::from(mask[(y * icon + x) as usize]) } else { 0 }
    };
    let pixel = |x: i32, y: i32| {
        let near = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)));
        let alpha = near.map(|(dx, dy)| cover(x + dx, y + dy)).max().unwrap_or(0);
        (alpha << 24) | ((alpha - cover(x, y)) * 0x01_0101)
    };
    (0..size).flat_map(|y| (0..size).map(move |x| pixel(x, y))).collect()
}

pub fn set_caret(window: Handle, caret: Option<Rect>) {
    let area = with(window, |own| {
        own.caret = caret;
        own.area
    });
    if let Some(area) = area.filter(|_| FOCUS.get() == window) {
        typing::place(window, caret.map(|caret| Rect { x: caret.x + area.x, y: caret.y + area.y, ..caret }));
    }
}

pub fn take_files(window: Handle) {
    if let (Some(x), Some(())) = (x::main(), with(window, |own| own.takes_files = true)) {
        dragging::take(x, id(window));
    }
}

pub fn takes_files(window: Window) -> bool {
    with(handle_of(window), |own| own.takes_files) == Some(true) && child_of(handle_of(window)).is_none()
}

pub fn set_timer(window: Handle, which: usize, milliseconds: u32) {
    stop_timer(window, which);
    if !is_ours(id(window)) {
        return;
    }
    let source = glib::timeout_add_local_once(Duration::from_millis(milliseconds.into()), move || {
        with(window, |own| own.timers.remove(&which));
        send(window, Input::Timer(which));
    });
    with(window, |own| own.timers.insert(which, source));
}

/// A window without anything new gets no word about the pictures of the monitor, so this counts itself.
pub fn next_frame(window: Handle, which: usize) {
    set_timer(window, which, 1000 / screen::refresh_rate().max(1));
}

pub fn stop_timer(window: Handle, which: usize) {
    if let Some(Some(source)) = with(window, |own| own.timers.remove(&which)) {
        source.remove();
    }
}

/// Screen readers are not told anything yet, as in the C# app: AT-SPI wants a whole tree of objects on its own bus.
pub fn set_readable(_window: Handle, _parts: Vec<Readable>) {}

pub fn drag(window: Handle, file: &Path, picture: Option<&Image>) -> Result<bool, String> {
    let x = x::main().ok_or("There is no screen.")?;
    let done = dragging::give(x, id(window), file, picture);
    MOUSE.with_borrow_mut(|mouse| mouse.held.clear());
    send(window, Input::LostMouse);
    done
}

/// X cannot leave a window out of pictures, so they are hidden for each. Those of GTK that are open now are found here.
pub fn keep_out(keeps: bool) {
    use gtk4::prelude::*;
    KEEPS_OUT.store(keeps, std::sync::atomic::Ordering::Relaxed);
    if !gtk4::is_initialized_main_thread() {
        return;
    }
    let number = |window: &gtk4::Widget| Some(window.downcast_ref::<gtk4::Window>()?.surface()?.downcast::<gdk4_x11::X11Surface>().ok()?.xid() as Window);
    let open: Vec<Window> = gtk4::Window::list_toplevels().iter().filter_map(number).collect();
    kept(|all| {
        // Not one that is hidden right now: it is shown again after the picture.
        all.retain(|window, kept| kept.area.is_some() || kept.hidden > 0 || open.contains(window));
        for window in open {
            all.entry(window).or_insert(Kept { area: None, is_shown: true, in_captures: InCaptures::Usually, hidden: 0, shape: None });
        }
    });
}

/// Nobody sees it, but it is still there.
fn vanish(x: &X, window: Window) {
    if can_blend() {
        x.set_numbers(window, "_NET_WM_WINDOW_OPACITY", "CARDINAL", &[0]);
    } else {
        set_shape(x, window, SK::BOUNDING, Some(&[]));
    }
}

pub fn hide_from_picture() -> Vec<Handle> {
    hide_in(None)
}

/// What is on the screen there. On Wayland X does not know it.
fn seen(x: &X, place: Rect) -> Option<Vec<u32>> {
    let place = place.intersect(x.area(x.root)?);
    let can_be_read = !is_wayland() && !place.is_empty();
    can_be_read.then(|| x.read(x.root, place, &mut None))?.map(|(pixels, _)| pixels)
}

/// Only those that are in this part of the screen. From any thread.
pub fn hide_in(area: Option<Rect>) -> Vec<Handle> {
    flash::end();
    let Some(x) = x::any() else { return Vec::new() };
    let mut before = Vec::new();
    let mut is_new = false;
    let hidden = kept(|all| {
        let mut hidden = Vec::new();
        for (window, kept) in all.iter_mut() {
            // One that is closed has no place any more.
            let is_there = |place: Rect| area.is_none_or(|area| !area.intersect(place).is_empty());
            if !is_out(kept.in_captures) || !kept.is_shown {
                continue;
            }
            if let Some(place) = kept.area.or_else(|| x.area(*window)).filter(|place| is_there(*place)) {
                kept.hidden += 1;
                if kept.hidden == 1 {
                    before.extend(seen(x, place).map(|pixels| (place, pixels)));
                    vanish(x, *window);
                    is_new = true;
                }
                hidden.push(handle_of(*window));
            }
        }
        hidden
    });
    if is_new {
        x.wait();
        // What was behind them needs a moment to be drawn. X keeps the old picture until a program does that, and a busy
        // one can take longer.
        let began = Instant::now();
        std::thread::sleep(Duration::from_millis(50));
        let is_same = || before.iter().any(|(place, pixels)| seen(x, *place).as_ref() == Some(pixels));
        while began.elapsed() < Duration::from_millis(300) && is_same() {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    hidden
}

pub fn show_again(windows: &[Handle]) {
    let Some(x) = x::any() else { return };
    kept(|all| {
        for window in windows {
            let Some(kept) = all.get_mut(&id(*window)) else { continue };
            kept.hidden = kept.hidden.saturating_sub(1);
            if kept.hidden == 0 {
                // Both, because a compositor can have started or ended since then.
                x.remove(id(*window), "_NET_WM_WINDOW_OPACITY");
                set_shape(x, id(*window), SK::BOUNDING, kept.shape.as_deref());
            }
        }
    });
    x.flush();
}

pub use super::flash::flash;

/// Memory for pictures that will not be needed again soon.
pub fn give_memory_back() {
    MEMORY.set(None);
}

// What X says

/// The keyboard is another one now. Each thread has to be told.
pub fn forget_layout() {
    LAYOUT.set(None);
}

pub fn layout(x: &X) -> Rc<Layout> {
    if let Some(layout) = LAYOUT.with_borrow(Clone::clone) {
        return layout;
    }
    typing::know_older_letters();
    let layout = Rc::new(x.layouts().or_else(|| {
        let (first, last) = (x.c.setup().min_keycode, x.c.setup().max_keycode);
        let reply = x.c.get_keyboard_mapping(first, last - first + 1).ok()?.reply().ok()?;
        Some(Layout::of_two(first, reply.keysyms_per_keycode.into(), &reply.keysyms))
    }).unwrap_or_default());
    LAYOUT.set(Some(layout.clone()));
    layout
}

fn modifiers(state: u32) -> Modifiers {
    Modifiers { shift: state & 1 != 0, ctrl: state & 4 != 0, alt: state & 8 != 0 }
}

pub fn handle(event: Happened) {
    let Some(x) = x::main() else { return };
    if menu::handle(x, &event) || shortcuts::handle(x, &event) || dragging::handle(x, &event) || clipboard::handle(x, &event) {
        return;
    }
    match event {
        Happened::Expose(event) => {
            let part = Rect::new(event.x.into(), event.y.into(), event.width.into(), event.height.into());
            let is_filled = with(handle_of(event.window), |own| own.fill.is_some()) == Some(true);
            if !is_filled {
                present(x, handle_of(event.window), Some(part));
            }
        }
        Happened::ConfigureNotify(event) => moved(x, &event),
        // Not before the capture screen is there, so nobody sees them go.
        Happened::MapNotify(event) if with(handle_of(event.window), |own| own.is_shown && own.start.kind == Kind::Cover) == Some(true) => put_under(x),
        Happened::MotionNotify(event) => {
            let (at, on_screen) = (point(event.event_x, event.event_y), point(event.root_x, event.root_y));
            leave_covered(handle_of(event.event), on_screen);
            send_free(handle_of(event.event), Input::Move { at, on_screen });
        }
        Happened::EnterNotify(event) if event.mode == NotifyMode::NORMAL && event.detail != NotifyDetail::INFERIOR => {
            let (at, on_screen) = (point(event.event_x, event.event_y), point(event.root_x, event.root_y));
            leave_covered(handle_of(event.event), on_screen);
            send_free(handle_of(event.event), Input::Move { at, on_screen });
        }
        Happened::LeaveNotify(event) => left(&event),
        Happened::ButtonPress(event) => pressed(x, &event),
        Happened::ButtonRelease(event) => released(&event),
        Happened::KeyPress(event) => key_pressed(x, &event),
        Happened::KeyRelease(event) => {
            KEYS.with_borrow_mut(|held| held.remove(&event.detail));
            let layout = layout(x);
            let state = u32::from(u16::from(event.state));
            let window = handle_of(event.event);
            if with(window, |own| own.caret.is_some()) == Some(true) {
                typing::key(layout.symbol(event.detail, state), event.detail, state, true);
            }
            send(window, Input::KeyUp { code: layout.key(event.detail, state) });
        }
        Happened::FocusIn(event) => focus(x, &event, true),
        Happened::FocusOut(event) => focus(x, &event, false),
        Happened::ClientMessage(event) => message(x, &event),
        Happened::MappingNotify(event) if event.request != Mapping::POINTER => {
            forget_layout();
            shortcuts::keys_changed(x);
        }
        Happened::XkbMapNotify(_) | Happened::XkbNewKeyboardNotify(_) => {
            forget_layout();
            shortcuts::keys_changed(x);
        }
        Happened::PropertyNotify(event) if event.window == x.root => {
            if event.atom == u32::from(AtomEnum::RESOURCE_MANAGER) {
                screen::scale_changed();
            } else if event.atom == x.atom("_NET_WORKAREA") {
                screen::monitors_changed();
            }
        }
        Happened::PropertyNotify(event) if event.atom == x.atom("_NET_FRAME_EXTENTS") && is_ours(event.window) => {
            let can_be_sized = with(handle_of(event.window), |own| match &own.start.kind {
                Kind::Titled { smallest, largest, .. } => Some(smallest != largest || *smallest == (0, 0)),
                _ => None,
            });
            if let (Some(Some(can_be_sized)), Some(frame)) = (can_be_sized, read_frame(x, event.window)) {
                FRAMES.with_borrow_mut(|frames| frames.insert(can_be_sized, frame));
            }
        }
        Happened::RandrNotify(_) | Happened::RandrScreenChangeNotify(_) => screen::monitors_changed(),
        // Somebody else closed it.
        Happened::DestroyNotify(event) => close(handle_of(event.window)),
        _ => {}
    }
}

fn point(x: i16, y: i16) -> Point {
    Point { x: x.into(), y: y.into() }
}

/// Not while a window that belongs to it is open.
fn send_free(window: Handle, input: Input) {
    if child_of(window).is_none() {
        send(window, input);
    }
}

fn moved(x: &X, event: &ConfigureNotifyEvent) {
    let window = handle_of(event.window);
    let Some((before, is_free, is_leaving)) = with(window, |own| (own.area, own.start.kind == Kind::Float, own.is_leaving)) else { return };
    if is_leaving || is_free {
        return; // only this program moves it, and knows already
    }
    // Inside of a frame the place is counted from that.
    let Some(area) = x.area(event.window) else { return };
    if resized(window, area) && (before.w, before.h) != (area.w, area.h) {
        send(window, Input::Resized(area.w, area.h));
    }
}

/// COSMIC gives the pointer to a tip, although that lets it through. The tip would close, give it back and open again,
/// without an end. So the window below keeps the pointer as long as it is over both.
fn is_only_covered(window: Handle, at: Point) -> bool {
    if !is_desktop("COSMIC") || !area(window).contains(at) {
        return false;
    }
    OPEN.with_borrow(|open| open.values().any(|own| own.is_shown && own.start.is_click_through && own.start.kind == Kind::Float && own.area.contains(at)))
}

/// The pointer is over `on` now, at this place of the screen.
fn leave_covered(on: Handle, at: Point) {
    let covered = COVERED.get();
    if covered.is_null() {
        return;
    }
    if on == covered {
        COVERED.set(NO_WINDOW);
    } else if !is_only_covered(covered, at) {
        COVERED.set(NO_WINDOW);
        send_free(covered, Input::Leave);
    }
}

fn left(event: &LeaveNotifyEvent) {
    let window = handle_of(event.event);
    let is_held = MOUSE.with_borrow(|mouse| !mouse.held.is_empty() && mouse.on == event.event);
    if is_held && event.mode == NotifyMode::GRAB {
        MOUSE.with_borrow_mut(|mouse| mouse.held.clear());
        send(window, Input::LostMouse);
    }
    if event.detail != NotifyDetail::INFERIOR && (!is_held || event.mode == NotifyMode::GRAB) {
        let at = point(event.root_x, event.root_y);
        if !is_held && event.mode == NotifyMode::NORMAL && is_only_covered(window, at) {
            COVERED.set(window);
            return;
        }
        // Out of the tip, and not back into the window.
        if !area(COVERED.get()).contains(at) {
            leave_covered(window, at);
        }
        send_free(window, Input::Leave);
    }
}

fn button_of(detail: u8) -> Option<MouseButton> {
    match detail {
        1 => Some(MouseButton::Left),
        2 => Some(MouseButton::Middle),
        3 => Some(MouseButton::Right),
        _ => None,
    }
}

fn pressed(x: &X, event: &ButtonPressEvent) {
    let window = handle_of(event.event);
    if !matches!(event.detail, 4 | 5) {
        keep_keys_for(window);
    }
    if let Some(child) = child_of(window) {
        activate(child);
        return;
    }
    let (at, on_screen) = (point(event.event_x, event.event_y), point(event.root_x, event.root_y));
    if let 4 | 5 = event.detail {
        send(window, Input::Wheel { steps: if event.detail == 4 { 1 } else { -1 }, at });
        return;
    }
    let Some(button) = button_of(event.detail) else { return };
    let clicks = MOUSE.with_borrow_mut(|mouse| {
        let is_again = mouse.last.is_some_and(|(button, on, place, time)| {
            let near = (place.x - on_screen.x).abs().max((place.y - on_screen.y).abs()) <= SAME_PLACE;
            (button, on) == (event.detail, event.event) && near && event.time.wrapping_sub(time) <= TWICE
        });
        mouse.clicks = if is_again { mouse.clicks + 1 } else { 1 };
        mouse.last = Some((event.detail, event.event, on_screen, event.time));
        mouse.held.insert(event.detail);
        mouse.on = event.event;
        mouse.clicks
    });
    send(window, Input::Press { button, at, on_screen, clicks, is_pen: is_pen(x) });
}

fn released(event: &ButtonReleaseEvent) {
    let Some(button) = button_of(event.detail) else { return };
    // Nobody hears of one that was pressed elsewhere, or that was lost.
    if MOUSE.with_borrow_mut(|mouse| mouse.held.remove(&event.detail)) {
        let (at, on_screen) = (point(event.event_x, event.event_y), point(event.root_x, event.root_y));
        send(handle_of(event.event), Input::Release { button, at, on_screen });
    }
}

/// The pointer has the parts of the device that moved it last. Only pens say how hard they are pressed in this way.
fn is_pen(x: &X) -> bool {
    let devices = x.c.xinput_xi_query_device(xinput::Device::ALL).ok().and_then(|asked| asked.reply().ok()).map(|reply| reply.infos).unwrap_or_default();
    let last = devices.iter().filter(|device| device.type_ == xinput::DeviceType::MASTER_POINTER).find_map(|device| {
        device.classes.iter().find(|class| matches!(class.data, xinput::DeviceClassData::Valuator(_))).map(|class| class.sourceid)
    });
    let Some(device) = last.and_then(|last| devices.iter().find(|device| device.deviceid == last)) else { return false };
    let name = String::from_utf8_lossy(&device.name).to_lowercase();
    let pressure = x.atom("Abs Pressure");
    let is_pressed_hard = |class: &xinput::DeviceClass| matches!(&class.data, xinput::DeviceClassData::Valuator(value) if value.label == pressure);
    !["touch", "pad", "finger"].iter().any(|word| name.contains(word)) && device.classes.iter().any(is_pressed_hard)
}

fn key_pressed(x: &X, event: &KeyPressEvent) {
    let window = handle_of(event.event);
    keep_keys_for(window);
    let repeats = !KEYS.with_borrow_mut(|held| held.insert(event.detail));
    if let Some(child) = child_of(window) {
        activate(child);
        return;
    }
    let Some(is_typing) = with(window, |own| own.caret.is_some()) else { return };
    let state = u32::from(u16::from(event.state));
    let layout = layout(x);
    let symbol = layout.symbol(event.detail, state);
    // Whoever puts letters together takes some keys for itself, such as Enter.
    if is_typing && typing::key(symbol, event.detail, state, false) {
        return;
    }
    let held = modifiers(state);
    // Also without a caret: the list of emojis is searched with letters and shows none.
    if send(window, Input::Key { code: layout.key(event.detail, state), held, repeats }) || held.ctrl || held.alt {
        return;
    }
    match typing::put_together(symbol) {
        Typed::Waits => {}
        Typed::Text(text) => drop(send(window, Input::Text(text))),
        Typed::Nothing => {}
    }
}

fn focus(x: &X, event: &FocusInEvent, has: bool) {
    // While keys are grabbed for a shortcut the window still is the one in front.
    if matches!(event.mode, NotifyMode::GRAB | NotifyMode::UNGRAB) || matches!(event.detail, NotifyDetail::POINTER | NotifyDetail::INFERIOR) {
        return;
    }
    let window = handle_of(event.event);
    if !is_ours(event.event) || has == (FOCUS.get() == window) {
        return;
    }
    KEYS.with_borrow_mut(HashSet::clear);
    if has {
        let before = FOCUS.replace(window);
        if !before.is_null() {
            send(before, Input::Focus(false));
        }
        if let Some(child) = child_of(window) {
            activate(child);
        }
        let caret = with(window, |own| own.caret.map(|caret| Rect { x: caret.x + own.area.x, y: caret.y + own.area.y, ..caret })).flatten();
        typing::place(window, caret);
    } else {
        FOCUS.set(NO_WINDOW);
        typing::leave();
    }
    x.flush();
    send(window, Input::Focus(has));
}

fn message(x: &X, event: &ClientMessageEvent) {
    if event.type_ != x.atom("WM_PROTOCOLS") || event.format != 32 {
        return;
    }
    let data = event.data.as_data32();
    if data[0] == x.atom("WM_DELETE_WINDOW") {
        send_free(handle_of(event.window), Input::CloseWanted);
    } else if data[0] == x.atom("WM_TAKE_FOCUS") {
        let _ = x.c.set_input_focus(InputFocus::PARENT, event.window, data[1]);
    } else if data[0] == x.atom("_NET_WM_PING") {
        // So the desktop knows that this program still works.
        let answer = ClientMessageEvent { window: x.root, ..*event };
        let _ = x.c.send_event(false, x.root, EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT, answer);
    }
}

pub fn dropped(window: Window, files: Vec<PathBuf>) {
    send(handle_of(window), Input::Dropped(files));
}

/// Letters that something else put together for this window.
pub fn typed(window: Handle, text: String) {
    if with(window, |own| own.caret.is_some()) == Some(true) {
        send(window, Input::Text(text));
    }
}

pub fn looks_changed() {
    events::happen(Event::LooksChanged);
    send_all(&Input::LooksChanged);
}
