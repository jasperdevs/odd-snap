//! The icon in the panel, as org.kde.StatusNotifierItem with the menu that belongs to it. GNOME needs an extension for it.

use super::bus::{self, Place};
use super::{is_desktop, portal, screen};
use crate::events::{post, Event, Mouse};
use crate::menu::Row;
use crate::plain::entries::ID;
use crate::plain::tray_menu::{self, Item};
use crate::plain::tray_picture;
use oddsnap_core::image::Image;
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;
use zbus::blocking::connection::Builder;
use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::{ObjectPath, OwnedValue, Structure, Value};
use zbus::MatchRule;

const ITEM: &str = "/StatusNotifierItem";
const MENU: &str = "/MenuBar";
const ITEM_NAME: &str = "org.kde.StatusNotifierItem";
const MENU_NAME: &str = "com.canonical.dbusmenu";
const WATCHER: &str = "org.kde.StatusNotifierWatcher";

/// Width, height, and the bytes.
type Picture = (i32, i32, Vec<u8>);
/// A picture with its name, and then the title and the text.
type Tip = (String, Vec<Picture>, String, String);

struct State {
    tip: String,
    picture: Picture,
    menu: Item,
    /// How often the menu changed.
    changes: u32,
    /// How often OddSnap gave it, also when it was the same.
    answers: u32,
}

#[derive(Default)]
struct Shared(Mutex<Option<State>>, Condvar);

impl Shared {
    fn state(&self) -> MutexGuard<'_, Option<State>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read<T: Default>(&self, read: impl FnOnce(&State) -> T) -> T {
        self.state().as_ref().map(read).unwrap_or_default()
    }

    /// Lets OddSnap fill the menu, but does not wait long for that: the panel waits too.
    fn fill(&self) {
        let before = self.read(|state| state.answers);
        happen(Event::MenuOpens);
        let is_old = |state: &mut Option<State>| state.as_ref().is_some_and(|state| state.answers == before);
        drop(self.1.wait_timeout_while(self.state(), Duration::from_millis(300), is_old));
    }
}

fn happen(event: Event) {
    // Not every event can go to another thread, but these can: they are only numbers.
    let act: Box<dyn FnOnce() + Send> = match event {
        Event::MenuOpens => Box::new(|| super::events::happen(Event::MenuOpens)),
        Event::Chosen(id) => Box::new(move || super::events::happen(Event::Chosen(id))),
        Event::Click(button) => Box::new(move || super::events::happen(Event::Click(button))),
        _ => return,
    };
    post(act);
}

struct Icon(Arc<Shared>);

#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl Icon {
    fn activate(&self, _x: i32, _y: i32) {
        happen(Event::Click(Mouse::Left));
    }

    fn secondary_activate(&self, _x: i32, _y: i32) {
        happen(Event::Click(Mouse::Middle));
    }

    fn context_menu(&self, _x: i32, _y: i32) {
        happen(Event::Click(Mouse::Right));
    }

    fn scroll(&self, _delta: i32, _orientation: &str) {}

    #[zbus(property)]
    fn category(&self) -> &str {
        "ApplicationStatus"
    }

    #[zbus(property)]
    fn id(&self) -> &str {
        ID
    }

    #[zbus(property)]
    fn title(&self) -> &str {
        "OddSnap"
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "Active"
    }

    #[zbus(property)]
    fn window_id(&self) -> i32 {
        0
    }

    #[zbus(property)]
    fn icon_name(&self) -> &str {
        ""
    }

    #[zbus(property)]
    fn icon_pixmap(&self) -> Vec<Picture> {
        self.0.read(|state| vec![state.picture.clone()])
    }

    #[zbus(property)]
    fn tool_tip(&self) -> Tip {
        (String::new(), Vec::new(), self.0.read(|state| state.tip.clone()), String::new())
    }

    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn menu(&self) -> ObjectPath<'_> {
        ObjectPath::from_static_str_unchecked(MENU)
    }
}

struct Menu(Arc<Shared>);

type Properties = HashMap<&'static str, OwnedValue>;
/// An entry with its number, its properties and the entries in it.
type Layout = (i32, Properties, Vec<OwnedValue>);

fn owned(value: impl Into<Value<'static>>) -> OwnedValue {
    // Only files can fail here.
    value.into().try_into().unwrap_or_else(|_| OwnedValue::from(0u8))
}

