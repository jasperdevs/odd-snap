//! What macOS tells a window: the mouse, the keyboard and letters that are put together.

use super::super::shortcuts::typed_by;
use super::super::kit::guarded;
use super::super::rules::keys::{flag_of, is_typed, to_key, COMMAND, CONTROL, OPTION, SHIFT};
use super::{dragging, find, on_screen, Own};
use crate::events::Handle;
use crate::surface::Input;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{define_class, msg_send, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::CGRect;
use objc2_foundation::{
    NSArray, NSAttributedString, NSAttributedStringKey, NSNotFound, NSNotification, NSPoint, NSRange, NSRangePointer, NSRect, NSString, NSUInteger,
};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_drawing::Modifiers;
use oddsnap_editor::MouseButton;
use std::cell::Cell;
use std::ptr::NonNull;
use std::rc::Rc;

define_class!(
    // SAFETY: it only says whether it takes the keyboard.
    #[unsafe(super(NSPanel, NSWindow, NSResponder, objc2::runtime::NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "OddSnapPanel"]
    #[ivars = Cell<bool>]
    pub struct Panel;

    impl Panel {
        /// Without a frame a window never gets it by itself.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            self.ivars().get()
        }

        /// It may cover the menu bar and be partly outside of the screen.
        #[unsafe(method(constrainFrameRect:toScreen:))]
        fn constrain(&self, frame: NSRect, _: Option<&NSScreen>) -> NSRect {
            frame
        }

        /// Nobody changes its size by hand.
        #[unsafe(method(isResizable))]
        fn is_resizable(&self) -> bool {
            false
        }

        /// macOS 27 takes a press in the outermost points as the start of changing the size, also without a frame, and tells
        /// nobody about it. At the end of the screen that is where people start a drag, so the view gets these at once.
        #[unsafe(method(sendEvent:))]
        fn send_event(&self, event: &NSEvent) {
            let kind = event.r#type();
            let is_left = matches!(kind, NSEventType::LeftMouseDown | NSEventType::LeftMouseDragged | NSEventType::LeftMouseUp);
            let own = is_left.then(|| find(Handle(u64::try_from(self.windowNumber()).unwrap_or_default()))).flatten();
            let Some(own) = own else {
                // SAFETY: the same method of the class it is built on.
                return unsafe { msg_send![super(self), sendEvent: event] };
            };
            match kind {
                NSEventType::LeftMouseDown => {
                    if self.ivars().get() && !self.isKeyWindow() {
                        self.makeKeyWindow();
                    }
                    own.view.mouseDown(event);
                }
                NSEventType::LeftMouseDragged => own.view.mouseDragged(event),
                _ => own.view.mouseUp(event),
            }
        }
    }
);

impl Panel {
    pub fn new(main: MainThreadMarker, takes_keyboard: bool) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(Cell::new(takes_keyboard));
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        // SAFETY: how every window is made. It is there at once, because its number is needed.
        let this: Retained<Self> =
            unsafe { msg_send![super(this), initWithContentRect: CGRect::ZERO, styleMask: style, backing: NSBackingStoreType::Buffered, defer: false] };
        // SAFETY: then it lives as long as somebody holds it.
        unsafe { this.setReleasedWhenClosed(false) };
        this.setHidesOnDeactivate(false);
        this
    }

    pub fn can_take_keyboard(&self, can: bool) {
        self.ivars().set(can);
    }
}

