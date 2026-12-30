//! Shows the menus that `drawn_menu` thinks up, each level in a window.

use super::x::{self, X};
use super::{events, screen, surface};
use crate::drawn_menu::{DrawnMenu, End};
use crate::events::{Handle, NO_WINDOW};
use crate::menu::{Corner, Row};
use crate::surface::{InCaptures, Kind, Start};
use gtk4::glib::{self, SourceId};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::icons::IconCache;
use oddsnap_core::look::Look;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;

/// How long the pointer stays on a group before it opens.
const PATIENCE: Duration = Duration::from_millis(180);

struct Open {
    menu: DrawnMenu,
    windows: Vec<Handle>,
    end: Rc<Cell<Option<End>>>,
    waits: Option<SourceId>,
    is_round: bool,
}

#[derive(Default)]
struct Tools {
    fonts: super::letters::SystemFonts,
    icons: IconCache,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
    static TOOLS: RefCell<Tools> = RefCell::default();
}

pub fn show(_owner: Handle, rows: &[Row], at: Point, corner: Corner, right_to_left: bool, look: &Look) -> Option<usize> {
    let x = x::main()?;
    close_all();
    surface::keep_keys_for(NO_WINDOW);
    let monitors = screen::monitors();
    let room = monitors.iter().find(|monitor| monitor.area.contains(at)).or(monitors.first())?.area;
    let menu = TOOLS.with_borrow_mut(|tools| DrawnMenu::new(rows, at, corner, right_to_left, &look.of_gnome_menu(), room, &mut tools.fonts));
    let end = Rc::new(Cell::new(None));
    OPEN.set(Some(Open { menu, windows: Vec::new(), end: end.clone(), waits: None, is_round: surface::can_blend() }));
    refresh();
    let first = OPEN.with_borrow(|open| open.as_ref().and_then(|open| open.windows.first().copied()))?;
    let window = first.0 as Window;
    let before = x.c.get_input_focus().ok().and_then(|asked| asked.reply().ok()).map(|reply| reply.focus);
    let had_none = surface::focused().is_null();
    if had_none {
        // On Wayland a click into another program only shows as that the keyboard goes away.
        surface::activate(first);
    }
    // All of the mouse and the keyboard comes here, so a click elsewhere closes the menu and does nothing else.
    let mask = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION;
    // The program that was clicked can still have the mouse for a moment.
    for _ in 0..20 {
        let asked = x.c.grab_pointer(false, window, mask, GrabMode::ASYNC, GrabMode::ASYNC, x11rb::NONE, x11rb::NONE, x11rb::CURRENT_TIME);
        match asked.ok().and_then(|asked| asked.reply().ok()) {
            Some(reply) if reply.status != GrabStatus::SUCCESS => std::thread::sleep(std::time::Duration::from_millis(10)),
            _ => break,
        }
    }
    let _ = x.c.grab_keyboard(false, window, x11rb::CURRENT_TIME, GrabMode::ASYNC, GrabMode::ASYNC).map(|asked| asked.reply());
    events::wait_until(&|| end.get().is_some());
    let _ = x.c.ungrab_pointer(x11rb::CURRENT_TIME);
    let _ = x.c.ungrab_keyboard(x11rb::CURRENT_TIME);
    // Another menu can be open by now.
    let is_ours = OPEN.with_borrow(|open| open.as_ref().is_some_and(|open| Rc::ptr_eq(&open.end, &end)));
    if is_ours {
        close_all();
    }
    if let Some(before) = before.filter(|before| had_none && *before > 1) {
        let _ = x.c.set_input_focus(InputFocus::PARENT, before, x11rb::CURRENT_TIME);
    }
    x.flush();
    match end.get() {
        Some(End::Chosen(id)) => Some(id),
        _ => None,
    }
}

/// What happened first counts.
fn finish(end: End) {
    OPEN.with_borrow(|open| {
        if let Some(open) = open {
            open.end.set(open.end.get().or(Some(end)));
        }
    });
}