fn properties(item: &Item) -> Properties {
    let mut all = Properties::new();
    if item.number == 0 {
        all.insert("children-display", owned("submenu"));
        return all;
    }
    match &item.label {
        Some(label) => all.insert("label", owned(label.clone())),
        None => all.insert("type", owned("separator")),
    };
    all.insert("enabled", owned(!item.is_off));
    all.insert("visible", owned(true));
    if item.is_chosen {
        all.insert("toggle-type", owned("checkmark"));
        all.insert("toggle-state", owned(1i32));
    }
    if !item.children.is_empty() {
        all.insert("children-display", owned("submenu"));
    }
    all
}

fn layout(item: &Item, depth: i32) -> Layout {
    let inner = |child: &Item| {
        let (number, properties, children) = layout(child, depth - 1);
        owned(Structure::from((number, properties, children)))
    };
    // -1 is all of them.
    let children = if depth == 0 { Vec::new() } else { item.children.iter().map(inner).collect() };
    (item.number, properties(item), children)
}

fn direction(right_to_left: bool) -> &'static str {
    if right_to_left { "rtl" } else { "ltr" }
}

#[zbus::interface(name = "com.canonical.dbusmenu")]
impl Menu {
    fn get_layout(&self, parent: i32, depth: i32, _names: Vec<String>) -> zbus::fdo::Result<(u32, Layout)> {
        let found = self.0.read(|state| state.menu.find(parent).map(|item| (state.changes, layout(item, depth))));
        found.ok_or_else(|| zbus::fdo::Error::InvalidArgs("There is no such entry.".into()))
    }

    fn get_group_properties(&self, numbers: Vec<i32>, _names: Vec<String>) -> Vec<(i32, Properties)> {
        self.0.read(|state| numbers.iter().filter_map(|number| Some((*number, properties(state.menu.find(*number)?)))).collect())
    }

    fn get_property(&self, number: i32, name: &str) -> zbus::fdo::Result<OwnedValue> {
        let found = self.0.read(|state| state.menu.find(number).and_then(|item| properties(item).remove(name)));
        found.ok_or_else(|| zbus::fdo::Error::InvalidArgs("There is no such property.".into()))
    }

    fn event(&self, number: i32, what: &str, _data: Value<'_>, _time: u32) {
        if what == "clicked" {
            if let Some(id) = self.0.read(|state| state.menu.find(number).and_then(|item| item.id)) {
                happen(Event::Chosen(id));
            }
        }
    }

    fn event_group(&self, events: Vec<(i32, String, OwnedValue, u32)>) -> Vec<i32> {
        for (number, what, data, time) in events {
            self.event(number, &what, data.into(), time);
        }
        Vec::new()
    }

    fn about_to_show(&self, number: i32) -> bool {
        let before = self.0.read(|state| state.changes);
        if number == 0 {
            self.0.fill();
        }
        self.0.read(|state| state.changes) != before
    }

    fn about_to_show_group(&self, numbers: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        let changed = numbers.contains(&0) && self.about_to_show(0);
        (if changed { vec![0] } else { Vec::new() }, Vec::new())
    }

    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }

    /// GTK knows it too, but answers only on the main thread, and this is asked on another one.
    #[zbus(property)]
    fn text_direction(&self) -> &str {
        direction(self.0.read(|state| state.menu.is_right_to_left()))
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "normal"
    }

    #[zbus(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        Vec::new()
    }
}

pub struct Tray {
    shared: Arc<Shared>,
    /// Its icon goes with it. Made on another thread, because the panel can take long.
    bus: Arc<OnceLock<Connection>>,
}

fn logo() -> Option<&'static Image> {
    static LOGO: OnceLock<Option<Image>> = OnceLock::new();
    LOGO.get_or_init(|| oddsnap_pictures::open::read(include_bytes!("../../../../src/OddSnap/Assets/oddsnap_square.png")).ok()).as_ref()
}

fn picture(dot: bool) -> Picture {
    let Some(logo) = logo() else { return (0, 0, Vec::new()) };
    // The panel of GNOME is always dark.
    let (side, bytes) = tray_picture::draw(logo, screen::is_dark() || is_desktop("GNOME"), dot);
    (side, side, bytes)
}

impl Tray {
    pub fn new(tip: &str) -> Self {
        let state = State { tip: tip.to_owned(), picture: picture(false), menu: Item::default(), changes: 1, answers: 0 };
        Self { shared: Arc::new(Shared(Mutex::new(Some(state)), Condvar::new())), bus: Arc::default() }
    }

