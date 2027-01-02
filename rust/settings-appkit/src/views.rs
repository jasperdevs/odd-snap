//! Classes that AppKit has to call: what it asks goes to functions of ours.

use crate::later::{guarded, later};
use crate::places::Area;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{define_class, ffi, msg_send, sel, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, Message};
use objc2_app_kit::*;
use objc2_foundation::{NSArray, NSInteger, NSNotification, NSObject, NSPoint, NSRect, NSSize, NSString};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// `kept` lives as long as `by`. AppKit itself keeps no targets and delegates.
pub fn keep(by: &AnyObject, kept: &AnyObject) {
    // Another object of the same class takes its place: a control has one target and one delegate.
    let key = std::ptr::from_ref(kept.class()).cast();
    // SAFETY: both are objects, and the key is never read.
    unsafe {
        ffi::objc_setAssociatedObject(
            std::ptr::from_ref(by).cast_mut(),
            key,
            std::ptr::from_ref(kept).cast_mut(),
            ffi::OBJC_ASSOCIATION_RETAIN_NONATOMIC,
        );
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Box<dyn Fn()>]
    struct Listener;

    impl Listener {
        #[unsafe(method(act:))]
        fn act(&self, _: Option<&AnyObject>) {
            guarded(|| self.ivars()());
        }
    }
);

/// The target and what to call. `of` keeps it.
fn listener(of: &AnyObject, mtm: MainThreadMarker, run: impl Fn() + 'static) -> (Retained<Listener>, Sel) {
    let run = Rc::new(run);
    let this = Listener::alloc(mtm).set_ivars(Box::new(move || {
        let run = run.clone();
        later(move || run());
    }));
    // SAFETY: NSObject has nothing else to start.
    let made: Retained<Listener> = unsafe { msg_send![super(this), init] };
    keep(of, &made);
    (made, sel!(act:))
}

/// When the user changed or pressed it.
pub fn on_act(control: &NSControl, run: impl Fn() + 'static) {
    let (target, action) = listener(control, control.mtm(), run);
    // SAFETY: the target has this method, and lives as long as the control.
    unsafe {
        control.setTarget(Some(&target));
        control.setAction(Some(action));
    }
}

/// The same, and gives the control. It must not be in `run` itself: it keeps `run`, and both would stay forever.
pub fn on_use<T: Message + AsRef<NSControl> + 'static>(control: &Retained<T>, run: impl Fn(&T) + 'static) {
    let of = Weak::from(&**control);
    on_act((**control).as_ref(), move || {
        if let Some(control) = of.load() {
            run(&control);
        }
    });
}

pub fn on_item(item: &NSMenuItem, run: impl Fn() + 'static) {
    let (target, action) = listener(item, item.mtm(), run);
    // SAFETY: as above.
    unsafe {
        item.setTarget(Some(&target));
        item.setAction(Some(action));
    }
}

pub fn on_tool(item: &NSToolbarItem, run: impl Fn() + 'static) {
    let (target, action) = listener(item, item.mtm(), run);
    // SAFETY: as above.
    unsafe {
        item.setTarget(Some(&target));
        item.setAction(Some(action));
    }
}

type Place = Rc<dyn Fn(NSSize)>;
type Dropped = Rc<dyn Fn(&str, NSPoint)>;

#[derive(Default)]
pub struct RoomParts {
    place: RefCell<Option<Place>>,
    dropped: RefCell<Option<Dropped>>,
}