pub fn close() {
    finish(End::Closed);
}

fn close_all() {
    close();
    let Some(open) = OPEN.take() else { return };
    if let Some(waits) = open.waits {
        waits.remove();
    }
    for window in open.windows.into_iter().rev() {
        surface::close(window);
    }
}

fn start(area: Rect) -> Start {
    Start { kind: Kind::Float, area, blends: true, is_click_through: false, in_captures: InCaptures::Usually, right_to_left: false }
}

/// Makes the windows fit to the levels, and draws what changed.
fn refresh() {
    OPEN.with_borrow_mut(|open| {
        let Some(open) = open else { return };
        let areas = open.menu.areas();
        while open.windows.len() > areas.len() {
            if let Some(window) = open.windows.pop() {
                surface::close(window);
            }
        }
        for (level, area) in areas.into_iter().enumerate() {
            let is_new = level >= open.windows.len();
            if is_new {
                let Some(window) = surface::open(start(area), Rc::new(|_, _| false)) else { return };
                open.windows.push(window);
            }
            let window = open.windows[level];
            surface::place(window, area);
            if open.menu.take_changed(level) || is_new {
                let pixels = TOOLS.with_borrow_mut(|tools| open.menu.draw(level, open.is_round, &mut tools.fonts, &mut tools.icons));
                surface::draw(window, &pixels, (area.w, area.h), Rect::new(0, 0, area.w, area.h));
            }
            if is_new {
                surface::show(window, false);
            }
        }
        if let Some(waits) = open.waits.take() {
            waits.remove();
        }
        if open.menu.waits() {
            open.waits = Some(glib::timeout_add_local_once(PATIENCE, || {
                OPEN.with_borrow_mut(|open| {
                    if let Some(open) = open {
                        open.waits = None;
                        TOOLS.with_borrow_mut(|tools| open.menu.follow(&mut tools.fonts));
                    }
                });
                refresh();
            }));
        }
    });
}

/// True for what only the menu should hear.
pub fn handle(x: &X, event: &Event) -> bool {
    let is_open = OPEN.with_borrow(|open| open.as_ref().is_some_and(|open| open.end.get().is_none()));
    if !is_open {
        return false;
    }
    let point = |x: i16, y: i16| Point { x: x.into(), y: y.into() };
    let act = |act: &mut dyn FnMut(&mut DrawnMenu, &mut super::letters::SystemFonts) -> Option<End>| {
        let end = OPEN.with_borrow_mut(|open| open.as_mut().and_then(|open| TOOLS.with_borrow_mut(|tools| act(&mut open.menu, &mut tools.fonts))));
        match end {
            Some(end) => finish(end),
            None => refresh(),
        }
        true
    };
    match event {
        Event::MotionNotify(event) => act(&mut |menu, _| {
            menu.moved(point(event.root_x, event.root_y));
            None
        }),
        Event::ButtonPress(event) => act(&mut |menu, _| {
            let at = point(event.root_x, event.root_y);
            match event.detail {
                4 | 5 => {
                    menu.wheel(if event.detail == 4 { 1 } else { -1 }, at);
                    None
                }
                1..=3 => menu.pressed(at),
                _ => None,
            }
        }),
        Event::ButtonRelease(event) => act(&mut |menu, fonts| if event.detail <= 3 { menu.released(point(event.root_x, event.root_y), fonts) } else { None }),
        Event::KeyPress(event) if event.event != x.root => {
            let state = u16::from(event.state).into();
            let code = surface::layout(x).key(event.detail, state);
            act(&mut |menu, fonts| menu.key(code, fonts))
        }
        // Somebody clicked into another program.
        Event::FocusOut(event) => {
            let is_real = matches!(event.mode, NotifyMode::NORMAL | NotifyMode::WHILE_GRABBED) && !matches!(event.detail, NotifyDetail::POINTER | NotifyDetail::INFERIOR);
            if is_real && surface::is_ours(event.event) {
                close();
            }
            false
        }
        _ => false,
    }
}