    pub fn add(&self) {
        let (shared, bus) = (self.shared.clone(), self.bus.clone());
        // Some panels read the menu once and never say that it opens.
        happen(Event::MenuOpens);
        std::thread::spawn(move || {
            if let Some(bus) = bus.get() {
                register(bus);
                return;
            }
            let open = || Builder::session()?.serve_at(ITEM, Icon(shared.clone()))?.serve_at(MENU, Menu(shared))?.name(format!("{ITEM_NAME}-{}-1", std::process::id()))?.build();
            match open() {
                Ok(made) => {
                    let _ = bus.set(made.clone());
                    // Waits first, so no start in between is missed.
                    let starts = starts_of_panel(&made);
                    if !register(&made) {
                        tell_if_nobody_shows_it(made.clone());
                    }
                    drop((made, bus));
                    follow(starts);
                }
                Err(error) => super::log("icon in the panel", error),
            }
        });
    }

    pub fn change(&mut self, tip: &str, dot: bool) {
        let picture = picture(dot);
        if let Some(state) = self.shared.state().as_mut() {
            state.tip = tip.to_owned();
            state.picture = picture;
        }
        self.say(ITEM, ITEM_NAME, "NewIcon", &());
        self.say(ITEM, ITEM_NAME, "NewToolTip", &());
    }

    pub fn set_menu(&self, rows: Vec<Row>) {
        let menu = tray_menu::build(&rows);
        let (changes, turned) = {
            let mut state = self.shared.state();
            if let Some(state) = state.as_mut() {
                state.answers += 1;
            }
            let Some(state) = state.as_mut().filter(|state| state.menu != menu || state.changes == 1) else {
                self.shared.1.notify_all();
                return;
            };
            let now = menu.is_right_to_left();
            let turned = (now != state.menu.is_right_to_left()).then(|| direction(now));
            state.menu = menu;
            state.changes += 1;
            (state.changes, turned)
        };
        self.shared.1.notify_all();
        if let Some(way) = turned {
            let changed = HashMap::from([("TextDirection", Value::from(way))]);
            self.say(MENU, "org.freedesktop.DBus.Properties", "PropertiesChanged", &(MENU_NAME, changed, Vec::<&str>::new()));
        }
        self.say(MENU, MENU_NAME, "LayoutUpdated", &(changes, 0i32));
    }

    fn say(&self, path: &str, interface: &str, what: &str, more: &(impl zbus::export::serde::Serialize + zbus::zvariant::DynamicType)) {
        if let Some(bus) = self.bus.get() {
            let _ = bus.emit_signal(None::<&str>, path, interface, what, more);
        }
    }

    pub fn tell(&self, title: &str, text: &str) {
        let (title, text) = (title.to_owned(), text.to_owned());
        std::thread::spawn(move || {
            if let Err(error) = portal::tell(&title, &text) {
                super::log("notification", error);
            }
        });
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        // The thread that follows the panel ends with the connection.
        *self.shared.state() = None;
        if let Some(bus) = self.bus.get() {
            let _ = bus.clone().close();
        }
    }
}

/// The panel can start after OddSnap when the user signs in, so this waits before it says anything.
fn tell_if_nobody_shows_it(bus: Connection) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(30));
        if !register(&bus) && bus.unique_name().is_some() {
            post(|| super::events::happen(Event::NoIcons));
        }
    });
}

/// False when nothing shows icons.
fn register(bus: &Connection) -> bool {
    let place = Place { service: WATCHER, path: "/StatusNotifierWatcher", interface: WATCHER };
    // Without a panel that has icons there is nobody to tell. It is told once one starts.
    bus.unique_name().is_some_and(|name| bus::ask::<()>(bus, place, "RegisterStatusNotifierItem", &(name.as_str(),)).is_ok())
}

fn starts_of_panel(bus: &Connection) -> Option<MessageIterator> {
    const DBUS: &str = "org.freedesktop.DBus";
    let rule = MatchRule::builder().msg_type(zbus::message::Type::Signal).sender(DBUS).ok()?.interface(DBUS).ok()?.member("NameOwnerChanged").ok()?.arg(0, WATCHER).ok()?.build();
    MessageIterator::for_match_rule(rule, bus, None).ok()
}

/// The panel started again, and does not know the icon any more.
fn follow(starts: Option<MessageIterator>) {
    for message in starts.into_iter().flatten().flatten() {
        let has_owner = message.body().deserialize::<(&str, &str, &str)>().is_ok_and(|(_, _, now)| !now.is_empty());
        if has_owner {
            post(|| super::events::happen(Event::IconGone));
        }
    }
}