define_class!(
    // SAFETY: it draws nothing by itself, and answers what every view may answer.
    #[unsafe(super(NSView, NSResponder, objc2::runtime::NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "OddSnapView"]
    #[ivars = Handle]
    pub struct View;

    unsafe impl NSObjectProtocol for View {}

    impl View {
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_keyboard(&self) -> bool {
            true
        }

        /// The first click already does something, also when another program has the keyboard.
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_click(&self, _: Option<&NSEvent>) -> bool {
            true
        }

        /// Dragging something in it does not move the window.
        #[unsafe(method(mouseDownCanMoveWindow))]
        fn moves_window(&self) -> bool {
            false
        }

        #[unsafe(method(updateTrackingAreas))]
        fn update_tracking(&self) {
            // SAFETY: the same method of the class it is built on.
            unsafe { msg_send![super(self), updateTrackingAreas] }
            guarded((), || self.track());
        }

        #[unsafe(method(resetCursorRects))]
        fn reset_cursor_rects(&self) {
            self.with((), |own| self.addCursorRect_cursor(self.bounds(), &own.cursor.borrow()));
        }

        #[unsafe(method(drawNow:))]
        fn draw_now(&self, _: &AnyObject) {
            self.with((), |own| own.draws_now());
        }

        #[unsafe(method(mouseDown:))]
        fn left_down(&self, event: &NSEvent) {
            self.with((), |own| {
                // On a Mac that is how a mouse with one button does what the right one does.
                let is_right = event.modifierFlags().contains(NSEventModifierFlags::Control);
                own.mouse.is_turned.set(is_right);
                own.press(event, if is_right { MouseButton::Right } else { MouseButton::Left });
            });
        }

        #[unsafe(method(mouseUp:))]
        fn left_up(&self, event: &NSEvent) {
            self.with((), |own| own.release(event, if own.mouse.is_turned.take() { MouseButton::Right } else { MouseButton::Left }));
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_down(&self, event: &NSEvent) {
            self.with((), |own| own.press(event, MouseButton::Right));
        }

        #[unsafe(method(rightMouseUp:))]
        fn right_up(&self, event: &NSEvent) {
            self.with((), |own| own.release(event, MouseButton::Right));
        }

        #[unsafe(method(otherMouseDown:))]
        fn other_down(&self, event: &NSEvent) {
            if event.buttonNumber() == MIDDLE {
                self.with((), |own| own.press(event, MouseButton::Middle));
            }
        }

        #[unsafe(method(otherMouseUp:))]
        fn other_up(&self, event: &NSEvent) {
            if event.buttonNumber() == MIDDLE {
                self.with((), |own| own.release(event, MouseButton::Middle));
            }
        }

        #[unsafe(method(mouseMoved:))]
        fn moved(&self, event: &NSEvent) {
            self.with((), |own| own.moves(event));
        }

        #[unsafe(method(mouseDragged:))]
        fn dragged(&self, event: &NSEvent) {
            self.with((), |own| own.moves(event));
        }

        #[unsafe(method(rightMouseDragged:))]
        fn right_dragged(&self, event: &NSEvent) {
            self.with((), |own| own.moves(event));
        }

        #[unsafe(method(otherMouseDragged:))]
        fn other_dragged(&self, event: &NSEvent) {
            self.with((), |own| own.moves(event));
        }

        #[unsafe(method(mouseEntered:))]
        fn entered(&self, event: &NSEvent) {
            self.with((), |own| own.moves(event));
        }

        #[unsafe(method(mouseExited:))]
        fn left(&self, _: &NSEvent) {
            self.with((), |own| own.leaves());
        }

        #[unsafe(method(scrollWheel:))]
        fn wheel(&self, event: &NSEvent) {
            self.with((), |own| own.wheel(event));
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            self.with((), |own| own.key_down(event));
        }

        #[unsafe(method(keyUp:))]
        fn key_up(&self, event: &NSEvent) {
            self.with((), |own| {
                own.tell(Input::KeyUp { code: to_key(event.keyCode(), typed_by) });
            });
        }

        /// With Command held macOS looks here first, and may never come to `keyDown:`.
        #[unsafe(method(performKeyEquivalent:))]
        fn command(&self, event: &NSEvent) -> bool {
            self.with(false, |own| {
                let is_ours = event.r#type() == NSEventType::KeyDown && event.modifierFlags().contains(NSEventModifierFlags::Command);
                is_ours && own.key(event)
            })
        }

        #[unsafe(method(flagsChanged:))]
        fn flags_changed(&self, event: &NSEvent) {
            self.with((), |own| {
                let (code, flags) = (to_key(event.keyCode(), typed_by), event.modifierFlags().0);
                if let Some(flag) = flag_of(code) {
                    own.tell(if flags & flag != 0 { Input::Key { code, held: held(flags), repeats: false } } else { Input::KeyUp { code } });
                }
            });
        }
    }

    unsafe impl NSWindowDelegate for View {
        #[unsafe(method(windowShouldClose:))]
        fn should_close(&self, _: &NSWindow) -> bool {
            self.with((), |own| {
                if !own.gives_way() {
                    own.tell(Input::CloseWanted);
                }
            });
            false
        }

        #[unsafe(method(windowDidBecomeKey:))]
        fn became_key(&self, _: &NSNotification) {
            self.with((), |own| {
                own.tell(Input::Focus(true));
            });
        }

        #[unsafe(method(windowDidResignKey:))]
        fn resigned_key(&self, _: &NSNotification) {
            self.with((), |own| {
                own.stop_composing();
                own.tell(Input::Focus(false));
            });
        }

        #[unsafe(method(windowDidResize:))]
        fn resized(&self, _: &NSNotification) {
            self.with((), |own| own.has_moved());
        }

        #[unsafe(method(windowDidMove:))]
        fn moved_window(&self, _: &NSNotification) {
            self.with((), |own| own.has_moved());
        }

        #[unsafe(method(windowDidChangeScreen:))]
        fn changed_screen(&self, _: &NSNotification) {
            self.with((), |own| own.read_colors());
        }
    }

    unsafe impl NSTextInputClient for View {
        #[unsafe(method(insertText:replacementRange:))]
        unsafe fn insert(&self, text: &AnyObject, replaced: NSRange) {
            let text = text_of(text);
            self.with((), |own| own.insert(text, replaced));
        }

        /// Return, the arrows and so on. Those are only keys here.
        #[unsafe(method(doCommandBySelector:))]
        unsafe fn command_by_selector(&self, _: Sel) {}

        #[unsafe(method(setMarkedText:selectedRange:replacementRange:))]
        unsafe fn set_marked(&self, text: &AnyObject, chosen: NSRange, _replaced: NSRange) {
            let text = text_of(text);
            self.with((), |own| own.compose(text, chosen.location));
        }

        #[unsafe(method(unmarkText))]
        fn unmark(&self) {
            self.with((), |own| {
                let text = own.typing.marked.borrow().0.clone();
                own.insert(text, NOWHERE);
            });
        }

        #[unsafe(method(selectedRange))]
        fn selected(&self) -> NSRange {
            self.with(NOWHERE, |own| NSRange::new(BEFORE + own.typing.marked.borrow().1, 0))
        }

        #[unsafe(method(markedRange))]
        fn marked(&self) -> NSRange {
            self.with(NOWHERE, |own| {
                let marked = own.typing.marked.borrow();
                if marked.0.is_empty() { NOWHERE } else { NSRange::new(BEFORE, marked.0.encode_utf16().count()) }
            })
        }

        #[unsafe(method(hasMarkedText))]
        fn has_marked(&self) -> bool {
            self.with(false, |own| own.is_composing())
        }

        #[unsafe(method_id(attributedSubstringForProposedRange:actualRange:))]
        unsafe fn substring(&self, _: NSRange, _: NSRangePointer) -> Option<Retained<NSAttributedString>> {
            None
        }

        #[unsafe(method_id(validAttributesForMarkedText))]
        fn attributes(&self) -> Retained<NSArray<NSAttributedStringKey>> {
            NSArray::new()
        }

        /// The list of letters to choose from opens there.
        #[unsafe(method(firstRectForCharacterRange:actualRange:))]
        unsafe fn first_rect(&self, _: NSRange, _: NSRangePointer) -> NSRect {
            self.with(CGRect::ZERO, |own| {
                let (area, caret) = (own.area.get(), own.typing.caret.get().unwrap_or(Rect::EMPTY));
                super::super::kit::to_appkit(Rect::new(area.x + caret.x, area.y + caret.y, caret.w, caret.h))
            })
        }

        #[unsafe(method(characterIndexForPoint:))]
        fn index_at(&self, _: NSPoint) -> NSUInteger {
            NSNotFound as NSUInteger
        }
    }

    unsafe impl NSDraggingSource for View {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn operations(&self, _: &NSDraggingSession, _: NSDraggingContext) -> NSDragOperation {
            NSDragOperation::Copy
        }

        #[unsafe(method(draggingSession:endedAtPoint:operation:))]
        fn ended(&self, _: &NSDraggingSession, at: NSPoint, operation: NSDragOperation) {
            self.with((), |own| dragging::ended(own, at, operation));
        }
    }

    unsafe impl NSDraggingDestination for View {
        #[unsafe(method(draggingEntered:))]
        fn drag_entered(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            // Not what comes from this window itself.
            self.with(NSDragOperation::None, |own| {
                let is_own = info.draggingSource().is_some_and(|from| std::ptr::eq(&*from, own.view.as_ref() as &AnyObject));
                if is_own { NSDragOperation::None } else { NSDragOperation::Copy }
            })
        }

        #[unsafe(method(performDragOperation:))]
        fn drop_files(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            guarded(false, || dragging::dropped(self, info))
        }
    }
);

const MIDDLE: isize = 2;
const NOWHERE: NSRange = NSRange { location: NSNotFound as usize, length: 0 };
/// macOS believes that one letter is before the caret. Then it can ask to replace it, as it does when a key is held and an
/// accent is chosen for it.
const BEFORE: usize = 1;
const BACKSPACE: u32 = 0x08;

impl View {
    pub fn new(main: MainThreadMarker, handle: Handle) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(handle);
        // SAFETY: how every view is made.
        unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] }
    }

    pub fn handle(&self) -> Handle {
        *self.ivars()
    }

    fn with<T>(&self, otherwise: T, act: impl FnOnce(&Rc<Own>) -> T) -> T {
        match find(self.handle()) {
            Some(own) => guarded(otherwise, || act(&own)),
            None => otherwise,
        }
    }

    fn track(&self) {
        for old in self.trackingAreas().iter() {
            self.removeTrackingArea(&old);
        }
        let options = NSTrackingAreaOptions::MouseEnteredAndExited | NSTrackingAreaOptions::MouseMoved | NSTrackingAreaOptions::ActiveAlways | NSTrackingAreaOptions::InVisibleRect;
        // SAFETY: the view has the methods that this calls, and lives longer.
        let area = unsafe { NSTrackingArea::initWithRect_options_owner_userInfo(objc2::AnyThread::alloc(), CGRect::ZERO, options, Some(self), None) };
        self.addTrackingArea(&area);
    }
}

