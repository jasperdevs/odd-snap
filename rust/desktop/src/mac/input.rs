use super::kit::{main_thread, space};
use super::rules::keys::{is_typed, to_code, to_key, to_modifiers};
use super::rules::places::scrolled;
use super::shortcuts::typed_by;
use super::this_pc::ask_or_show;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSEvent, NSEventMask, NSEventType};
use objc2_application_services::AXIsProcessTrusted;
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::*;
use objc2_foundation::ns_string;
use oddsnap_core::geometry::Point;
use oddsnap_drawing::Modifiers;
use oddsnap_recording::overlay::{InputOverlay, Keys};
use oddsnap_recording::{Error, Result};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub fn pointer() -> Point {
    let at = CGEvent::location(CGEvent::new(None).as_deref());
    space().pixel(at.x, at.y)
}

pub fn move_pointer(to: Point) {
    let space = space();
    // In the middle of the pixel, so that rounding cannot make it another one.
    let middle = 0.5 / space.factor;
    CGWarpMouseCursorPosition(CGPoint::new(space.length(to.x) + middle, space.length(to.y) + middle));
    // Or it stays where it is for a moment.
    CGAssociateMouseAndMouseCursorPosition(true);
}

const ANY_KEYBOARD: CGEventSourceStateID = CGEventSourceStateID::CombinedSessionState;

pub fn is_key_down(key: u32) -> bool {
    let button = |button| CGEventSource::button_state(ANY_KEYBOARD, button);
    let is_down = |code: u16| CGEventSource::key_state(ANY_KEYBOARD, code);
    match key {
        1 => button(CGMouseButton::Left),
        2 => button(CGMouseButton::Right),
        4 => button(CGMouseButton::Center),
        // Those on both sides.
        0x10 => is_down(56) || is_down(60),
        0x11 => is_down(55) || is_down(54),
        0x12 => is_down(58) || is_down(61),
        0x5B | 0x5C => is_down(59) || is_down(62),
        _ => to_code(key, typed_by).is_some_and(is_down),
    }
}

pub fn held() -> Modifiers {
    let held = to_modifiers(NSEvent::modifierFlags_class().0);
    Modifiers { shift: held & 4 != 0, ctrl: held & 2 != 0, alt: held & 1 != 0 }
}

pub fn can_scroll() -> bool {
    true
}

/// macOS asks the user the first time, and scrolls nothing until it is allowed.
///
/// The page for it was "Accessibility". Since macOS 27.3 it is "System & App Protection Override", behind the same link, and
/// "Accessibility" is another page, where OddSnap can never be. By what others report, macOS does not ask any more since
/// then, it only puts OddSnap below the + of that page. The user can also allow it for chosen programs only. Then the first
/// question below still says no and the second yes, so it is tried in any case: what is not allowed does nothing.
pub fn scroll(amount: i32) {
    static REST: Mutex<f64> = Mutex::new(0.0);
    static HAS_ASKED: AtomicBool = AtomicBool::new(false);
    // SAFETY: only a question.
    if !CGPreflightPostEventAccess() && !unsafe { AXIsProcessTrusted() } {
        if !HAS_ASKED.swap(true, Ordering::SeqCst) {
            ask_or_show(ns_string!("AskedToScroll"), objc2::available!(macos = 27.3), "Privacy_Accessibility", || {
                CGRequestPostEventAccess();
            });
        }
    }
    let points = scrolled(amount, &mut super::kit::locked(&REST));
    if points != 0 {
        let event = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 1, points, 0, 0);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
    }
}

/// Only other programs: the buttons of the recording itself are not part of what is shown.
pub struct Watcher(Retained<AnyObject>);

impl Watcher {
    pub fn start(overlay: Arc<InputOverlay>) -> Result<Self> {
        main_thread();
        let mut wanted = NSEventMask(0);
        if overlay.clicks {
            wanted |= NSEventMask::LeftMouseDown | NSEventMask::LeftMouseUp | NSEventMask::RightMouseDown | NSEventMask::RightMouseUp | NSEventMask::OtherMouseDown | NSEventMask::OtherMouseUp;
        }
        if overlay.keys.is_some() {
            // Clicks may always be watched. For keys the user has to allow it, and is asked about it here.
            CGRequestListenEventAccess();
            wanted |= NSEventMask::KeyDown;
        }
        let block = RcBlock::new(move |event: NonNull<NSEvent>| {
            // SAFETY: it is there while this runs.
            super::kit::guarded((), || tell(&overlay, unsafe { event.as_ref() }));
        });
        NSEvent::addGlobalMonitorForEventsMatchingMask_handler(wanted, &block).map(Self).ok_or_else(|| Error::new("Could not watch input."))
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        // SAFETY: it came from the call that starts to watch, and is given back once.
        unsafe { NSEvent::removeMonitor(&self.0) };
    }
}

fn tell(overlay: &InputOverlay, event: &NSEvent) {
    match event.r#type() {
        NSEventType::LeftMouseDown => overlay.click(pointer(), true),
        NSEventType::RightMouseDown | NSEventType::OtherMouseDown => overlay.click(pointer(), false),
        NSEventType::KeyDown => {
            // What is typed is not even looked at when it is not shown.
            let typed = if overlay.keys == Some(Keys::All) { event.characters().map(|text| text.to_string()).filter(|text| is_typed(text)) } else { None };
            overlay.press(to_modifiers(event.modifierFlags().0), to_key(event.keyCode(), typed_by), typed.as_deref());
        }
        _ => overlay.release(),
    }
}
