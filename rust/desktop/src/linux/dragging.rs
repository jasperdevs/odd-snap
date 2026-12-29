//! Files that are dragged to other programs and from them, as https://freedesktop.org/wiki/Specifications/XDND says.

use super::clipboard::{self, Reader};
use super::x::X;
use super::{events, input, surface};
use crate::events::{Handle, NO_WINDOW};
use crate::plain::uris;
use crate::surface::{InCaptures, Kind, Start};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use std::cell::RefCell;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;

const VERSION: u32 = 5;
const SELECTION: &str = "XdndSelection";
/// How far from the pointer the picture is.
const AWAY: i32 = 12;

/// What is dragged from here.
struct Given {
    source: Window,
    file: PathBuf,
    /// The window below the pointer that takes something, where the messages for it go, and how new what it knows is.
    target: Option<(Window, Window, u32)>,
    accepts: bool,
    /// It has not answered the last message about the place yet.
    is_asked: bool,
    /// Where the pointer went since then.
    moved: Option<Point>,
    /// The button is up, but the window there has not said yet whether it takes the file.
    is_let_go: bool,
    is_dropped: bool,
    is_done: Option<bool>,
    shape: Handle,
}

/// What comes from elsewhere.
struct Taken {
    source: Window,
    has_files: bool,
}

thread_local! {
    static GIVEN: RefCell<Option<Given>> = const { RefCell::new(None) };
    static TAKEN: RefCell<Option<Taken>> = const { RefCell::new(None) };
}

fn say(x: &X, to: Window, window: Window, what: &str, data: [u32; 5]) {
    let event = ClientMessageEvent::new(32, window, x.atom(what), data);
    let _ = x.c.send_event(false, to, EventMask::NO_EVENT, event);
}

pub fn take(x: &X, window: Window) {
    x.set_numbers(window, "XdndAware", "ATOM", &[VERSION]);
}

/// The window at this place that takes something. A window manager puts frames around the real ones.
fn find(x: &X, at: Point) -> Option<(Window, Window, u32)> {
    let mut window = x.root;
    loop {
        window = x.c.translate_coordinates(x.root, window, at.x as i16, at.y as i16).ok()?.reply().ok()?.child;
        if window == 0 {
            return None;
        }
        let to = x.number(window, "XdndProxy").unwrap_or(window);
        if let Some(version) = x.number(to, "XdndAware") {
            return Some((window, to, version.min(VERSION)));
        }
    }
}

pub fn give(x: &X, window: Window, file: &Path, picture: Option<&Image>) -> Result<bool, String> {
    const FAILED: &str = "The file could not be dragged.";
    let file = std::path::absolute(file).map_err(|error| error.to_string())?;
    let list = format!("{}\r\n", uris::of_path(file.as_os_str().as_bytes())).into_bytes();
    if !clipboard::offer(x, SELECTION, vec![(clipboard::FILES, list)]) {
        return Err(FAILED.into());
    }
    let shape = picture.and_then(|picture| show_shape(picture, input::pointer())).unwrap_or(NO_WINDOW);
    let given = Given { source: window, file, target: None, accepts: false, is_asked: false, moved: None, is_let_go: false, is_dropped: false, is_done: None, shape };
    GIVEN.set(Some(given));
    let mask = EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION;
    let _ = x.c.grab_pointer(false, window, mask, GrabMode::ASYNC, GrabMode::ASYNC, x11rb::NONE, x11rb::NONE, x11rb::CURRENT_TIME).map(|asked| asked.reply());
    let _ = x.c.grab_keyboard(false, window, x11rb::CURRENT_TIME, GrabMode::ASYNC, GrabMode::ASYNC).map(|asked| asked.reply());
    // The button can be up already.
    if input::state(x).is_some_and(|state| state & 0x700 == 0) {
        go(x, input::pointer());
        end(x, true);
    }
    let is_over = || GIVEN.with_borrow(|given| given.as_ref().is_none_or(|given| given.is_let_go || given.is_dropped || given.is_done.is_some()));
    events::wait_until(&is_over);
    let _ = x.c.ungrab_pointer(x11rb::CURRENT_TIME);
    let _ = x.c.ungrab_keyboard(x11rb::CURRENT_TIME);
    surface::close(shape);
    x.flush();
    // Who lets go quickly is faster than some programs.
    if !events::wait_for(Duration::from_secs(2), &|| GIVEN.with_borrow(|given| given.as_ref().is_none_or(|given| given.is_dropped || given.is_done.is_some()))) {
        end(x, false);
    }
    // Some programs never say that they are done.
    events::wait_for(Duration::from_secs(5), &|| GIVEN.with_borrow(|given| given.as_ref().is_none_or(|given| given.is_done.is_some())));
    let done = GIVEN.take().is_some_and(|given| given.is_done.unwrap_or(given.accepts));
    clipboard::take_back(x, SELECTION);
    Ok(done)
}

fn show_shape(picture: &Image, at: Point) -> Option<Handle> {
    let area = Rect::new(at.x + AWAY, at.y + AWAY, picture.width, picture.height);
    let start = Start { kind: Kind::Float, area, blends: true, is_click_through: true, in_captures: InCaptures::Usually, right_to_left: false };
    let window = surface::open(start, Rc::new(|_, _| false))?;
    // The colors have to be multiplied for the window.
    let multiplied = |pixel: &u32| {
        let alpha = pixel >> 24;
        let part = |shift: u32| (((pixel >> shift & 255) * alpha + 127) / 255) << shift;
        alpha << 24 | part(16) | part(8) | part(0)
    };
    let pixels: Vec<u32> = picture.pixels.iter().map(multiplied).collect();
    surface::draw(window, &pixels, (area.w, area.h), Rect::new(0, 0, area.w, area.h));
    surface::show(window, false);
    Some(window)
}

