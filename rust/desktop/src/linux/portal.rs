//! The portals: what a Wayland desktop lets programs do, after it asked the user.

use super::bus::{self, ask, wait_for_user, Place};
use crate::plain::gstreamer::Shared;
use crate::plain::uris;
use oddsnap_core::geometry::Point;
use std::collections::HashMap;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::{ObjectPath, OwnedFd, OwnedObjectPath, OwnedValue, Value};
use zbus::MatchRule;

pub const SERVICE: &str = "org.freedesktop.portal.Desktop";
pub const ROOT: &str = "/org/freedesktop/portal/desktop";
const SETTINGS: &str = "org.freedesktop.portal.Settings";
const MINUTE: Duration = Duration::from_secs(60);

pub type Options<'a> = HashMap<&'a str, Value<'a>>;
pub type Results = HashMap<String, OwnedValue>;

pub fn at(interface: &str) -> Place<'_> {
    Place { service: SERVICE, path: ROOT, interface }
}

/// None when the desktop does not know this setting.
pub fn setting(group: &str, name: &str) -> Option<OwnedValue> {
    let value: OwnedValue = ask(bus::session()?, at(SETTINGS), "Read", &(group, name)).ok()?;
    // An old mistake that has to stay: it is in one more box than it should be.
    match &*value {
        Value::Value(inner) => inner.try_to_owned().ok(),
        _ => Some(value),
    }
}

/// Tells about each change, on a thread of its own.
pub fn watch_settings(changed: impl Fn(&str, &str) + Send + 'static) -> Option<()> {
    let bus = bus::session()?;
    let rule = MatchRule::builder().msg_type(zbus::message::Type::Signal).path(ROOT).ok()?.interface(SETTINGS).ok()?.member("SettingChanged").ok()?.build();
    let messages = MessageIterator::for_match_rule(rule, bus, None).ok()?;
    std::thread::spawn(move || {
        for message in messages.flatten() {
            if let Ok((group, name, _)) = message.body().deserialize::<(&str, &str, Value)>() {
                changed(group, name);
            }
        }
    });
    Some(())
}

fn next_token() -> String {
    static LAST: AtomicU32 = AtomicU32::new(0);
    format!("oddsnap{}", LAST.fetch_add(1, Ordering::Relaxed) + 1)
}

/// Asks for something that the user may have to answer, and waits for that. None when the answer was no.
fn request<'a>(bus: &Connection, mut options: Options<'a>, act: impl FnOnce(&Options<'a>) -> zbus::Result<()>) -> Option<Results> {
    let token = next_token();
    let own = bus.unique_name()?.trim_start_matches(':').replace('.', "_");
    let path = format!("{ROOT}/request/{own}/{token}");
    options.insert("handle_token", token.into());
    let rule = MatchRule::builder().msg_type(zbus::message::Type::Signal).path(path).ok()?.interface("org.freedesktop.portal.Request").ok()?.member("Response").ok()?.build();
    // Before asking, because the answer can be there right away.
    let mut answers = MessageIterator::for_match_rule(rule, bus, None).ok()?;
    act(&options).inspect_err(|error| super::log("portal", error)).ok()?;
    let Some(answer) = answers.next() else {
        super::log("portal", "It never answered.");
        return None;
    };
    let read = answer.and_then(|answer| answer.body().deserialize::<(u32, Results)>());
    let (code, results) = read.inspect_err(|error| super::log("portal", error)).ok()?;
    if code != 0 {
        super::log("portal", if code == 1 { "The user said no." } else { "It did not work." });
    }
    (code == 0).then_some(results)
}

/// Whether GNOME asked already, and the user said something.
pub fn has_answer_for_screenshots() -> bool {
    const STORE: &str = "org.freedesktop.impl.portal.PermissionStore";
    let place = Place { service: STORE, path: "/org/freedesktop/impl/portal/PermissionStore", interface: STORE };
    let Some(bus) = bus::session() else { return false };
    let found: zbus::Result<(HashMap<String, Vec<String>>, OwnedValue)> = ask(bus, place, "Lookup", &("screenshot", "screenshot"));
    found.is_ok_and(|(programs, _)| programs.get(crate::plain::entries::ID).is_some_and(|said| matches!(said.first().map(String::as_str), Some("yes" | "no"))))
}

/// A picture of all monitors, in a file that whoever asked deletes.
pub fn take_screenshot() -> Option<PathBuf> {
    wait_for_user(MINUTE, || {
        let bus = bus::session()?;
        let results = request(bus, Options::from([("interactive", false.into())]), |options| ask(bus, at("org.freedesktop.portal.Screenshot"), "Screenshot", &("", options)).map(|_: OwnedObjectPath| ()))?;
        let uri: &str = results.get("uri")?.downcast_ref().ok()?;
        Some(PathBuf::from(std::ffi::OsString::from_vec(uris::path(uri)?)))
    })
}

