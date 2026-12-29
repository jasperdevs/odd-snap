//! Shortcuts that work in every program. X gives them to whoever takes them first. On Wayland the desktop has them.

use super::x::{self, X};
use super::{config_folder, is_desktop, is_from_a_build, is_wayland, kde, portal, program, programs, surface};
use crate::events::{post, Event};
use crate::plain::custom_shortcuts::{self, Shortcut, FOLDER, NAME, PLACE};
use crate::plain::keys;
use gtk4::glib::{self, SourceId};
use std::cell::RefCell;
use std::sync::{Mutex, Once, OnceLock, PoisonError};
use std::time::Duration;
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event as Happened;
use zbus::blocking::Connection;
use zbus::zvariant::OwnedObjectPath;

struct Taken {
    id: i32,
    word: &'static str,
    name: String,
    modifiers: u32,
    key: u32,
    /// On X: what was taken.
    grab: Option<Grab>,
}

/// The code of the key on the keyboard, and what is held with it.
type Grab = (u8, u16);

#[derive(Default)]
struct State {
    all: Vec<Taken>,
    listens: bool,
    soon: Option<SourceId>,
    /// Those that are held, because a held key comes again and again.
    held: Vec<u8>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

/// Caps Lock and Num Lock count as held keys too.
const LOCKS: [u16; 4] = [0, 2, 16, 18];
const COUNTS: u16 = 1 | 4 | 8 | 64;

fn to_x(modifiers: u32) -> u16 {
    [(keys::ALT, 8), (keys::CTRL, 4), (keys::SHIFT, 1), (keys::WINDOWS, 64)].into_iter().filter(|(own, _)| modifiers & own != 0).map(|(_, theirs)| theirs).sum()
}

fn grab(x: &X, modifiers: u32, key: u32) -> Option<Grab> {
    let code = surface::layout(x).code(keys::symbol(key)?)?;
    let held = to_x(modifiers);
    let take = |lock: u16| x.c.grab_key(true, x.root, ModMask::from(held | lock), code, GrabMode::ASYNC, GrabMode::ASYNC).ok();
    let asked: Vec<_> = LOCKS.into_iter().map(take).collect();
    let is_taken = asked.into_iter().all(|asked| asked.is_some_and(|asked| asked.check().is_ok()));
    if !is_taken {
        ungrab(x, (code, held));
        return None;
    }
    Some((code, held))
}

fn ungrab(x: &X, (code, held): Grab) {
    for lock in LOCKS {
        let _ = x.c.ungrab_key(code, x.root, ModMask::from(held | lock));
    }
    x.flush();
}

pub fn listen(starts: bool) {
    STATE.with_borrow_mut(|state| state.listens = starts);
}

/// The others know a shortcut only from their settings.
pub fn can_take_for_now() -> bool {
    !is_wayland() || is_desktop("KDE")
}

pub fn release(most: i32) {
    release_all(|id| id <= most);
}

pub fn release_one(id: i32) {
    release_all(|other| other == id);
}

/// OddSnap is removed. Nothing may be left that starts it.
pub fn forget() {
    if is_from_a_build() || !is_wayland() {
        return;
    }
    if is_desktop("GNOME") {
        set_gnome(&[]);
    } else if is_desktop("COSMIC") {
        set_cosmic(&[]);
    }
}

fn release_all(which: impl Fn(i32) -> bool) {
    let gone: Vec<Taken> = STATE.with_borrow_mut(|state| {
        let (gone, stay) = std::mem::take(&mut state.all).into_iter().partition(|taken| which(taken.id));
        state.all = stay;
        gone
    });
    for taken in &gone {
        if let (Some(grab), Some(x)) = (taken.grab, x::main()) {
            ungrab(x, grab);
        } else if is_wayland() && is_desktop("KDE") {
            kde::release_shortcut(taken.word);
        }
    }
    if !gone.is_empty() {
        update();
    }
}

/// The desktops have no difference between those of the user and the usual ones.
pub fn take(id: i32, word: &'static str, modifiers: u32, key: u32, name: &str) -> bool {
    let Some(x) = x::main() else { return false };
    let word = custom_shortcuts::lasting_word(word);
    let is_double = STATE.with_borrow(|state| state.all.iter().any(|taken| (taken.modifiers, taken.key) == (modifiers, key)));
    let mut taken = Taken { id, word, name: name.to_owned(), modifiers, key, grab: None };
    if is_double {
        return false;
    }
    if !is_wayland() {
        taken.grab = grab(x, modifiers, key);
        if taken.grab.is_none() {
            return false;
        }
    } else if is_desktop("KDE") && !kde::take_shortcut(word, name, modifiers, key, pressed) {
        return false;
    }
    STATE.with_borrow_mut(|state| state.all.push(taken));
    true
}

/// GNOME, COSMIC and others want to hear all of them at once, and some then ask the user. So it waits for the last change.
pub fn update() -> bool {
    if !is_wayland() || is_desktop("KDE") {
        return true;
    }
    let soon = glib::timeout_add_local_once(Duration::from_millis(500), || {
        let all = STATE.with_borrow_mut(|state| {
            state.soon = None;
            state.all.iter().map(|taken| (taken.word, taken.name.clone(), keys::trigger(taken.modifiers, taken.key))).collect()
        });
        std::thread::spawn(move || bind(all));
    });
    if let Some(before) = STATE.with_borrow_mut(|state| state.soon.replace(soon)) {
        before.remove();
    }
    true
}

/// One at a time, and not on the main thread, because the desktop may ask the user.
fn bind(all: Vec<(&'static str, String, Option<String>)>) {
    static SESSION: Mutex<Option<OwnedObjectPath>> = Mutex::new(None);
    static WATCHES: Once = Once::new();
    let mut session = SESSION.lock().unwrap_or_else(PoisonError::into_inner);
    // A copy from a build folder must not take over what belongs to the installed one.
    let set: Option<fn(&[Shortcut]) -> bool> = match () {
        _ if is_from_a_build() => None,
        _ if is_desktop("GNOME") => Some(set_gnome),
        _ if is_desktop("COSMIC") => Some(set_cosmic),
        _ => None,
    };
    if let Some(set) = set {
        if !portal::has_shortcuts() {
            let known: Vec<Shortcut> = all.iter().filter_map(|(word, name, trigger)| Some(Shortcut { word, name: name.clone(), trigger: trigger.clone()? })).collect();
            if !answer_to_name() || !set(&known) {
                super::log("shortcuts", "The settings of the desktop did not take them.");
                post(|| super::events::happen(Event::ShortcutsRefused));
            }
            return;
        }
        set(&[]); // from before the desktop was updated
    }
    WATCHES.call_once(|| {
        portal::watch_shortcuts(pressed);
    });
    if let Some(old) = session.take() {
        portal::close_session(&old);
    }
    if all.is_empty() {
        return;
    }
    let all: Vec<(String, String, Option<String>)> = all.into_iter().map(|(word, name, trigger)| (word.to_owned(), name, trigger)).collect();
    *session = portal::bind_shortcuts(&all);
    if session.is_none() {
        super::log("shortcuts", "The desktop did not take them.");
        post(|| super::events::happen(Event::ShortcutsRefused));
    }
}

fn pressed(word: &str) {
    let word = word.to_owned();
    post(move || {
        let found = STATE.with_borrow(|state| {
            let taken = state.all.iter().find(|taken| taken.word == word)?;
            let (id, modifiers, key) = (taken.id, taken.modifiers, taken.key);
            Some(if state.listens { Event::Keys(modifiers, key) } else { Event::Shortcut { id, modifiers, key } })
        });
        if let Some(event) = found {
            super::events::happen(event);
        }
    });
}

struct Presses;

#[zbus::interface(name = "com.jasperdevs.oddsnap")]
impl Presses {
    fn press(&self, word: &str) {
        pressed(word);
    }
}

/// So the commands in the settings of the desktop find the OddSnap that runs.
fn answer_to_name() -> bool {
    static ANSWERS: OnceLock<Option<Connection>> = OnceLock::new();
    let open = || {
        let bus = zbus::blocking::connection::Builder::session()?.serve_at(PLACE, Presses)?.name(NAME)?.build()?;
        zbus::Result::Ok(bus)
    };
    ANSWERS.get_or_init(|| open().inspect_err(|error| super::log("shortcuts", error)).ok()).is_some()
}

fn set_gnome(ours: &[Shortcut]) -> bool {
    const KEYS: &str = "org.gnome.settings-daemon.plugins.media-keys";
    const LIST: &str = "custom-keybindings";
    let Some(listed) = programs::ask("gsettings", &["get", KEYS, LIST]).map(|text| custom_shortcuts::gnome_list(&text)) else { return false };
    let program = program();
    for one in ours {
        let place = format!("{KEYS}.custom-keybinding:{}", custom_shortcuts::gnome_place(one.word));
        let values = [
            ("name", format!("OddSnap: {}", one.name)),
            ("command", custom_shortcuts::command(&program, one.word)),
            ("binding", custom_shortcuts::gnome_keys(&one.trigger)),
        ];
        for (name, value) in values {
            programs::ask("gsettings", &["set", &place, name, &custom_shortcuts::gnome_text(&value)]);
        }
    }
    let wanted = custom_shortcuts::gnome_with_ours(&listed, ours);
    let old = listed.iter().filter(|place| place.starts_with(&format!("{FOLDER}oddsnap-")) && !wanted.contains(place));
    for place in old {
        programs::ask("gsettings", &["reset-recursively", &format!("{KEYS}.custom-keybinding:{place}")]);
    }
    let text: Vec<String> = wanted.iter().map(|place| custom_shortcuts::gnome_text(place)).collect();
    wanted == listed || programs::ask("gsettings", &["set", KEYS, LIST, &format!("[{}]", text.join(", "))]).is_some()
}

fn set_cosmic(ours: &[Shortcut]) -> bool {
    let file = config_folder().join("cosmic/com.system76.CosmicSettings.Shortcuts/v1/custom");
    let old = std::fs::read_to_string(&file).unwrap_or_default();
    let program = program();
    let entries: Vec<String> = ours.iter().map(|one| custom_shortcuts::cosmic_entry(one, &program)).collect();
    let Some(text) = custom_shortcuts::cosmic_change(&old, &entries) else { return false };
    if text == old || old.is_empty() && ours.is_empty() {
        return true;
    }
    let write = || {
        std::fs::create_dir_all(file.parent().unwrap_or(&file))?;
        // COSMIC reads it as soon as it changes, so it changes all at once.
        let next = file.with_extension("oddsnap");
        std::fs::write(&next, text)?;
        std::fs::rename(&next, &file)
    };
    write().inspect_err(|error: &std::io::Error| super::log("shortcuts", error)).is_ok()
}

/// The keyboard has other keys now, so the codes of the shortcuts are others.
pub fn keys_changed(x: &X) {
    if is_wayland() {
        return;
    }
    STATE.with_borrow_mut(|state| {
        for old in state.all.iter().filter_map(|taken| taken.grab) {
            ungrab(x, old);
        }
        for taken in &mut state.all {
            taken.grab = grab(x, taken.modifiers, taken.key);
        }
    });
}

/// True for the keys that are taken.
pub fn handle(x: &X, event: &Happened) -> bool {
    match event {
        Happened::KeyPress(event) if event.event == x.root => {
            let held = u16::from(event.state) & COUNTS;
            let found = STATE.with_borrow_mut(|state| {
                if state.held.contains(&event.detail) {
                    return None;
                }
                state.held.push(event.detail);
                let taken = state.all.iter().find(|taken| taken.grab == Some((event.detail, held)))?;
                let (id, modifiers, key) = (taken.id, taken.modifiers, taken.key);
                Some(if state.listens { Event::Keys(modifiers, key) } else { Event::Shortcut { id, modifiers, key } })
            });
            if let Some(event) = found {
                super::events::happen(event);
            }
            true
        }
        Happened::KeyRelease(event) => {
            STATE.with_borrow_mut(|state| state.held.retain(|code| *code != event.detail));
            event.event == x.root
        }
        _ => false,
    }
}
