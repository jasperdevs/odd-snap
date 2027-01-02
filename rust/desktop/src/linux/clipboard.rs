//! The clipboard of X. Whoever copied something keeps it, and gives it to the others when they ask.

use super::x::{self, X};
use crate::plain::uris;
use oddsnap_core::image::Image;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Read;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::wrapper::ConnectionExt as _;

const CLIPBOARD: &str = "CLIPBOARD";
const TEXT: &str = "UTF8_STRING";
const PLAIN: &str = "text/plain;charset=utf-8";
pub const FILES: &str = "text/uri-list";
/// The file manager of GNOME and others only take this one.
const COPIED_FILES: &str = "x-special/gnome-copied-files";
/// More does not go through X at once.
const PIECE: usize = 1 << 17;
/// A program that does not answer in this time is stuck.
const PATIENCE: Duration = Duration::from_secs(3);
/// For what it has. A menu waits for this.
const SHORT: Duration = Duration::from_millis(500);

type Bytes = Rc<Vec<u8>>;

#[derive(Default)]
struct State {
    /// A window that nobody sees, which has what is offered.
    window: Window,
    /// By the selection: what it is as, and what it is.
    offers: HashMap<Atom, Vec<(Atom, Bytes)>>,
    /// What goes in pieces, by the window and the property where the next one goes: the rest, and what it is as.
    rests: HashMap<(Window, Atom), (Bytes, usize, Atom)>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

fn window(x: &X) -> Option<Window> {
    let known = STATE.with_borrow(|state| state.window);
    if known != 0 {
        return Some(known);
    }
    let window = make_window(x)?;
    STATE.with_borrow_mut(|state| state.window = window);
    Some(window)
}

fn make_window(x: &X) -> Option<Window> {
    let window = x.c.generate_id().ok()?;
    let about = CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE);
    x.c.create_window(0, window, x.root, -10, -10, 1, 1, 0, WindowClass::INPUT_ONLY, x11rb::COPY_FROM_PARENT, &about).ok()?;
    Some(window)
}

/// Others can take it from now on.
pub fn offer(x: &X, selection: &str, all: Vec<(&str, Vec<u8>)>) -> bool {
    let Some(window) = window(x) else { return false };
    let selection = x.atom(selection);
    let all = all.into_iter().map(|(name, bytes)| (x.atom(name), Rc::new(bytes))).collect();
    STATE.with_borrow_mut(|state| state.offers.insert(selection, all));
    let _ = x.c.set_selection_owner(window, selection, x11rb::CURRENT_TIME);
    let owner = x.c.get_selection_owner(selection).ok().and_then(|asked| asked.reply().ok());
    let has = owner.is_some_and(|reply| reply.owner == window);
    if !has {
        STATE.with_borrow_mut(|state| state.offers.remove(&selection));
    }
    has
}

pub fn take_back(x: &X, selection: &str) {
    let selection = x.atom(selection);
    if STATE.with_borrow_mut(|state| state.offers.remove(&selection)).is_some() {
        let _ = x.c.set_selection_owner(x11rb::NONE, selection, x11rb::CURRENT_TIME);
        x.flush();
    }
}

fn put(all: Vec<(&str, Vec<u8>)>) -> bool {
    let Some(x) = x::main() else { return false };
    if !offer(x, CLIPBOARD, all) {
        return false;
    }
    // A clipboard manager keeps it, so it is still there when OddSnap is not.
    const MANAGER: &str = "CLIPBOARD_MANAGER";
    if let Some(window) = window(x).filter(|_| x.owner_of(MANAGER) != 0) {
        let _ = x.c.convert_selection(window, x.atom(MANAGER), x.atom("SAVE_TARGETS"), x.atom("ODDSNAP_SAVED"), x11rb::CURRENT_TIME);
    }
    x.flush();
    true
}

/// Whether the last thing that was copied is from here.
pub fn is_own() -> bool {
    x::main().is_some_and(|x| STATE.with_borrow(|state| state.offers.contains_key(&x.atom(CLIPBOARD))))
}

fn of_file(path: &Path) -> Vec<(&'static str, Vec<u8>)> {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let uri = uris::of_path(path.as_os_str().as_bytes());
    vec![(FILES, format!("{uri}\r\n").into_bytes()), (COPIED_FILES, format!("copy\n{uri}").into_bytes())]
}

pub fn copy(image: &Image, path: Option<&Path>) -> bool {
    let Some(png) = image.png() else { return false };
    let mut all = vec![("image/png", png)];
    all.extend(path.map(of_file).unwrap_or_default());
    put(all)
}

pub fn copy_text(text: &str) -> bool {
    let bytes = text.as_bytes().to_vec();
    put(vec![(TEXT, bytes.clone()), (PLAIN, bytes.clone()), ("text/plain", bytes.clone()), ("STRING", bytes)])
}

pub fn copy_file(path: &Path) -> bool {
    put(of_file(path))
}