define_class!(
    /// Counts from its top, and gives everything in it its place itself.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = RoomParts]
    pub struct Room;

    impl Room {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: NSSize) {
            let is_new = self.frame().size != size;
            // SAFETY: the same method of NSView.
            let _: () = unsafe { msg_send![super(self), setFrameSize: size] };
            if is_new {
                self.setNeedsLayout(true);
            }
        }

        #[unsafe(method(layout))]
        fn layout(&self) {
            // SAFETY: the same method of NSView.
            let _: () = unsafe { msg_send![super(self), layout] };
            let place = self.ivars().place.borrow().clone();
            if let Some(place) = place {
                guarded(|| place(self.bounds().size));
            }
        }

        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            self.allows(info)
        }

        #[unsafe(method(draggingUpdated:))]
        fn dragging_updated(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            self.allows(info)
        }

        #[unsafe(method(performDragOperation:))]
        fn perform_drag_operation(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            let dropped = self.ivars().dropped.borrow().clone();
            let what = dropped.zip(dragged(info));
            let is_taken = what.is_some();
            if let Some((dropped, id)) = what {
                let at = self.convertPoint_fromView(info.draggingLocation(), None);
                later(move || dropped(&id, at));
            }
            is_taken
        }
    }
);

impl Room {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(RoomParts::default());
        // SAFETY: the usual start of a view.
        unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] }
    }

    /// `place` runs whenever the size is another one, and after `setNeedsLayout`.
    pub fn set_place(&self, place: impl Fn(NSSize) + 'static) {
        self.ivars().place.replace(Some(Rc::new(place)));
        self.setNeedsLayout(true);
    }

    /// Takes what `DragButton` and the lists give, and says where it was let go.
    pub fn take_drops(&self, dropped: impl Fn(&str, NSPoint) + 'static) {
        self.ivars().dropped.replace(Some(Rc::new(dropped)));
        self.registerForDraggedTypes(&NSArray::from_slice(&[&*kind_of_drag()]));
    }

    fn allows(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
        let takes = self.ivars().dropped.borrow().is_some() && dragged(info).is_some();
        if takes { NSDragOperation::Move } else { NSDragOperation::None }
    }
}

/// Only for these windows, so no other program gets it.
fn kind_of_drag() -> Retained<NSString> {
    NSString::from_str("com.oddsnap.settings.item")
}

fn dragged(info: &ProtocolObject<dyn NSDraggingInfo>) -> Option<String> {
    // From another window it would be something else with the same name.
    info.draggingSource()?;
    Some(info.draggingPasteboard().stringForType(&kind_of_drag())?.to_string())
}

fn to_drag(id: &str) -> Retained<NSPasteboardItem> {
    let item = NSPasteboardItem::new();
    item.setString_forType(&NSString::from_str(id), &kind_of_drag());
    item
}

pub fn ns(area: Area) -> NSRect {
    NSRect::new(NSPoint::new(area.x, area.y), NSSize::new(area.w.max(0.0), area.h.max(0.0)))
}

/// The edge that can be seen goes there. Some controls have a shadow around it.
pub fn put(view: &NSView, area: Area) {
    let frame = view.frameForAlignmentRect(ns(area));
    // The page gets its places again after every change, also while someone selects text in a field that does not move.
    if view.frame() != frame {
        view.setFrame(frame);
    }
}

/// How large a control wants to be.
pub fn size_of(view: &NSView) -> (f64, f64) {
    let size = view.fittingSize();
    (size.width.ceil(), size.height.ceil())
}

/// Whether the pointer went so far with its button down that it is a drag. Else the button is up again.
pub fn is_drag(view: &NSView, down: &NSEvent) -> bool {
    let from = down.locationInWindow();
    let Some(window) = view.window() else { return false };
    while let Some(event) = window.nextEventMatchingMask(NSEventMask::LeftMouseUp | NSEventMask::LeftMouseDragged) {
        if event.r#type() == NSEventType::LeftMouseUp {
            return false;
        }
        let now = event.locationInWindow();
        if (now.x - from.x).abs() >= 5.0 || (now.y - from.y).abs() >= 5.0 {
            return true;
        }
    }
    false
}

/// What it looks like now, for under the pointer while it is dragged.
pub fn picture_of(view: &NSView) -> Option<Retained<NSImage>> {
    let bounds = view.bounds();
    let bits = view.bitmapImageRepForCachingDisplayInRect(bounds)?;
    view.cacheDisplayInRect_toBitmapImageRep(bounds, &bits);
    let image = NSImage::initWithSize(NSImage::alloc(), bounds.size);
    image.addRepresentation(&bits);
    Some(image)
}

