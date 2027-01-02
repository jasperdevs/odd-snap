//! Letters that take more than one key: accents after a dead key, and those that an input method puts together.

use super::surface;
use crate::events::{post, Handle, NO_WINDOW};
use crate::plain::keys;
use crate::surface::Input;
use libloading::Library;
use oddsnap_core::geometry::Rect;
use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_int, c_void, CString};
use std::sync::OnceLock;
use std::time::Duration;
use zbus::blocking::connection::Builder;
use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::MatchRule;

pub enum Typed {
    Text(String),
    /// There is more to come.
    Waits,
    Nothing,
}

type Pointer = *mut c_void;

/// The library that knows which keys make which letter. GTK brings it along. Only for the main thread.
struct Compose {
    state: Pointer,
    feed: unsafe extern "C" fn(Pointer, u32) -> c_int,
    status: unsafe extern "C" fn(Pointer) -> c_int,
    text: unsafe extern "C" fn(Pointer, *mut c_char, usize) -> c_int,
    reset: unsafe extern "C" fn(Pointer),
    _library: Library,
}

impl Compose {
    fn load() -> Option<Self> {
        let language = ["LC_ALL", "LC_CTYPE", "LANG"].iter().find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty())).unwrap_or("C.UTF-8".into());
        // SAFETY: the calls have these types in every version of the library. What they make stays until the program ends.
        unsafe {
            let library = Library::new("libxkbcommon.so.0").ok()?;
            let new = library.get::<unsafe extern "C" fn(c_int) -> Pointer>(b"xkb_context_new").ok()?;
            let table = library.get::<unsafe extern "C" fn(Pointer, *const c_char, c_int) -> Pointer>(b"xkb_compose_table_new_from_locale").ok()?;
            let start = library.get::<unsafe extern "C" fn(Pointer, c_int) -> Pointer>(b"xkb_compose_state_new").ok()?;
            let context = new(0);
            if context.is_null() {
                return None;
            }
            let table = table(context, CString::new(language).ok()?.as_ptr(), 0);
            if table.is_null() {
                return None;
            }
            let state = start(table, 0);
            if state.is_null() {
                return None;
            }
            Some(Self {
                state,
                feed: *library.get(b"xkb_compose_state_feed").ok()?,
                status: *library.get(b"xkb_compose_state_get_status").ok()?,
                text: *library.get(b"xkb_compose_state_get_utf8").ok()?,
                reset: *library.get(b"xkb_compose_state_reset").ok()?,
                _library: library,
            })
        }
    }

    fn put(&self, symbol: u32) -> Typed {
        const COMPOSING: c_int = 1;
        const COMPOSED: c_int = 2;
        const CANCELLED: c_int = 3;
        // SAFETY: the state is there as long as this, and the text is not longer than said.
        unsafe {
            (self.feed)(self.state, symbol);
            match (self.status)(self.state) {
                COMPOSING => Typed::Waits,
                COMPOSED => {
                    let mut text = [0u8; 64];
                    let length = (self.text)(self.state, text.as_mut_ptr().cast(), text.len());
                    (self.reset)(self.state);
                    Typed::Text(String::from_utf8_lossy(&text[..(length.max(0) as usize).min(text.len() - 1)]).into_owned())
                }
                CANCELLED => {
                    (self.reset)(self.state);
                    Typed::Waits
                }
                _ => plain(symbol),
            }
        }
    }
}

/// Before the first key is read.
pub fn know_older_letters() {
    keys::OLDER.get_or_init(|| {
        // SAFETY: the call has this type in every version of the library, which stays loaded as long as this.
        unsafe {
            let library = Library::new("libxkbcommon.so.0").ok()?;
            let letter = *library.get::<unsafe extern "C" fn(u32) -> u32>(b"xkb_keysym_to_utf32").ok()?;
            Some(Box::new(move |symbol| {
                let _loaded = &library;
                letter(symbol)
            }) as keys::Older)
        }
    });
}

fn plain(symbol: u32) -> Typed {
    if symbol == 0x20 { Some(" ".to_owned()) } else { keys::typed(symbol) }.map_or(Typed::Nothing, Typed::Text)
}

thread_local! {
    static COMPOSE: RefCell<Option<Option<Compose>>> = const { RefCell::new(None) };
    static ACTIVE: Cell<Handle> = const { Cell::new(NO_WINDOW) };
}

pub fn put_together(symbol: u32) -> Typed {
    COMPOSE.with_borrow_mut(|compose| compose.get_or_insert_with(Compose::load).as_ref().map_or_else(|| plain(symbol), |compose| compose.put(symbol)))
}

/// IBus, or Fcitx, which answers to the same name.
struct Method {
    bus: Connection,
    context: OwnedObjectPath,
}

static METHOD: OnceLock<Option<Method>> = OnceLock::new();
const NAME: &str = "org.freedesktop.portal.IBus";
/// Of the one that makes contexts.
const MAKER: &str = "org.freedesktop.IBus.Portal";
const CONTEXT: &str = "org.freedesktop.IBus.InputContext";