fn text_of(text: &AnyObject) -> String {
    let with_looks = text.downcast_ref::<NSAttributedString>().map(|text| text.string().to_string());
    with_looks.or_else(|| text.downcast_ref::<NSString>().map(NSString::to_string)).unwrap_or_default()
}

fn held(flags: usize) -> Modifiers {
    Modifiers { shift: flags & SHIFT != 0, ctrl: flags & COMMAND != 0, alt: flags & OPTION != 0 }
}

impl Own {
    fn at(&self, event: &NSEvent) -> (Point, Point) {
        let on_screen = on_screen(self, event);
        let area = self.area.get();
        (Point { x: on_screen.x - area.x, y: on_screen.y - area.y }, on_screen)
    }

    /// True when another window belongs to it, which then comes to the front.
    fn gives_way(&self) -> bool {
        let child = self.child();
        if let Some(child) = &child {
            super::activate(child.handle);
        }
        child.is_some()
    }

    fn press(&self, event: &NSEvent, button: MouseButton) {
        if self.gives_way() {
            return;
        }
        self.mouse.held.borrow_mut().push(button);
        let (at, on_screen) = self.at(event);
        let is_pen = event.subtype() == NSEventSubtype::TabletPoint;
        self.tell(Input::Press { button, at, on_screen, clicks: event.clickCount().max(1) as u32, is_pen });
    }

