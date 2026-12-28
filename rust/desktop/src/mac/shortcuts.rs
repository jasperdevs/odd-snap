//! Through the older half of macOS, which is still the only one that takes shortcuts without asking the user anything.

use super::events::happen;
use super::kit::guarded;
use super::rules::keys::{to_carbon, to_code};
use crate::events::Event;
use objc2_core_foundation::{CFData, CFRetained, CFString, CFType};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::ptr::{null_mut, NonNull};

#[repr(C)]
#[derive(Clone, Copy)]
struct HotKeyId {
    signature: u32,
    id: u32,
}

#[repr(C)]
struct EventType {
    class: u32,
    kind: u32,
}

type Handler = unsafe extern "C-unwind" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

#[link(name = "Carbon", kind = "framework")]
extern "C-unwind" {
    static kTISPropertyUnicodeKeyLayoutData: &'static CFString;
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(target: *mut c_void, handler: Handler, count: usize, types: *const EventType, data: *mut c_void, made: *mut *mut c_void) -> i32;
    fn GetEventParameter(event: *mut c_void, name: u32, kind: u32, real_kind: *mut u32, size: usize, real_size: *mut usize, data: *mut c_void) -> i32;
    fn RegisterEventHotKey(code: u32, held: u32, id: HotKeyId, target: *mut c_void, options: u32, made: *mut *mut c_void) -> i32;
    fn UnregisterEventHotKey(key: *mut c_void) -> i32;
    fn TISCopyCurrentASCIICapableKeyboardLayoutInputSource() -> Option<NonNull<CFType>>;
    fn TISGetInputSourceProperty(source: &CFType, name: &CFString) -> *const CFData;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(
        layout: *const u8, code: u16, action: u16, held: u32, keyboard: u32, options: u32, dead: *mut u32, room: usize, length: *mut usize, text: *mut u16,
    ) -> i32;
}

/// "ODdS"
const OURS: u32 = 0x4F44_6453;

struct Taken {
    key: *mut c_void,
    modifiers: u32,
    code: u32,
}

impl Drop for Taken {
    fn drop(&mut self) {
        // SAFETY: macOS gave it, and it is given back once.
        unsafe { UnregisterEventHotKey(self.key) };
    }
}

thread_local! {
    static TAKEN: RefCell<BTreeMap<i32, Taken>> = const { RefCell::new(BTreeMap::new()) };
    static IS_LISTENING: Cell<bool> = const { Cell::new(false) };
    static HAS_HANDLER: Cell<bool> = const { Cell::new(false) };
}

/// While one is chosen, a window hears the keys. Those that are taken would never get there, so they are said here.
pub fn listen(starts: bool) {
    IS_LISTENING.set(starts);
}

pub fn can_take_for_now() -> bool {
    true
}

pub fn release_one(id: i32) {
    TAKEN.with_borrow_mut(|taken| taken.remove(&id));
}

pub fn release(most: i32) {
    TAKEN.with_borrow_mut(|taken| taken.retain(|id, _| *id > most));
}

pub fn take(id: i32, _word: &'static str, modifiers: u32, key: u32, _name: &str) -> bool {
    let Some(code) = to_code(key, typed_by) else { return false };
    TAKEN.with_borrow_mut(|taken| taken.remove(&id));
    let mut made = null_mut();
    // SAFETY: plain values, and a place for what is made.
    let done = unsafe {
        let target = GetApplicationEventTarget();
        if !HAS_HANDLER.replace(true) {
            /// "keyb" and what is said when a shortcut is pressed.
            const PRESSED: EventType = EventType { class: 0x6B65_7962, kind: 5 };
            InstallEventHandler(target, pressed, 1, &PRESSED, null_mut(), null_mut());
        }
        RegisterEventHotKey(code.into(), to_carbon(modifiers), HotKeyId { signature: OURS, id: id as u32 }, target, 0, &mut made)
    };
    if done == 0 {
        TAKEN.with_borrow_mut(|taken| taken.insert(id, Taken { key: made, modifiers, code: key }));
    }
    done == 0
}

pub fn update() -> bool {
    true
}

unsafe extern "C-unwind" fn pressed(_: *mut c_void, event: *mut c_void, _: *mut c_void) -> i32 {
    /// "----" and "hkid"
    const WHAT: (u32, u32) = (0x2D2D_2D2D, 0x686B_6964);
    let mut found = HotKeyId { signature: 0, id: 0 };
    let size = size_of::<HotKeyId>();
    if GetEventParameter(event, WHAT.0, WHAT.1, null_mut(), size, null_mut(), (&raw mut found).cast()) != 0 || found.signature != OURS {
        return 0;
    }
    let id = found.id as i32;
    let known = TAKEN.with_borrow(|taken| taken.get(&id).map(|taken| (taken.modifiers, taken.code)));
    if let Some((modifiers, key)) = known {
        guarded((), || happen(if IS_LISTENING.get() { Event::Keys(modifiers, key) } else { Event::Shortcut { id, modifiers, key } }));
    }
    0
}

/// The small letter or sign that a key has on the keyboard in use. For writing without Latin letters it is the one with
/// them that the user has beside it.
pub fn typed_by(code: u16) -> Option<char> {
    const SHOWN: u16 = 3;
    const WITHOUT_ACCENTS: u32 = 1;
    let (mut dead, mut length, mut letter) = (0, 0, 0);
    // SAFETY: the layout belongs to the source, which is there until the end.
    let done = unsafe {
        let source = CFRetained::from_raw(TISCopyCurrentASCIICapableKeyboardLayoutInputSource()?);
        let layout = TISGetInputSourceProperty(&source, kTISPropertyUnicodeKeyLayoutData).as_ref()?;
        UCKeyTranslate(layout.byte_ptr(), code, SHOWN, 0, LMGetKbdType().into(), WITHOUT_ACCENTS, &mut dead, 1, &mut length, &mut letter)
    };
    (done == 0 && length == 1).then(|| char::from_u32(letter.into()))?.and_then(|letter| letter.to_lowercase().next())
}