impl Method {
    fn open() -> Option<Self> {
        let is_wanted = |name: &str| std::env::var(name).is_ok_and(|value| value.contains("ibus") || value.contains("fcitx"));
        if !["XMODIFIERS", "GTK_IM_MODULE", "QT_IM_MODULE"].into_iter().any(is_wanted) {
            return None;
        }
        // Every key goes there first, so it may not take long.
        let bus = Builder::session().ok()?.method_timeout(Duration::from_millis(250)).build().ok()?;
        let make = || bus.call_method(Some(NAME), "/org/freedesktop/IBus", Some(MAKER), "CreateInputContext", &("OddSnap",));
        // The first time it has to start.
        let made = make().or_else(|_| {
            std::thread::sleep(Duration::from_secs(1));
            make()
        });
        let context: OwnedObjectPath = made.ok()?.body().deserialize().ok()?;
        let rule = MatchRule::builder().msg_type(zbus::message::Type::Signal).path(context.clone()).ok()?.interface(CONTEXT).ok()?.build();
        let messages = MessageIterator::for_match_rule(rule, &bus, None).ok()?;
        std::thread::spawn(move || messages.flatten().for_each(|message| listen(&message)));
        let method = Self { bus, context };
        const SHOWS_LETTERS_ITSELF: u32 = 1;
        const HAS_FOCUS: u32 = 8;
        method.tell("SetCapabilities", &(SHOWS_LETTERS_ITSELF | HAS_FOCUS,));
        Some(method)
    }

    fn tell(&self, what: &str, more: &(impl zbus::export::serde::Serialize + zbus::zvariant::DynamicType)) -> Option<zbus::Message> {
        self.bus.call_method(Some(NAME), &self.context, Some(CONTEXT), what, more).ok()
    }
}

/// Its texts are in a structure: a name, what else there is to know, the text, how it looks.
fn text_of(value: &OwnedValue) -> Option<String> {
    let Value::Structure(parts) = &**value else { return None };
    let Some(Value::Str(text)) = parts.fields().get(2) else { return None };
    Some(text.to_string())
}

fn listen(message: &zbus::Message) {
    let header = message.header();
    let Some(member) = header.member() else { return };
    let body = message.body();
    match member.as_str() {
        "CommitText" => {
            if let Some(text) = body.deserialize().ok().and_then(|value| text_of(&value)) {
                post(move || surface::typed(ACTIVE.get(), text));
            }
        }
        "UpdatePreeditText" | "UpdatePreeditTextWithMode" => {
            let read = body.deserialize::<(OwnedValue, u32, bool)>().or_else(|_| body.deserialize::<(OwnedValue, u32, bool, u32)>().map(|(text, at, is_shown, _)| (text, at, is_shown)));
            if let Ok((text, at, is_shown)) = read {
                let text = text_of(&text).filter(|_| is_shown).unwrap_or_default();
                post(move || compose(text, at as usize));
            }
        }
        "HidePreeditText" => post(|| compose(String::new(), 0)),
        "ForwardKeyEvent" => {
            const RELEASE: u32 = 1 << 30;
            if let Ok((symbol, _, state)) = body.deserialize::<(u32, u32, u32)>() {
                if let (Typed::Text(text), 0) = (plain(symbol), state & (RELEASE | 4 | 8)) {
                    post(move || surface::typed(ACTIVE.get(), text));
                }
            }
        }
        _ => {}
    }
}

fn compose(text: String, at: usize) {
    surface::send(ACTIVE.get(), Input::Composing(text, at));
}

/// This window has the keyboard, and letters appear there on the screen. None: it takes no letters.
pub fn place(window: Handle, caret: Option<Rect>) {
    let Some(caret) = caret else {
        leave();
        return;
    };
    if METHOD.get().is_none() {
        ACTIVE.set(window);
        static STARTS: std::sync::Once = std::sync::Once::new();
        STARTS.call_once(|| {
            std::thread::spawn(|| {
                METHOD.get_or_init(Method::open);
                // The window got the keyboard before there was anyone to tell.
                post(|| {
                    if let (Some(Some(method)), false) = (METHOD.get(), ACTIVE.get().is_null()) {
                        method.tell("FocusIn", &());
                    }
                });
            });
        });
        return;
    }
    let is_new = ACTIVE.replace(window) != window;
    if let Some(Some(method)) = METHOD.get() {
        if is_new {
            method.tell("FocusIn", &());
        }
        method.tell("SetCursorLocation", &(caret.x, caret.y, caret.w.max(1), caret.h));
    }
}

pub fn leave() {
    if ACTIVE.replace(NO_WINDOW).is_null() {
        return;
    }
    COMPOSE.with_borrow(|compose| {
        if let Some(Some(compose)) = compose {
            // SAFETY: as in `put`.
            unsafe { (compose.reset)(compose.state) };
        }
    });
    if let Some(Some(method)) = METHOD.get() {
        method.tell("Reset", &());
        method.tell("FocusOut", &());
    }
}

/// True when the input method took the key.
pub fn key(symbol: u32, code: u8, state: u32, is_release: bool) -> bool {
    let Some(Some(method)) = METHOD.get() else { return false };
    let state = state & 0xFF | if is_release { 1 << 30 } else { 0 };
    // It counts the keys as the kernel does.
    let answer = method.tell("ProcessKeyEvent", &(symbol, u32::from(code.saturating_sub(8)), state));
    answer.and_then(|answer| answer.body().deserialize().ok()).unwrap_or(false)
}