pub fn handle(x: &X, event: &Event) -> bool {
    match event {
        Event::SelectionRequest(event) => {
            give(x, event);
            true
        }
        Event::SelectionClear(event) => {
            // Somebody else copied something.
            STATE.with_borrow_mut(|state| if event.owner == state.window { state.offers.remove(&event.selection); });
            true
        }
        Event::SelectionNotify(_) => true,
        Event::PropertyNotify(event) if event.state == Property::DELETE => give_next(x, (event.window, event.atom)),
        _ => false,
    }
}

fn give(x: &X, event: &SelectionRequestEvent) {
    // Old programs do not say where it should go.
    let property = if event.property == x11rb::NONE { event.target } else { event.property };
    let is_given = if event.target == x.atom("MULTIPLE") {
        let mut wanted = x.numbers(event.requestor, &x.name_of(property));
        for pair in wanted.chunks_exact_mut(2) {
            if !give_one(x, event, pair[0], pair[1]) {
                pair[1] = x11rb::NONE;
            }
        }
        x.c.change_property32(PropMode::REPLACE, event.requestor, property, x.atom("ATOM_PAIR"), &wanted).is_ok()
    } else {
        give_one(x, event, event.target, property)
    };
    let answer = SelectionNotifyEvent {
        response_type: SELECTION_NOTIFY_EVENT,
        sequence: 0,
        time: event.time,
        requestor: event.requestor,
        selection: event.selection,
        target: event.target,
        property: if is_given { property } else { x11rb::NONE },
    };
    let _ = x.c.send_event(false, event.requestor, EventMask::NO_EVENT, answer);
    x.flush();
}

fn give_one(x: &X, event: &SelectionRequestEvent, target: Atom, property: Atom) -> bool {
    let Some(offer) = STATE.with_borrow(|state| state.offers.get(&event.selection).cloned()) else { return false };
    let set = |kind: Atom, numbers: &[u32]| x.c.change_property32(PropMode::REPLACE, event.requestor, property, kind, numbers).is_ok();
    if target == x.atom("TARGETS") {
        let own = ["TARGETS", "MULTIPLE", "TIMESTAMP"].map(|name| x.atom(name));
        let all: Vec<u32> = own.into_iter().chain(offer.iter().map(|(name, _)| *name)).collect();
        return set(AtomEnum::ATOM.into(), &all);
    }
    if target == x.atom("TIMESTAMP") {
        return set(AtomEnum::INTEGER.into(), &[event.time]);
    }
    let Some((_, bytes)) = offer.into_iter().find(|(name, _)| *name == target) else { return false };
    if bytes.len() <= PIECE {
        return x.c.change_property8(PropMode::REPLACE, event.requestor, property, target, &bytes).is_ok();
    }
    // Each time the other program took a piece away, the next one goes there.
    let _ = x.c.change_window_attributes(event.requestor, &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE));
    let length = bytes.len() as u32;
    STATE.with_borrow_mut(|state| state.rests.insert((event.requestor, property), (bytes, 0, target)));
    set(x.atom("INCR"), &[length])
}

fn give_next(x: &X, place: (Window, Atom)) -> bool {
    let next = STATE.with_borrow_mut(|state| {
        let (bytes, done, target) = state.rests.get_mut(&place)?;
        let piece = bytes[*done..(*done + PIECE).min(bytes.len())].to_vec();
        *done += piece.len();
        let target = *target;
        // An empty one says that this was all.
        if piece.is_empty() {
            state.rests.remove(&place);
        }
        Some((piece, target))
    });
    let Some((piece, target)) = next else { return false };
    let _ = x.c.change_property8(PropMode::REPLACE, place.0, place.1, target, &piece);
    x.flush();
    true
}

/// Asks others for what they offer, on a connection of its own, so the events of the windows wait where they are.
pub struct Reader {
    x: X,
    window: Window,
    selection: Atom,
}

impl Reader {
    /// None when nobody has something, or when that is OddSnap.
    pub fn new(selection: &str) -> Option<Self> {
        let x = X::new().ok()?;
        let window = make_window(&x)?;
        let selection = (x.owner_of(selection) != 0).then(|| x.atom(selection))?;
        Some(Self { x, window, selection })
    }

    pub fn names(&self) -> Vec<String> {
        let bytes = self.read_within("TARGETS", SHORT).unwrap_or_default();
        bytes.chunks_exact(4).map(|four| self.x.name_of(u32::from_ne_bytes([four[0], four[1], four[2], four[3]]))).collect()
    }

    pub fn read(&self, target: &str) -> Option<Vec<u8>> {
        self.read_within(target, PATIENCE)
    }