fn given<T>(act: impl FnOnce(&mut Given) -> T) -> Option<T> {
    GIVEN.with_borrow_mut(|given| given.as_mut().map(act))
}

fn go(x: &X, at: Point) {
    let found = find(x, at);
    let Some((source, before, shape)) = given(|given| (given.source, given.target, given.shape)) else { return };
    let size = surface::area(shape);
    surface::place(shape, Rect { x: at.x + AWAY, y: at.y + AWAY, ..size });
    if found != before {
        if let Some((window, to, _)) = before {
            say(x, to, window, "XdndLeave", [source, 0, 0, 0, 0]);
        }
        if let Some((window, to, version)) = found {
            say(x, to, window, "XdndEnter", [source, version << 24, x.atom(clipboard::FILES), 0, 0]);
        }
        given(|given| (given.target, given.accepts, given.is_asked) = (found, false, false));
    }
    let Some((window, to, _)) = found else { return };
    // The next place is only said once the last one was answered.
    let waits = given(|given| {
        let waits = std::mem::replace(&mut given.is_asked, true);
        given.moved = waits.then_some(at);
        waits
    });
    if waits == Some(false) {
        let place = (at.x as u32) << 16 | at.y as u32 & 0xFFFF;
        say(x, to, window, "XdndPosition", [source, 0, place, x11rb::CURRENT_TIME, x.atom("XdndActionCopy")]);
    }
    x.flush();
}

/// The button is up, or Esc was pressed.
fn end(x: &X, drops: bool) {
    let waits = given(|given| {
        given.is_let_go = drops && given.is_asked && given.target.is_some();
        given.is_let_go
    });
    if waits == Some(true) {
        return;
    }
    let Some((source, target, accepts)) = given(|given| (given.source, given.target, given.accepts)) else { return };
    match target {
        Some((window, to, _)) if drops && accepts => {
            say(x, to, window, "XdndDrop", [source, 0, x11rb::CURRENT_TIME, 0, 0]);
            given(|given| given.is_dropped = true);
        }
        _ => {
            if let Some((window, to, _)) = target {
                say(x, to, window, "XdndLeave", [source, 0, 0, 0, 0]);
            }
            given(|given| given.is_done = Some(false));
        }
    }
    x.flush();
}

/// True for what belongs to dragging.
pub fn handle(x: &X, event: &Event) -> bool {
    let is_giving = GIVEN.with_borrow(|given| given.as_ref().is_some_and(|given| !given.is_dropped && given.is_done.is_none()));
    match event {
        Event::MotionNotify(event) if is_giving => go(x, Point { x: event.root_x.into(), y: event.root_y.into() }),
        Event::ButtonRelease(_) if is_giving => end(x, true),
        Event::KeyPress(event) if is_giving => {
            const ESCAPE: u32 = 0x1B;
            if surface::layout(x).key(event.detail, 0) == ESCAPE {
                end(x, false);
            }
        }
        Event::ClientMessage(event) if event.format == 32 => {
            let data = event.data.as_data32();
            return match x.name_of(event.type_).as_str() {
                "XdndStatus" => {
                    let next = given(|given| {
                        given.is_asked = false;
                        given.accepts = data[1] & 1 != 0;
                        given.moved.take()
                    });
                    if let Some(Some(at)) = next.filter(|_| is_giving) {
                        go(x, at);
                    }
                    if is_giving && given(|given| given.is_let_go) == Some(true) {
                        end(x, true);
                    }
                    true
                }
                "XdndFinished" => {
                    // Before version 5 it does not say how it went.
                    given(|given| given.is_done = Some(given.target.is_none_or(|(_, _, version)| version < 5) || data[1] & 1 != 0));
                    true
                }
                "XdndEnter" => {
                    let more = if data[1] & 1 != 0 { x.numbers(data[0], "XdndTypeList") } else { data[2..].to_vec() };
                    TAKEN.set(Some(Taken { source: data[0], has_files: more.contains(&x.atom(clipboard::FILES)) }));
                    true
                }
                "XdndPosition" => {
                    let takes = surface::takes_files(event.window) && TAKEN.with_borrow(|taken| taken.as_ref().is_some_and(|taken| taken.has_files));
                    let action = if takes { x.atom("XdndActionCopy") } else { x11rb::NONE };
                    // An empty rectangle: it wants to be asked about every place.
                    say(x, data[0], data[0], "XdndStatus", [event.window, u32::from(takes) | 2, 0, 0, action]);
                    x.flush();
                    true
                }
                "XdndLeave" => {
                    TAKEN.set(None);
                    true
                }
                "XdndDrop" => {
                    drop_here(x, event.window);
                    true
                }
                _ => false,
            };
        }
        _ => return false,
    }
    true
}

fn drop_here(x: &X, window: Window) {
    let Some(taken) = TAKEN.take() else { return };
    // Its own file is here already, and asking X for it would wait for this thread.
    let own = GIVEN.with_borrow(|given| given.as_ref().filter(|given| given.source == taken.source).map(|given| vec![given.file.clone()]));
    let files = match own {
        _ if !taken.has_files || !surface::takes_files(window) => Vec::new(),
        Some(own) => own,
        None => Reader::new(SELECTION).and_then(|reader| reader.read(clipboard::FILES)).map(|list| clipboard::to_files(&list)).unwrap_or_default(),
    };
    let takes = !files.is_empty();
    say(x, taken.source, taken.source, "XdndFinished", [window, takes.into(), if takes { x.atom("XdndActionCopy") } else { 0 }, 0, 0]);
    x.flush();
    if takes {
        surface::dropped(window, files);
    }
}
