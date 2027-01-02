//! Pressing a new shortcut.

use crate::key_codes::{self, ESCAPE, TAB};
use crate::look::relabel;
use crate::window::{with, Window};
use gtk4::glib::translate::IntoGlib;
use gtk4::prelude::*;
use gtk4::{gdk, glib};
use oddsnap_pages::{words, Concern, Setting};
use serde_json::json;
use std::sync::OnceLock;

/// How modifiers are kept, as on Windows.
const ALT: u32 = 1;
const CONTROL: u32 = 2;
const SHIFT: u32 = 4;
const SUPER: u32 = 8;

static LISTENS: OnceLock<fn(bool)> = OnceLock::new();

/// `call` gets true when someone starts to choose a shortcut, so the app can hear those that the system keeps for
/// itself, and false when that is over.
pub fn when_listening(call: fn(bool)) {
    let _ = LISTENS.set(call);
}

pub fn listens(starts: bool) {
    if let Some(call) = LISTENS.get() {
        call(starts);
    }
}

/// What a key means while a shortcut is chosen.
pub enum Heard {
    /// Shift and the like: the next key decides.
    Waits,
    /// Tab goes on to the next control, as always.
    Leaves,
    Cancels,
    Keys(u32, u32),
}

fn modifiers(state: gdk::ModifierType) -> u32 {
    let all = [
        (ALT, gdk::ModifierType::ALT_MASK),
        (CONTROL, gdk::ModifierType::CONTROL_MASK),
        (SHIFT, gdk::ModifierType::SHIFT_MASK),
        (SUPER, gdk::ModifierType::SUPER_MASK),
    ];
    all.into_iter().filter(|(_, mask)| state.contains(*mask)).map(|(bit, _)| bit).sum()
}

/// What the key says without Shift, first in the layout that is on.
fn plain(events: &gtk4::EventControllerKey, place: u32) -> Vec<u32> {
    let layout = events.current_event().and_then(|event| event.downcast::<gdk::KeyEvent>().ok()).map_or(0, |event| event.layout());
    let display = events.widget().map(|widget| widget.display());
    let mut all = display.and_then(|display| display.map_keycode(place)).unwrap_or_default();
    all.retain(|(key, _)| key.level() == 0);
    all.sort_by_key(|(key, _)| key.group() != layout as i32);
    all.into_iter().map(|(_, value)| value.into_glib()).collect()
}

/// Calls `heard` for every key of a button before the button gets it. False: the button does what it always does.
pub fn listen(button: &gtk4::Button, heard: impl Fn(Heard) -> bool + 'static) {
    let events = gtk4::EventControllerKey::new();
    events.set_propagation_phase(gtk4::PropagationPhase::Capture);
    events.connect_key_pressed(move |events, value, place, state| {
        let modifiers = modifiers(state);
        let what = if key_codes::is_modifier(value.into_glib()) {
            Heard::Waits
        } else {
            match key_codes::code(value.into_glib(), &plain(events, place), place) {
                Some(TAB) if modifiers & !SHIFT == 0 => Heard::Leaves,
                Some(ESCAPE) => Heard::Cancels,
                Some(key) => Heard::Keys(modifiers, key),
                None => Heard::Waits,
            }
        };
        if heard(what) { glib::Propagation::Stop } else { glib::Propagation::Proceed }
    });
    button.add_controller(events);
}

/// Calls `stop` with the button once the user has left it. The system takes the keyboard from the window for a moment when
/// a shortcut of the app is pressed, and that can be the new one for this button, which `takes_shortcut` tells about.
pub fn when_gone(button: &gtk4::Button, stop: impl Fn(&gtk4::Button) + Clone + 'static) {
    let focus = gtk4::EventControllerFocus::new();
    focus.connect_leave(move |focus| {
        let Some(button) = focus.widget().and_downcast::<gtk4::Button>() else { return };
        let stop = stop.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(150), move || {
            let is_in_front = button.root().and_downcast::<gtk4::Window>().is_some_and(|window| window.is_active());
            if !(is_in_front && button.has_focus()) {
                stop(&button);
            }
        });
    });
    button.add_controller(focus);
}

/// For a shortcut that the app has taken from the system, so the window does not hear its keys.
pub fn takes_shortcut(modifiers: u32, key: u32) -> bool {
    let mut mine = false;
    with(|window| {
        let Some(tool) = window.hearing.borrow().as_ref().map(|hearing| hearing.tool) else { return };
        mine = true;
        window.stop_hearing();
        window.set_shortcut(tool, modifiers, key);
    });
    mine
}

pub struct Hearing {
    pub tool: &'static str,
    pub button: gtk4::Button,
}

impl Window {
    /// After a click on this button, the next keys are the shortcut of the tool.
    pub fn listen_for_shortcut(&self, button: &gtk4::Button, tool: &'static str) {
        button.connect_clicked(move |button| with(|window| window.hear(tool, button)));
        listen(button, |what| {
            let mut mine = false;
            with(|window| mine = window.heard(what));
            mine
        });
        when_gone(button, |button| {
            with(|window| {
                // Another one can wait for keys by now.
                if window.hearing.borrow().as_ref().is_some_and(|hearing| hearing.button == *button) {
                    window.stop_hearing();
                }
            });
        });
    }

    pub fn hear(&self, tool: &'static str, button: &gtk4::Button) {
        self.stop_hearing();
        relabel(button, &self.texts().translate(words::PRESS_KEYS));
        self.hearing.replace(Some(Hearing { tool, button: button.clone() }));
        listens(true);
    }

    pub fn stop_hearing(&self) {
        if let Some(Hearing { tool, button }) = self.hearing.take() {
            listens(false);
            self.show_shortcut(&button, tool, &self.texts());
        }
    }

    /// False when nobody waits for a key.
    fn heard(&self, what: Heard) -> bool {
        let Some(tool) = self.hearing.borrow().as_ref().map(|hearing| hearing.tool) else { return false };
        if matches!(what, Heard::Waits) {
            return true;
        }
        self.stop_hearing();
        match what {
            Heard::Leaves => return false,
            Heard::Keys(modifiers, key) => self.set_shortcut(tool, modifiers, key),
            Heard::Waits | Heard::Cancels => {}
        }
        true
    }

    pub fn clear_shortcut(&self, tool: &str) {
        self.change(|values| {
            values.set_shortcut(tool, 0, 0);
            true
        });
    }

    fn set_shortcut(&self, tool: &'static str, modifiers: u32, key: u32) {
        let concerns = self.values().concerns(tool, modifiers, key);
        let questions: std::result::Result<Vec<_>, _> =
            concerns.iter().map(|concern| concern.question(modifiers, key, &self.texts())).collect();
        match questions {
            Err((title, text)) => self.start.app.tell(title, text),
            Ok(questions) => self.ask(questions, false, move |window| {
                window.change(|values| {
                    for concern in &concerns {
                        if let Concern::UsedBy(other, _) = concern {
                            values.set_shortcut(other, 0, 0);
                        }
                    }
                    values.write(Setting::Shortcut(tool), json!([modifiers, key]))
                });
            }),
        }
    }
}