    fn read_within(&self, target: &str, patience: Duration) -> Option<Vec<u8>> {
        let (x, property) = (&self.x, self.x.atom("ODDSNAP_READ"));
        x.c.convert_selection(self.window, self.selection, x.atom(target), property, x11rb::CURRENT_TIME).ok()?;
        x.flush();
        let mut end = Instant::now() + patience;
        let answer = self.wait(end, |event| if let Event::SelectionNotify(event) = event { Some(event.property) } else { None })?;
        if answer == x11rb::NONE {
            return None;
        }
        let (kind, first) = self.take(property)?;
        if kind != x.atom("INCR") {
            return Some(first);
        }
        let mut all = Vec::new();
        loop {
            self.wait(end, |event| matches!(event, Event::PropertyNotify(event) if event.atom == property && event.state == Property::NEW_VALUE).then_some(()))?;
            let (_, piece) = self.take(property)?;
            if piece.is_empty() {
                return Some(all);
            }
            all.extend(piece);
            end = Instant::now() + PATIENCE;
        }
    }

    fn take(&self, property: Atom) -> Option<(Atom, Vec<u8>)> {
        let reply = self.x.c.get_property(true, self.window, property, AtomEnum::ANY, 0, u32::MAX / 4).ok()?.reply().ok()?;
        self.x.flush();
        Some((reply.type_, reply.value))
    }

    fn wait<T>(&self, end: Instant, is_it: impl Fn(&Event) -> Option<T>) -> Option<T> {
        loop {
            match self.x.c.poll_for_event().ok()? {
                Some(event) => {
                    if let Some(found) = is_it(&event) {
                        return Some(found);
                    }
                }
                None if Instant::now() < end => std::thread::sleep(Duration::from_millis(1)),
                None => return None,
            }
        }
    }
}

/// What OddSnap itself has there. Asking for it through X would wait for this thread.
fn own(selection: &str) -> Option<Vec<(Atom, Bytes)>> {
    let selection = x::main()?.atom(selection);
    STATE.with_borrow(|state| state.offers.get(&selection).cloned())
}

struct Contents(Result<Reader, Vec<(String, Bytes)>>);

impl Contents {
    fn open() -> Option<Self> {
        if let Some(own) = own(CLIPBOARD) {
            let x = x::main()?;
            return Some(Self(Err(own.into_iter().map(|(name, bytes)| (x.name_of(name), bytes)).collect())));
        }
        Some(Self(Ok(Reader::new(CLIPBOARD)?)))
    }

    fn names(&self) -> Vec<String> {
        match &self.0 {
            Ok(reader) => reader.names(),
            Err(own) => own.iter().map(|(name, _)| name.clone()).collect(),
        }
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        match &self.0 {
            Ok(reader) => reader.read(name),
            Err(own) => own.iter().find(|(own, _)| own == name).map(|(_, bytes)| bytes.to_vec()),
        }
    }

    fn file(&self, names: &[String]) -> Option<PathBuf> {
        let name = [FILES, COPIED_FILES].into_iter().find(|name| names.iter().any(|there| there == name))?;
        let files = to_files(&self.read(name)?);
        files.into_iter().find(|file| oddsnap_pictures::open::is_picture(file) && begins_as_picture(file))
    }
}

/// Anything can have the ending of a picture. This does not load it, because a menu waits for it.
fn begins_as_picture(file: &Path) -> bool {
    let mut start = [0; 12];
    // Opening something else than a file could wait for ever.
    let is_read = file.is_file() && std::fs::File::open(file).and_then(|mut file| file.read_exact(&mut start)).is_ok();
    let begins = |with: &[u8]| start.starts_with(with);
    is_read && (begins(b"\x89PNG") || begins(b"\xff\xd8\xff") || begins(b"BM") || begins(b"GIF8") || begins(b"RIFF") && start.ends_with(b"WEBP"))
}

pub fn to_files(list: &[u8]) -> Vec<PathBuf> {
    uris::paths(&String::from_utf8_lossy(list)).into_iter().map(|path| PathBuf::from(std::ffi::OsString::from_vec(path))).collect()
}

const PICTURES: [&str; 6] = ["image/png", "image/bmp", "image/x-bmp", "image/jpeg", "image/webp", "image/gif"];

pub fn text() -> Option<String> {
    let contents = Contents::open()?;
    let names = contents.names();
    let name = [TEXT, PLAIN, "text/plain", "STRING"].into_iter().find(|name| names.iter().any(|there| there == name))?;
    String::from_utf8(contents.read(name)?).ok().filter(|text| !text.is_empty())
}

pub fn has_picture() -> bool {
    let Some(contents) = Contents::open() else { return false };
    let names = contents.names();
    names.iter().any(|name| PICTURES.contains(&name.as_str())) || contents.file(&names).is_some()
}

pub fn picture() -> Result<Option<Image>, String> {
    let Some(contents) = Contents::open() else { return Ok(None) };
    let names = contents.names();
    // The file is what was copied, and the picture beside it can be a small one of it.
    if let Some(file) = contents.file(&names) {
        return oddsnap_pictures::open::file(&file).map(Some);
    }
    let Some(name) = PICTURES.into_iter().find(|name| names.iter().any(|there| there == name)) else { return Ok(None) };
    let bytes = contents.read(name).ok_or("The clipboard is busy or unavailable. Try again in a moment.")?;
    oddsnap_pictures::open::read(&bytes).map(Some)
}
