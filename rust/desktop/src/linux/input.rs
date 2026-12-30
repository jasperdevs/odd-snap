//! The mouse and the keyboard of the user, in every program.

use super::x::{self, X};
use super::{is_wayland, surface};
use crate::plain::keys::{self, ALT, CTRL, SHIFT, WINDOWS};
use oddsnap_core::geometry::Point;
use oddsnap_drawing::Modifiers;
use oddsnap_recording::overlay::InputOverlay;
use oddsnap_recording::{Error, Result};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use x11rb::connection::Connection;
use x11rb::protocol::xinput::{self, ConnectionExt as _};
use x11rb::protocol::xproto::*;
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::protocol::Event;

fn ask(x: &X) -> Option<QueryPointerReply> {
    x.c.query_pointer(x.root).ok()?.reply().ok()
}

/// Which modifiers and buttons are held.
pub fn state(x: &X) -> Option<u32> {
    ask(x).map(|reply| u16::from(reply.mask).into())
}

pub fn pointer() -> Point {
    x::any().and_then(ask).map_or(Point { x: 0, y: 0 }, |reply| Point { x: reply.root_x.into(), y: reply.root_y.into() })
}

pub fn move_pointer(to: Point) {
    if let Some(x) = x::any() {
        let _ = x.c.warp_pointer(x11rb::NONE, x.root, 0, 0, 0, 0, to.x as i16, to.y as i16);
        x.flush();
    }
}

pub fn is_key_down(key: u32) -> bool {
    let Some(x) = x::any() else { return false };
    let button = match key {
        1 => 0x100,
        2 => 0x400,
        4 => 0x200,
        _ => {
            let Some(held) = x.c.query_keymap().ok().and_then(|asked| asked.reply().ok()) else { return false };
            let layout = surface::layout(x);
            let is_down = |key: u32| keys::symbol(key).and_then(|symbol| layout.code(symbol)).is_some_and(|code| held.keys[usize::from(code / 8)] & 1 << (code % 8) != 0);
            return match key {
                0x10 => is_down(0xA0) || is_down(0xA1),
                0x11 => is_down(0xA2) || is_down(0xA3),
                0x12 => is_down(0xA4) || is_down(0xA5),
                _ => is_down(key),
            };
        }
    };
    state(x).is_some_and(|state| state & button != 0)
}

pub fn held() -> Modifiers {
    let state = x::any().and_then(state).unwrap_or(0);
    Modifiers { shift: state & 1 != 0, ctrl: state & 4 != 0, alt: state & 8 != 0 }
}

/// Wayland lets no program scroll another one.
pub fn can_scroll() -> bool {
    !is_wayland()
}

pub fn scroll(amount: i32) {
    static TURNED: Mutex<i32> = Mutex::new(0);
    const STEP: i32 = 120;
    let Some(x) = x::any().filter(|_| can_scroll()) else { return };
    let mut turned = TURNED.lock().unwrap_or_else(PoisonError::into_inner);
    *turned = if turned.signum() == -amount.signum() { amount } else { *turned + amount };
    let button = if amount > 0 { 4 } else { 5 };
    while turned.abs() >= STEP {
        for kind in [BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT] {
            let _ = x.c.xtest_fake_input(kind, button, x11rb::CURRENT_TIME, x11rb::NONE, 0, 0, 0);
        }
        *turned -= turned.signum() * STEP;
    }
    x.flush();
}

/// Clicks and keys of the whole desktop, on a connection of its own.
pub struct Watcher(Arc<AtomicBool>);

impl Drop for Watcher {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Watcher {
    pub fn start(overlay: Arc<InputOverlay>) -> Result<Self> {
        const NOT_POSSIBLE: &str = "The system does not let OddSnap watch clicks and keys.";
        if is_wayland() {
            return Err(Error::new(NOT_POSSIBLE));
        }
        let x = X::new().map_err(|_| Error::new(NOT_POSSIBLE))?;
        let selected = || {
            // Since 2.1 they come while a program has the mouse for itself, as each has it from a press until it is let go.
            x.c.xinput_xi_query_version(2, 1).ok()?.reply().ok()?;
            // Raw events of the root window come whichever program has them.
            let kinds = xinput::XIEventMask::RAW_KEY_PRESS | xinput::XIEventMask::RAW_BUTTON_PRESS | xinput::XIEventMask::RAW_BUTTON_RELEASE;
            let mask = xinput::EventMask { deviceid: xinput::Device::ALL_MASTER.into(), mask: vec![kinds] };
            x.c.xinput_xi_select_events(x.root, &[mask]).ok()?.check().ok()
        };
        selected().ok_or_else(|| Error::new(NOT_POSSIBLE))?;
        let ends = Arc::new(AtomicBool::new(false));
        let watcher = Self(ends.clone());
        std::thread::Builder::new().name("input".into()).spawn(move || {
            while !ends.load(Ordering::Relaxed) {
                match x.c.poll_for_event() {
                    Ok(Some(event)) => hear(&x, &overlay, &event),
                    Ok(None) => std::thread::sleep(Duration::from_millis(8)),
                    Err(_) => break,
                }
            }
        })?;
        Ok(watcher)
    }
}

fn hear(x: &X, overlay: &InputOverlay, event: &Event) {
    match event {
        // The wheel is buttons too, and the middle one is not shown.
        Event::XinputRawButtonPress(event) if matches!(event.detail, 1 | 3) => {
            let Some(at) = ask(x).map(|reply| Point { x: reply.root_x.into(), y: reply.root_y.into() }) else { return };
            // Those on the bar of the recording are not part of it.
            if !surface::has_kept_out(at) {
                overlay.click(at, event.detail == 1);
            }
        }
        Event::XinputRawButtonRelease(event) if matches!(event.detail, 1 | 3) => overlay.release(),
        Event::XinputRawKeyPress(event) => {
            let state = state(x).unwrap_or(0);
            let layout = surface::layout(x);
            let code = event.detail as u8;
            let held = [(8, ALT), (4, CTRL), (1, SHIFT), (64, WINDOWS)].into_iter().filter(|(bit, _)| state & bit != 0).map(|(_, own)| own).sum();
            overlay.press(held, layout.key(code, state), keys::typed(layout.symbol(code, state)).as_deref());
        }
        Event::MappingNotify(_) | Event::XkbMapNotify(_) | Event::XkbNewKeyboardNotify(_) => surface::forget_layout(),
        _ => {}
    }
}