/// Starts to drag it. `source` hears how it ends.
pub fn drag(view: &NSView, what: &ProtocolObject<dyn NSPasteboardWriting>, event: &NSEvent, source: &ProtocolObject<dyn NSDraggingSource>) {
    let item = NSDraggingItem::initWithPasteboardWriter(NSDraggingItem::alloc(), what);
    let picture = picture_of(view);
    // SAFETY: the contents are an image.
    unsafe { item.setDraggingFrame_contents(view.bounds(), picture.as_deref().map(AsRef::as_ref)) };
    view.beginDraggingSessionWithItems_event_source(&NSArray::from_slice(&[&*item]), event, source);
}

define_class!(
    /// A button that can be dragged to a `Room`.
    #[unsafe(super(NSButton, NSControl, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = RefCell<String>]
    pub struct DragButton;

    impl DragButton {
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            guarded(|| {
                self.highlight(true);
                let is_drag = is_drag(self, event);
                self.highlight(false);
                if is_drag {
                    let item = to_drag(&self.ivars().borrow());
                    drag(self, ProtocolObject::from_ref(&*item), event, ProtocolObject::from_ref(self));
                } else if self.isEnabled() {
                    // SAFETY: a button takes any sender.
                    unsafe { self.performClick(None) };
                }
            });
        }
    }

    unsafe impl NSObjectProtocol for DragButton {}

    unsafe impl NSDraggingSource for DragButton {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn operations(&self, _: &NSDraggingSession, context: NSDraggingContext) -> NSDragOperation {
            if context == NSDraggingContext::WithinApplication { NSDragOperation::Move } else { NSDragOperation::None }
        }
    }
);

impl DragButton {
    pub fn new(mtm: MainThreadMarker, id: &str) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(RefCell::new(id.to_owned()));
        // SAFETY: the usual start of a view.
        unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] }
    }
}

/// What a list shows, and what can be done with it.
pub trait Rows {
    fn count(&self) -> usize;
    fn height(&self, n: usize) -> f64;
    fn view(&self, n: usize) -> Retained<NSView>;
    fn can_choose(&self, _n: usize) -> bool {
        true
    }
    /// Also when it was not the user.
    fn chosen(&self, _n: usize) {}
    /// After a right click. The menu is empty.
    fn fill_menu(&self, _menu: &NSMenu, _n: usize) {}
    fn dragged(&self, _n: usize) -> Option<String> {
        None
    }
    /// Before the row with this number, or after the last one.
    fn takes(&self, _id: &str, _before: usize) -> bool {
        false
    }
    fn dropped(&self, _id: &str, _before: usize) {}
    /// Up is -1. False when it cannot move at all.
    fn moved(&self, _n: usize, _way: isize) -> bool {
        false
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Rc<dyn Rows>]
    struct Source;

    unsafe impl NSObjectProtocol for Source {}

    unsafe impl NSControlTextEditingDelegate for Source {}

    unsafe impl NSTableViewDataSource for Source {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn count(&self, _: &NSTableView) -> NSInteger {
            guarded(|| self.ivars().count() as NSInteger)
        }

        #[unsafe(method_id(tableView:pasteboardWriterForRow:))]
        fn writer(&self, _: &NSTableView, row: NSInteger) -> Option<Retained<ProtocolObject<dyn NSPasteboardWriting>>> {
            guarded(|| Some(ProtocolObject::from_retained(to_drag(&self.ivars().dragged(usize::try_from(row).ok()?)?))))
        }