    fn release(&self, event: &NSEvent, button: MouseButton) {
        let was_held = {
            let mut held = self.mouse.held.borrow_mut();
            let at = held.iter().position(|other| *other == button);
            at.map(|at| held.remove(at)).is_some()
        };
        if !was_held {
            return;
        }
        let (at, on_screen) = self.at(event);
        self.tell(Input::Release { button, at, on_screen });
        // While it was held, nobody was told that the pointer went out.
        if !self.mouse.is_inside.get() && self.mouse.held.borrow().is_empty() {
            self.tell_leave();
        }
    }

    fn moves(&self, event: &NSEvent) {
        let (at, on_screen) = self.at(event);
        let (w, h) = self.size();
        let is_inside = Rect::new(0, 0, w, h).contains(at);
        self.mouse.is_inside.set(is_inside);
        if is_inside {
            // The rectangles for this only work in the window that has the keyboard.
            self.cursor.borrow().set();
        }
        if self.mouse.last.replace(Some(on_screen)) == Some(on_screen) || self.child().is_some() {
            return;
        }
        self.tell(Input::Move { at, on_screen });
    }

    fn leaves(&self) {
        self.mouse.is_inside.set(false);
        if self.mouse.held.borrow().is_empty() {
            self.tell_leave();
        }
    }