fn open_session(bus: &Connection, interface: &'static str) -> Option<OwnedObjectPath> {
    let options = Options::from([("session_handle_token", next_token().into())]);
    let results = request(bus, options, |options| ask(bus, at(interface), "CreateSession", &(options,)).map(|_: OwnedObjectPath| ()))?;
    let session = results.get("session_handle")?;
    let path = session.downcast_ref::<&str>().map(str::to_owned).or_else(|_| session.downcast_ref::<ObjectPath>().map(|path| path.to_string())).ok()?;
    OwnedObjectPath::try_from(path).ok()
}

pub fn close_session(session: &OwnedObjectPath) {
    if let Some(bus) = bus::session() {
        let _ = bus.call_method(Some(SERVICE), session, Some("org.freedesktop.portal.Session"), "Close", &());
    }
}

/// The monitors that the user shares, until it is dropped.
pub struct Screencast {
    /// The connection to PipeWire.
    pub remote: OwnedFd,
    pub monitors: Vec<Shared>,
    session: OwnedObjectPath,
}

impl Drop for Screencast {
    fn drop(&mut self) {
        close_session(&self.session);
    }
}

/// `permission` is what came back the last time, so the user is not asked again. The next one comes too.
pub fn open_screencast(pointer: bool, permission: Option<String>) -> Option<(Screencast, Option<String>)> {
    const CAST: &str = "org.freedesktop.portal.ScreenCast";
    wait_for_user(MINUTE * 2, move || {
        let bus = bus::session()?;
        let Some(session) = open_session(bus, CAST) else {
            super::log("portal", "It opened no session.");
            return None;
        };
        let share = || {
            let mut options = Options::from([("types", 1u32.into()), ("multiple", true.into()), ("cursor_mode", if pointer { 2u32 } else { 1 }.into()), ("persist_mode", 2u32.into())]);
            if let Some(permission) = &permission {
                options.insert("restore_token", permission.as_str().into());
            }
            request(bus, options, |options| ask(bus, at(CAST), "SelectSources", &(&session, options)).map(|_: OwnedObjectPath| ()))?;
            let started = request(bus, Options::new(), |options| ask(bus, at(CAST), "Start", &(&session, "", options)).map(|_: OwnedObjectPath| ()))?;
            let streams = started.get("streams").and_then(|streams| streams.try_clone().ok()?.try_into().ok());
            let streams: Vec<(u32, HashMap<String, OwnedValue>)> = streams.unwrap_or_default();
            let pair = |about: &HashMap<String, OwnedValue>, name| about.get(name).and_then(|value| <(i32, i32)>::try_from(value.try_clone().ok()?).ok()).unwrap_or((0, 0));
            let shared = |(node, about): &(u32, HashMap<String, OwnedValue>)| {
                let (x, y) = pair(about, "position");
                Shared { node: *node, position: Point { x, y }, size: pair(about, "size") }
            };
            let monitors: Vec<Shared> = streams.iter().map(shared).collect();
            if monitors.is_empty() {
                super::log("portal", "It shares no monitor.");
                return None;
            }
            let remote: OwnedFd = ask(bus, at(CAST), "OpenPipeWireRemote", &(&session, Options::new())).inspect_err(|error| super::log("portal", error)).ok()?;
            let next = started.get("restore_token").and_then(|token| token.downcast_ref::<&str>().ok()).map(str::to_owned);
            Some((remote, monitors, next))
        };
        match share() {
            Some((remote, monitors, next)) => Some((Screencast { remote, monitors, session }, next)),
            None => {
                close_session(&session);
                None
            }
        }
    })
}

const SHORTCUTS: &str = "org.freedesktop.portal.GlobalShortcuts";

pub fn has_shortcuts() -> bool {
    let place = at("org.freedesktop.DBus.Properties");
    bus::session().is_some_and(|bus| ask::<OwnedValue>(bus, place, "Get", &(SHORTCUTS, "version")).is_ok())
}

/// Tells the word of each shortcut that is pressed.
pub fn watch_shortcuts(pressed: impl Fn(&str) + Send + 'static) -> Option<()> {
    let bus = bus::session()?;
    let rule = MatchRule::builder().msg_type(zbus::message::Type::Signal).path(ROOT).ok()?.interface(SHORTCUTS).ok()?.member("Activated").ok()?.build();
    let messages = MessageIterator::for_match_rule(rule, bus, None).ok()?;
    std::thread::spawn(move || {
        for message in messages.flatten() {
            if let Ok((_, word, _, _)) = message.body().deserialize::<(ObjectPath, &str, u64, HashMap<&str, Value>)>() {
                pressed(word);
            }
        }
    });
    Some(())
}