        #[unsafe(method(tableView:validateDrop:proposedRow:proposedDropOperation:))]
        fn validate(&self, _: &NSTableView, info: &ProtocolObject<dyn NSDraggingInfo>, row: NSInteger, how: NSTableViewDropOperation) -> NSDragOperation {
            let takes = how == NSTableViewDropOperation::Above
                && guarded(|| dragged(info).is_some_and(|id| self.ivars().takes(&id, usize::try_from(row).unwrap_or(0))));
            if takes { NSDragOperation::Move } else { NSDragOperation::None }
        }

        #[unsafe(method(tableView:acceptDrop:row:dropOperation:))]
        fn accept(&self, _: &NSTableView, info: &ProtocolObject<dyn NSDraggingInfo>, row: NSInteger, _: NSTableViewDropOperation) -> bool {
            let (id, rows) = (dragged(info), self.ivars().clone());
            let is_taken = id.is_some();
            if let Some(id) = id {
                later(move || rows.dropped(&id, usize::try_from(row).unwrap_or(0)));
            }
            is_taken
        }
    }

    unsafe impl NSTableViewDelegate for Source {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn view(&self, _: &NSTableView, _: Option<&NSTableColumn>, row: NSInteger) -> Option<Retained<NSView>> {
            guarded(|| usize::try_from(row).ok().filter(|n| *n < self.ivars().count()).map(|n| self.ivars().view(n)))
        }

        #[unsafe(method(tableView:heightOfRow:))]
        fn height(&self, _: &NSTableView, row: NSInteger) -> f64 {
            // Zero is no height for a row, and AppKit says so with an exception.
            guarded(|| usize::try_from(row).ok().filter(|n| *n < self.ivars().count()).map_or(1.0, |n| self.ivars().height(n))).max(1.0)
        }

        #[unsafe(method(tableView:shouldSelectRow:))]
        fn can_choose(&self, _: &NSTableView, row: NSInteger) -> bool {
            guarded(|| usize::try_from(row).is_ok_and(|n| self.ivars().can_choose(n)))
        }

        #[unsafe(method(tableViewSelectionDidChange:))]
        fn chosen(&self, about: &NSNotification) {
            guarded(|| {
                let table = about.object().and_then(|table| table.downcast::<NSTableView>().ok());
                if let Some(n) = table.and_then(|table| usize::try_from(table.selectedRow()).ok()) {
                    self.ivars().chosen(n);
                }
            });
        }
    }
);

define_class!(
    #[unsafe(super(NSTableView, NSControl, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Rc<dyn Rows>]
    pub struct List;

    impl List {
        #[unsafe(method_id(menuForEvent:))]
        fn menu_for(&self, event: &NSEvent) -> Option<Retained<NSMenu>> {
            guarded(|| {
                let at = self.convertPoint_fromView(event.locationInWindow(), None);
                let n = usize::try_from(self.rowAtPoint(at)).ok()?;
                let menu = NSMenu::new(self.mtm());
                menu.setAutoenablesItems(false);
                self.ivars().fill_menu(&menu, n);
                (menu.numberOfItems() > 0).then_some(menu)
            })
        }

        /// Comes here from the control in the row that has the keyboard.
        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            const UP: u16 = 126;
            const DOWN: u16 = 125;
            let way = match event.keyCode() {
                UP => -1,
                DOWN => 1,
                _ => 0,
            };
            let all = NSEventModifierFlags::Option | NSEventModifierFlags::Command | NSEventModifierFlags::Control | NSEventModifierFlags::Shift;
            let is_mine = way != 0 && event.modifierFlags() & all == NSEventModifierFlags::Option;
            let is_moved = is_mine && guarded(|| {
                let first = self.window().and_then(|window| window.firstResponder()).and_then(|first| first.downcast::<NSView>().ok());
                let row = first.and_then(|first| usize::try_from(self.rowForView(&first)).ok());
                row.is_some_and(|n| self.ivars().moved(n, way))
            });
            if !is_moved {
                // SAFETY: the same method of the list.
                let _: () = unsafe { msg_send![super(self), keyDown: event] };
            }
        }
    }
);

