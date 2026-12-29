//! What screen readers know of what is drawn.

use super::super::events::post;
use super::super::kit::{guarded, main_thread, place_of, space};
use super::super::rules::places::Area;
use super::{find, Own};
use crate::events::Handle;
use crate::surface::Input;
use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{define_class, msg_send, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::{NSArray, NSNumber, NSString};
use oddsnap_core::geometry::Point;
use oddsnap_core::readable::{Readable, Role};
use oddsnap_editor::MouseButton;

struct Pressed {
    window: Handle,
    middle: Point,
}

define_class!(
    // SAFETY: it only has a press of its own, which is how Apple wants these to be used.
    #[unsafe(super(NSAccessibilityElement, objc2::runtime::NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "OddSnapReadable"]
    #[ivars = Pressed]
    struct Part;

    unsafe impl NSObjectProtocol for Part {}

    impl Part {
        #[unsafe(method(accessibilityPerformPress))]
        fn press(&self) -> bool {
            let Pressed { window, middle } = *self.ivars();
            // Later, because the screen reader waits for the answer.
            guarded((), || post(Box::new(move || click(window, middle))));
            true
        }
    }
);

fn click(window: Handle, at: Point) {
    let button = MouseButton::Left;
    for input in 0..3 {
        // Each of them can close it.
        let Some(own) = find(window) else { return };
        let area = own.area.get();
        let on_screen = Point { x: area.x + at.x, y: area.y + at.y };
        own.tell(match input {
            0 => Input::Move { at, on_screen },
            1 => Input::Press { button, at, on_screen, clicks: 1, is_pen: false },
            _ => Input::Release { button, at, on_screen },
        });
    }
}

impl Part {
    fn new(main: MainThreadMarker, own: &Own, part: &Readable) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(Pressed { window: own.handle, middle: part.middle() });
        // SAFETY: how every NSObject is made.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        let space = space();
        let place = space.points(part.place);
        let from_bottom = space.length(own.area.get().h) - place.y - place.h;
        this.setAccessibilityFrameInParentSpace(place_of(Area { y: from_bottom, ..place }));
        // SAFETY: plain values of the types that these are for, and the view stays longer than its parts.
        unsafe {
            this.setAccessibilityParent(Some(&own.view));
            this.setAccessibilityRole(Some(match part.role {
                Role::Button => NSAccessibilityButtonRole,
                Role::Text => NSAccessibilityStaticTextRole,
                Role::Picture => NSAccessibilityImageRole,
                Role::Field => NSAccessibilityTextFieldRole,
                Role::Check => NSAccessibilityCheckBoxRole,
                Role::Slider => NSAccessibilitySliderRole,
                Role::Choice => NSAccessibilityPopUpButtonRole,
            }));
        }
        this.setAccessibilityLabel(Some(&NSString::from_str(&part.name)));
        let help: Vec<&str> = [&part.help, &part.shortcut].into_iter().map(String::as_str).filter(|text| !text.is_empty() && *text != part.name).collect();
        if !help.is_empty() {
            this.setAccessibilityHelp(Some(&NSString::from_str(&help.join(", "))));
        }
        this.setAccessibilityEnabled(!part.is_off);
        this.setAccessibilitySelected(part.is_on);
        // SAFETY: a text or a number, which is what these have as their value.
        unsafe {
            match part.role {
                // VoiceOver reads the value of a text, not its label.
                Role::Text => this.setAccessibilityValue(Some(&NSString::from_str(&part.name))),
                Role::Check => this.setAccessibilityValue(Some(&NSNumber::new_i32(part.is_on.into()))),
                _ if !part.value.is_empty() => this.setAccessibilityValue(Some(&NSString::from_str(&part.value))),
                // One that stays pressed.
                _ if part.is_on => this.setAccessibilityValue(Some(&NSNumber::new_i32(1))),
                _ => {}
            }
        }
        this.setAccessibilityFocused(part.has_focus);
        this
    }
}

pub fn set_readable(window: Handle, parts: Vec<Readable>) {
    let Some(own) = find(window) else { return };
    if *own.readable.borrow() == parts {
        return;
    }
    let main = main_thread();
    let made: Vec<_> = parts.iter().map(|part| Part::new(main, &own, part)).collect();
    let focus = |parts: &[Readable]| parts.iter().find(|part| part.has_focus).map(|part| part.name.clone());
    let has_moved = focus(&parts) != focus(&own.readable.borrow());
    let focused = parts.iter().position(|part| part.has_focus).map(|at| made[at].clone());
    let list = NSArray::from_retained_slice(&made);
    // SAFETY: all of them are parts that a screen reader can ask things.
    unsafe { own.view.setAccessibilityChildren(Some(list.cast_unchecked())) };
    own.readable.replace(parts);
    // SAFETY: names that are always there, and objects that a screen reader knows.
    unsafe {
        NSAccessibilityPostNotification(&own.view, NSAccessibilityLayoutChangedNotification);
        if let Some(focused) = focused.filter(|_| has_moved) {
            NSAccessibilityPostNotification(&focused, NSAccessibilityFocusedUIElementChangedNotification);
        }
    }
}