/// Word, what it does, and the keys. Waits for the user, so not on the main thread. The session is what keeps them.
pub fn bind_shortcuts(all: &[(String, String, Option<String>)]) -> Option<OwnedObjectPath> {
    let bus = bus::session()?;
    let session = open_session(bus, SHORTCUTS)?;
    let one = |(word, name, trigger): &(String, String, Option<String>)| {
        let mut about: HashMap<&str, Value> = HashMap::from([("description", name.clone().into())]);
        if let Some(trigger) = trigger {
            about.insert("preferred_trigger", trigger.clone().into());
        }
        (word.clone(), about)
    };
    let list: Vec<(String, HashMap<&str, Value>)> = all.iter().map(one).collect();
    let bound = request(bus, Options::new(), |options| ask(bus, at(SHORTCUTS), "BindShortcuts", &(&session, &list, "", options)).map(|_: OwnedObjectPath| ()));
    if bound.is_none() {
        close_session(&session);
        return None;
    }
    Some(session)
}

/// A window of the desktop to choose files in. The outer None: there is no such window here. The inner one: the user chose
/// nothing.
pub fn choose_files(method: &'static str, parent: String, title: String, options: HashMap<&'static str, OwnedValue>) -> Option<Option<PathBuf>> {
    const FILES: &str = "org.freedesktop.portal.FileChooser";
    let day = MINUTE * 60 * 24;
    wait_for_user(day, move || {
        let bus = bus::session()?;
        let version: zbus::Result<OwnedValue> = ask(bus, at("org.freedesktop.DBus.Properties"), "Get", &(FILES, "version"));
        version.ok()?;
        let options: Options = options.into_iter().map(|(name, value)| (name, value.into())).collect();
        let asked = std::cell::Cell::new(false);
        let results = request(bus, options, |options| {
            let done = ask(bus, at(FILES), method, &(parent, title, options)).map(|_: OwnedObjectPath| ());
            asked.set(done.is_ok());
            done
        });
        if !asked.get() {
            return None;
        }
        let first = results.and_then(|mut results| {
            let files: Vec<String> = results.remove("uris")?.try_into().ok()?;
            Some(PathBuf::from(std::ffi::OsString::from_vec(uris::path(files.first()?)?)))
        });
        Some(first)
    })
}

/// The desktop asks which program should open it.
pub fn open_with(file: &std::path::Path) -> Result<bool, String> {
    const NO: &str = "The system has no window to choose a program.";
    let file = std::fs::File::open(file).map_err(|error| error.to_string())?;
    let bus = bus::session().ok_or(NO)?;
    let options = Options::from([("ask", true.into()), ("handle_token", next_token().into())]);
    // The answer only comes once the user chose one, and nobody waits for it.
    let asked: zbus::Result<OwnedObjectPath> = ask(bus, at("org.freedesktop.portal.OpenURI"), "OpenFile", &("", zbus::zvariant::Fd::from(&file), options));
    asked.map(|_| true).map_err(|error| format!("{NO} {error}"))
}

/// Silent, and not kept in the list of the desktop.
pub fn tell(title: &str, text: &str) -> zbus::Result<()> {
    const NAME: &str = "org.freedesktop.Notifications";
    let Some(bus) = bus::session() else { return Ok(()) };
    let place = Place { service: NAME, path: "/org/freedesktop/Notifications", interface: NAME };
    // It may contain markup there.
    let text = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;");
    let id = crate::plain::entries::ID;
    let hints = Options::from([("suppress-sound", true.into()), ("desktop-entry", id.into()), ("transient", true.into())]);
    ask(bus, place, "Notify", &("OddSnap", 0u32, id, title, text, [""; 0].as_slice(), hints, -1i32)).map(|_: u32| ())
}

/// Not every file manager can select a file for others.
pub fn show_in_folder(path: &std::path::Path) -> bool {
    const NAME: &str = "org.freedesktop.FileManager1";
    let place = Place { service: NAME, path: "/org/freedesktop/FileManager1", interface: NAME };
    let uri = uris::of_path(path.as_os_str().as_encoded_bytes());
    bus::session().is_some_and(|bus| ask::<()>(bus, place, "ShowItems", &([uri].as_slice(), "")).is_ok())
}

/// The screen stays on until this is dropped.
pub struct Awake(Option<u32>);

const SAVER: Place = Place { service: "org.freedesktop.ScreenSaver", path: "/org/freedesktop/ScreenSaver", interface: "org.freedesktop.ScreenSaver" };

pub fn keep_awake(why: &str) -> Awake {
    Awake(bus::session().and_then(|bus| ask(bus, SAVER, "Inhibit", &("OddSnap", why)).ok()))
}

impl Drop for Awake {
    fn drop(&mut self) {
        if let (Some(cookie), Some(bus)) = (self.0, bus::session()) {
            let _ = ask::<()>(bus, SAVER, "UnInhibit", &(cookie,));
        }
    }
}