impl List {
    /// One column and nothing around it. `drags` when its rows can move.
    pub fn new(mtm: MainThreadMarker, rows: Rc<dyn Rows>, drags: bool) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(rows.clone());
        // SAFETY: the usual start of a view.
        let list: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        let column = NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm), &NSString::from_str("all"));
        column.setResizingMask(NSTableColumnResizingOptions::AutoresizingMask);
        list.addTableColumn(&column);
        list.setColumnAutoresizingStyle(NSTableViewColumnAutoresizingStyle::LastColumnOnlyAutoresizingStyle);
        list.setHeaderView(None);
        list.setIntercellSpacing(NSSize::new(0.0, 0.0));
        list.setBackgroundColor(&NSColor::clearColor());
        list.setAllowsEmptySelection(true);
        list.setAllowsMultipleSelection(false);
        list.setRowSizeStyle(NSTableViewRowSizeStyle::Custom);
        let source = Source::alloc(mtm).set_ivars(rows);
        // SAFETY: NSObject has nothing else to start, and the list keeps it.
        unsafe {
            let source: Retained<Source> = msg_send![super(source), init];
            keep(&list, &source);
            list.setDataSource(Some(ProtocolObject::from_ref(&*source)));
            list.setDelegate(Some(ProtocolObject::from_ref(&*source)));
        }
        if drags {
            list.registerForDraggedTypes(&NSArray::from_slice(&[&*kind_of_drag()]));
            // The others make room where it will land, and the page scrolls at its edges by itself.
            list.setDraggingDestinationFeedbackStyle(NSTableViewDraggingDestinationFeedbackStyle::Gap);
            list.setDraggingSourceOperationMask_forLocal(NSDragOperation::Move, true);
            list.setDraggingSourceOperationMask_forLocal(NSDragOperation::None, false);
        }
        list
    }
}

/// What someone does in a text. Those that are missing do nothing.
#[derive(Default)]
pub struct Typing {
    pub changed: Option<Rc<dyn Fn()>>,
    pub ended: Option<Rc<dyn Fn()>>,
    /// A key that means more than a letter. True when that was all.
    pub command: Option<Box<dyn Fn(Sel) -> bool>>,
    /// Tab goes to the next control, also from text over more than one line.
    pub tab_leaves: bool,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Typing]
    struct Typist;

    unsafe impl NSObjectProtocol for Typist {}

    unsafe impl NSControlTextEditingDelegate for Typist {
        #[unsafe(method(controlTextDidChange:))]
        fn field_changed(&self, _: &NSNotification) {
            tell(&self.ivars().changed);
        }

        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn field_command(&self, _: &NSControl, _: &NSTextView, command: Sel) -> bool {
            guarded(|| self.ivars().command.as_ref().is_some_and(|run| run(command)))
        }
    }

    unsafe impl NSTextFieldDelegate for Typist {}

    unsafe impl NSSearchFieldDelegate for Typist {}

    unsafe impl NSTextDelegate for Typist {
        #[unsafe(method(textDidChange:))]
        fn changed(&self, _: &NSNotification) {
            tell(&self.ivars().changed);
        }

        #[unsafe(method(textDidEndEditing:))]
        fn ended(&self, _: &NSNotification) {
            tell(&self.ivars().ended);
        }
    }

    unsafe impl NSTextViewDelegate for Typist {
        #[unsafe(method(textView:doCommandBySelector:))]
        fn command(&self, view: &NSTextView, command: Sel) -> bool {
            guarded(|| {
                let next = command == sel!(insertTab:);
                if self.ivars().tab_leaves && (next || command == sel!(insertBacktab:)) {
                    if let Some(window) = view.window() {
                        if next { window.selectKeyViewFollowingView(view) } else { window.selectKeyViewPrecedingView(view) }
                    }
                    return true;
                }
                self.ivars().command.as_ref().is_some_and(|run| run(command))
            })
        }
    }
);