    fn tell_leave(&self) {
        self.mouse.last.set(None);
        self.tell(Input::Leave);
    }

    fn wheel(&self, event: &NSEvent) {
        let mut wheel = self.mouse.wheel.get();
        let steps = wheel.turn(event.scrollingDeltaY(), event.hasPreciseScrollingDeltas());
        self.mouse.wheel.set(wheel);
        if steps != 0 && self.child().is_none() {
            let (at, _) = self.at(event);
            self.tell(Input::Wheel { steps, at });
        }
    }

    /// Whether the key did something. macOS can bring the same one twice, and only the first counts.
    fn key(&self, event: &NSEvent) -> bool {
        let (before, answer) = self.typing.last_key.get();
        if before == event.timestamp() {
            return answer;
        }
        self.typing.last_key.set((event.timestamp(), true));
        if self.is_composing() || self.gives_way() {
            return false;
        }
        let code = to_key(event.keyCode(), typed_by);
        let answer = self.tell(Input::Key { code, held: held(event.modifierFlags().0), repeats: event.isARepeat() });
        self.typing.last_key.set((event.timestamp(), answer));
        answer
    }

    fn key_down(&self, event: &NSEvent) {
        // What is put together gets the keys first: Return ends it, and the arrows choose.
        if !self.is_composing() {
            if self.key(event) || event.modifierFlags().0 & (COMMAND | CONTROL) != 0 {
                return;
            }
            if self.typing.caret.get().is_none() {
                let text = event.characters().map(|text| text.to_string()).unwrap_or_default();
                if is_typed(&text) {
                    self.tell(Input::Text(text));
                }
                return;
            }
        }
        self.view.interpretKeyEvents(&NSArray::from_slice(&[event]));
    }

    fn is_composing(&self) -> bool {
        !self.typing.marked.borrow().0.is_empty()
    }

    fn compose(&self, text: String, caret: usize) {
        let was_composing = self.is_composing();
        // It counts halves of letters.
        let before = String::from_utf16_lossy(&text.encode_utf16().take(caret).collect::<Vec<_>>()).chars().count();
        self.typing.marked.replace((text.clone(), caret.min(text.encode_utf16().count())));
        if was_composing || !text.is_empty() {
            self.tell(Input::Composing(text, before));
        }
    }

    fn insert(&self, text: String, replaced: NSRange) {
        if self.is_composing() {
            self.compose(String::new(), 0);
        } else if replaced.location != NOWHERE.location {
            for _ in 0..replaced.length.min(BEFORE) {
                self.tell(Input::Key { code: BACKSPACE, held: Modifiers::default(), repeats: false });
            }
        }
        if is_typed(&text) {
            self.tell(Input::Text(text));
        }
    }

    /// What was put together until now is given up.
    pub fn stop_composing(&self) {
        if self.is_composing() {
            self.compose(String::new(), 0);
            if let Some(context) = self.view.inputContext() {
                context.discardMarkedText();
            }
        }
    }
}

thread_local! {
    static IS_WATCHED: Cell<bool> = const { Cell::new(false) };
}

/// While Command is held macOS keeps it for itself that another key was let go.
pub fn watch_keys() {
    if IS_WATCHED.replace(true) {
        return;
    }
    let block = RcBlock::new(|event: NonNull<NSEvent>| {
        // SAFETY: it is there while this runs.
        let up = unsafe { event.as_ref() };
        if up.modifierFlags().contains(NSEventModifierFlags::Command) {
            guarded((), || {
                if let Some(own) = find(Handle(up.windowNumber().max(0) as u64)) {
                    own.tell(Input::KeyUp { code: to_key(up.keyCode(), typed_by) });
                }
            });
        }
        event.as_ptr()
    });
    // SAFETY: it gives back the event that it got. It watches until the program ends.
    let watcher = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::KeyUp, &block) };
    // Without somebody who holds it, it stops.
    std::mem::forget(watcher);
}
