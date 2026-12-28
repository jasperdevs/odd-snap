//! What only KDE has: pictures of the screen without a question, and shortcuts with the keys that were chosen here.

use super::bus::{self, ask, Place};
use super::{data_home, is_desktop, is_from_a_build, is_wayland, programs, x};
use crate::plain::{entries, kde_picture, keys, places};
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;
use oddsnap_core::look::Color;
use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;
use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::{Fd, OwnedValue, Value};
use zbus::MatchRule;

const PICTURES: &str = "org.kde.KWin.ScreenShot2";

/// Ahead of the first picture, because KDE takes a moment to notice what programs there are.
pub fn prepare_pictures() {
    let Ok(program) = std::env::current_exe() else { return };
    if !gives_pictures() || is_from_a_build() {
        return;
    }
    let folder = data_home().join("applications");
    let (path, text) = (folder.join(format!("{}.pictures.desktop", entries::ID)), entries::for_kde_pictures(&program.to_string_lossy(), PICTURES));
    if std::fs::read_to_string(&path).is_ok_and(|old| old == text) {
        return;
    }
    if let Err(error) = std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&path, text)) {
        super::log("pictures of KDE", error);
        return;
    }
    // KDE keeps a list of all entries, which does not always notice a new one by itself. Otherwise it does when the user
    // signs in the next time.
    let version = std::env::var("KDE_SESSION_VERSION").ok().filter(|version| !version.is_empty()).unwrap_or("6".into());
    programs::start(&format!("kbuildsycoca{version}"), &[]);
}

pub fn gives_pictures() -> bool {
    is_wayland() && is_desktop("KDE")
}

/// The portal of KDE always draws the pointer, and goes through a file. None when KDE cannot do it or does not let OddSnap.
pub fn picture(area: Rect, pointer: bool) -> Option<Image> {
    let (bus, x) = (bus::session()?, x::any()?);
    let mut pixels = vec![0xFF00_0000; area.w as usize * area.h as usize];
    for monitor in x.monitors() {
        let place = Rect::new(monitor.x.into(), monitor.y.into(), monitor.width.into(), monitor.height.into());
        if area.intersect(place).is_empty() {
            continue;
        }
        let shown = monitor_picture(bus, &x.name_of(monitor.name), pointer)?;
        // With scaling, it can have more or fewer pixels than what the windows of X count in.
        let shown = if (shown.width, shown.height) == (place.w, place.h) { shown } else { shown.scaled(place.w, place.h, Color::rgb(0, 0, 0)) };
        places::put(&mut pixels, area, &shown.pixels, place);
    }
    Some(Image { pixels, width: area.w, height: area.h })
}

fn monitor_picture(bus: &Connection, monitor: &str, pointer: bool) -> Option<Image> {
    let (mut from, to) = std::io::pipe().ok()?;
    let place = Place { service: "org.kde.KWin", path: "/org/kde/KWin/ScreenShot2", interface: PICTURES };
    let options: HashMap<&str, Value> = HashMap::from([("include-cursor", pointer.into()), ("native-resolution", true.into()), ("hide-caller-windows", false.into())]);
    let about: HashMap<String, OwnedValue> = ask(bus, place, "CaptureScreen", &(monitor, options, Fd::from(&to))).inspect_err(|error| super::log("pictures of KDE", error)).ok()?;
    // KDE closes the end that it got when everything is written.
    drop(to);
    let number = |name: &str| about.get(name).and_then(|value| value.downcast_ref::<u32>().ok());
    let (width, height, stride, format) = (number("width")?, number("height")?, number("stride")?, number("format")?);
    let (send, read) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::with_capacity(stride as usize * height as usize);
        let _ = send.send(from.read_to_end(&mut bytes).map(|_| bytes));
    });
    // It must not wait forever for a desktop that has a problem.
    let bytes = read.recv_timeout(std::time::Duration::from_secs(3)).inspect_err(|error| super::log("pictures of KDE", error)).ok()?.ok()?;
    kde_picture::read(&bytes, width, height, stride, format)
}

const SHORTCUTS: Place = Place { service: "org.kde.kglobalaccel", path: "/kglobalaccel", interface: "org.kde.KGlobalAccel" };
const PROGRAM: &str = "oddsnap";

/// The way the programs of KDE do it: listed in its settings, and with the keys chosen here. The portal would open those
/// settings with every start. False when something else has these keys.
pub fn take_shortcut(word: &str, name: &str, modifiers: u32, key: u32, pressed: fn(&str)) -> bool {
    let (Some(bus), Some(keys)) = (bus::session(), keys::qt(modifiers, key)) else { return false };
    let action = &[PROGRAM, word, "OddSnap", name][..];
    if ask::<()>(bus, SHORTCUTS, "doRegister", &(action,)).is_err() {
        return false;
    }
    const IS_PRESENT: u32 = 2;
    const NOT_THE_OLD_ONE: u32 = 4;
    // Up to four keys after each other. We only have one.
    let keys_after = [keys, 0, 0, 0];
    let wanted = [(keys_after.as_slice(),)];
    let given: zbus::Result<Vec<(Vec<i32>,)>> = ask(bus, SHORTCUTS, "setShortcutKeys", &(action, wanted.as_slice(), IS_PRESENT | NOT_THE_OLD_ONE));
    if !given.is_ok_and(|given| given.iter().any(|(keys_given,)| keys_given.first() == Some(&keys))) {
        release_shortcut(word);
        return false;
    }
    static WATCHES: OnceLock<Option<()>> = OnceLock::new();
    WATCHES.get_or_init(|| watch(bus, pressed));
    true
}

pub fn release_shortcut(word: &str) {
    if let Some(bus) = bus::session() {
        let _ = ask::<bool>(bus, SHORTCUTS, "unregister", &(PROGRAM, word));
    }
}

fn watch(bus: &Connection, pressed: fn(&str)) -> Option<()> {
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .path(format!("/component/{PROGRAM}"))
        .ok()?
        .interface("org.kde.kglobalaccel.Component")
        .ok()?
        .member("globalShortcutPressed")
        .ok()?
        .build();
    let messages = MessageIterator::for_match_rule(rule, bus, None).ok()?;
    std::thread::spawn(move || {
        for message in messages.flatten() {
            // Its last part is a time, which had another type before.
            let body = message.body();
            let Ok(parts) = body.deserialize::<zbus::zvariant::Structure>() else { continue };
            if let Some(Value::Str(word)) = parts.fields().get(1) {
                pressed(word);
            }
        }
    });
    Some(())
}
