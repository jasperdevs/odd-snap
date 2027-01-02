//! Pressing a new shortcut, in the settings and in the small windows.

use crate::key_codes;
use crate::later::guarded;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::*;
use objc2_core_foundation::{CFData, CFRetained, CFString, CFType};
use objc2_foundation::NSString;
use std::cell::RefCell;
use std::ptr::NonNull;
use std::sync::OnceLock;

struct Hearing {
    button: Retained<NSButton>,
    /// Shows the shortcut again that is set.
    back: Box<dyn Fn()>,
    heard: Box<dyn FnOnce(u32, u32)>,
    monitor: Option<Retained<AnyObject>>,
}

thread_local! {
    static HEARING: RefCell<Option<Hearing>> = const { RefCell::new(None) };
}

static LISTENS: OnceLock<fn(bool)> = OnceLock::new();

/// `call` gets true when someone starts to choose a shortcut, so the app can give its own keys free, and false when that
/// is over.
pub fn when_listening(call: fn(bool)) {
    let _ = LISTENS.set(call);
}

fn listens(starts: bool) {
    if let Some(call) = LISTENS.get() {
        call(starts);
    }
}

/// The next keys go to `heard`. Escape, Tab, a click and another window end it.
pub fn hear(button: &Retained<NSButton>, press_keys: &str, back: impl Fn() + 'static, heard: impl FnOnce(u32, u32) + 'static) {
    stop();
    button.setTitle(&NSString::from_str(press_keys));
    let block = RcBlock::new(|event: NonNull<NSEvent>| {
        // SAFETY: AppKit gives an event that lives longer than this call.
        let is_done = guarded(|| on_event(unsafe { event.as_ref() }));
        if is_done { std::ptr::null_mut() } else { event.as_ptr() }
    });
    let wanted = NSEventMask::KeyDown | NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown;
    // It comes before the menu, which has shortcuts too. SAFETY: the block gives back the event or nothing.
    let monitor = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(wanted, &block) };
    HEARING.set(Some(Hearing { button: button.clone(), back: Box::new(back), heard: Box::new(heard), monitor }));
    listens(true);
}

pub fn is_hearing(button: &NSButton) -> bool {
    HEARING.with_borrow(|hearing| hearing.as_ref().is_some_and(|hearing| std::ptr::eq(&*hearing.button, button)))
}

pub fn stop() {
    end();
}

fn end() -> Option<Hearing> {
    let mut hearing = HEARING.take()?;
    if let Some(monitor) = hearing.monitor.take() {
        // SAFETY: it is the one that was made for this.
        unsafe { NSEvent::removeMonitor(&monitor) };
    }
    listens(false);
    (hearing.back)();
    Some(hearing)
}

/// For a shortcut that the app heard, so the windows do not. False when nobody waits for one, and then it does what it
/// always does.
pub fn takes_shortcut(modifiers: u32, key: u32) -> bool {
    let Some(hearing) = end() else { return false };
    (hearing.heard)(modifiers, key);
    true
}

/// True when nobody else gets it.
fn on_event(event: &NSEvent) -> bool {
    if event.r#type() != NSEventType::KeyDown {
        stop();
        return false;
    }
    let flags = event.modifierFlags();
    let has = |flag| flags.contains(flag);
    let modifiers = key_codes::modifiers(
        has(NSEventModifierFlags::Option), has(NSEventModifierFlags::Command), has(NSEventModifierFlags::Shift), has(NSEventModifierFlags::Control),
    );
    let code = event.keyCode();
    let is_plain = modifiers & !SHIFT == 0;
    match key_codes::key(code, letter(code)) {
        // The keyboard goes on from this button.
        TAB if is_plain => {
            stop();
            return false;
        }
        ESCAPE => stop(),
        // Not a key for the settings. It still waits.
        0 => {}
        key => {
            takes_shortcut(modifiers, key);
        }
    }
    true
}

const SHIFT: u32 = 4;
const TAB: u32 = 0x09;
const ESCAPE: u32 = 0x1B;

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    static kTISPropertyUnicodeKeyLayoutData: &'static CFString;
    fn TISCopyCurrentASCIICapableKeyboardLayoutInputSource() -> Option<NonNull<CFType>>;
    fn TISGetInputSourceProperty(source: &CFType, property: &CFString) -> Option<&'static CFData>;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(
        layout: *const u8, code: u16, action: u16, modifiers: u32, keyboard: u32, options: u32, dead: *mut u32, most: usize, length: *mut usize,
        text: *mut u16,
    ) -> i32;
}

/// What the key types on the keyboard in use, or on the one that is used for shortcuts when its letters are not Latin.
fn letter(code: u16) -> Option<char> {
    const DISPLAY: u16 = 3;
    const NO_DEAD_KEYS: u32 = 1;
    let (mut dead, mut length, mut text) = (0, 0, 0u16);
    // SAFETY: the source is ours to release, its data lives as long as it does, and there is room for one letter.
    let done = unsafe {
        let source = CFRetained::from_raw(TISCopyCurrentASCIICapableKeyboardLayoutInputSource()?);
        let layout = TISGetInputSourceProperty(&source, kTISPropertyUnicodeKeyLayoutData)?;
        let keyboard = u32::from(LMGetKbdType());
        UCKeyTranslate(layout.byte_ptr(), code, DISPLAY, 0, keyboard, NO_DEAD_KEYS, &mut dead, 1, &mut length, &mut text)
    };
    if done == 0 && length == 1 { char::from_u32(text.into()) } else { None }
}