fn tell(run: &Option<Rc<dyn Fn()>>) {
    if let Some(run) = run.clone() {
        later(move || run());
    }
}

fn typist(of: &AnyObject, mtm: MainThreadMarker, typing: Typing) -> Retained<Typist> {
    let this = Typist::alloc(mtm).set_ivars(typing);
    // SAFETY: NSObject has nothing else to start.
    let made: Retained<Typist> = unsafe { msg_send![super(this), init] };
    keep(of, &made);
    made
}

pub fn on_typing(field: &NSTextField, typing: Typing) {
    let made = typist(field, field.mtm(), typing);
    // SAFETY: it lives as long as the field.
    unsafe { field.setDelegate(Some(ProtocolObject::from_ref(&*made))) };
}

pub fn on_writing(text: &NSTextView, typing: Typing) {
    let made = typist(text, text.mtm(), typing);
    text.setDelegate(Some(ProtocolObject::from_ref(&*made)));
}

/// What a window tells.
#[derive(Default)]
pub struct WindowParts {
    /// False when it stays open.
    pub closes: Option<Box<dyn Fn() -> bool>>,
    pub closed: Option<Rc<dyn Fn()>>,
    pub left: Option<Rc<dyn Fn()>>,
    /// The buttons at the top of the window, by their names.
    pub tools: Vec<(Retained<NSString>, Option<Retained<NSToolbarItem>>)>,
}

pub struct Watched {
    parts: WindowParts,
    is_gone: Cell<bool>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Watched]
    pub struct Watcher;

    unsafe impl NSObjectProtocol for Watcher {}

    unsafe impl NSWindowDelegate for Watcher {
        #[unsafe(method(windowShouldClose:))]
        fn should_close(&self, _: &NSWindow) -> bool {
            guarded(|| self.ivars().parts.closes.as_ref().is_none_or(|closes| closes()))
        }

        #[unsafe(method(windowWillClose:))]
        fn will_close(&self, _: &NSNotification) {
            // It can come twice.
            if !self.ivars().is_gone.replace(true) {
                if let Some(closed) = self.ivars().parts.closed.clone() {
                    guarded(|| closed());
                }
            }
        }

        #[unsafe(method(windowDidResignKey:))]
        fn did_resign(&self, _: &NSNotification) {
            crate::keys::stop();
            tell(&self.ivars().parts.left);
        }
    }

    unsafe impl NSToolbarDelegate for Watcher {
        #[unsafe(method_id(toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:))]
        fn tool(&self, _: &NSToolbar, name: &NSString, _: bool) -> Option<Retained<NSToolbarItem>> {
            self.ivars().parts.tools.iter().find(|(other, _)| **other == *name).and_then(|(_, item)| item.clone())
        }

        #[unsafe(method_id(toolbarDefaultItemIdentifiers:))]
        fn usual_tools(&self, _: &NSToolbar) -> Retained<NSArray<NSString>> {
            self.names()
        }

        #[unsafe(method_id(toolbarAllowedItemIdentifiers:))]
        fn all_tools(&self, _: &NSToolbar) -> Retained<NSArray<NSString>> {
            self.names()
        }
    }
);

impl Watcher {
    /// The window keeps it.
    pub fn watch(window: &NSWindow, parts: WindowParts) -> Retained<Self> {
        let this = Self::alloc(window.mtm()).set_ivars(Watched { parts, is_gone: Cell::new(false) });
        // SAFETY: NSObject has nothing else to start.
        let made: Retained<Self> = unsafe { msg_send![super(this), init] };
        keep(window, &made);
        window.setDelegate(Some(ProtocolObject::from_ref(&*made)));
        made
    }

    fn names(&self) -> Retained<NSArray<NSString>> {
        self.ivars().parts.tools.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>().into_iter().collect()
    }
}

/// A view as what every view is, to keep it.
pub fn as_view<T: Message + AsRef<NSView>>(view: &T) -> Retained<NSView> {
    view.as_ref().retain()
}
