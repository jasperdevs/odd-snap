use super::focus;
use super::kit::{app, from_appkit, guarded, locked, main_thread, part_of, place_of, point_from_appkit, space, srgb, Alpha, Timer};
use super::rules::places::{tile_count, tiles, Area, Wheel};
use crate::events::{Handle, NO_WINDOW};
use crate::surface::{InCaptures, Input, Kind, Listener, Start};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{sel, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGColorSpace;
use objc2_foundation::{ns_string, NSObjectProtocol, NSRunLoop, NSRunLoopCommonModes, NSString};
use objc2_quartz_core::{CADisplayLink, CALayer, CATransaction};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::look::Color;
use oddsnap_core::readable::Readable;
use oddsnap_editor::{Cursor, MouseButton};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Instant;

mod cursor;
mod dragging;
mod flash;
mod glass;
mod readable;
mod view;

pub use dragging::{drag, files_in, take_files};
pub use flash::flash;
pub use glass::set_glass;
pub use readable::set_readable;
use view::{Panel, View};

/// Menus are at 101.
const ABOVE_MENUS: NSWindowLevel = 102;
const BELOW_MENUS: NSWindowLevel = 100;

struct Own {
    handle: Handle,
    start: Start,
    window: Retained<NSWindow>,
    /// What can take the keyboard only when it is asked to. None for a window with a title.
    panel: Option<Retained<Panel>>,
    view: Retained<View>,
    listener: Rc<Listener>,
    glass: glass::Behind,
    picture: Retained<CALayer>,
    tiles: RefCell<Vec<Option<Retained<CALayer>>>>,
    /// Of the inside, in pixels.
    area: Cell<Rect>,
    drawn: Cell<(i32, i32)>,
    colors: RefCell<Option<CFRetained<CGColorSpace>>>,
    timers: RefCell<BTreeMap<usize, Timer>>,
    drawing: Drawing,
    mouse: Mouse,
    typing: Typing,
    cursor: RefCell<Retained<NSCursor>>,
    readable: RefCell<Vec<Readable>>,
    /// Whether a program took what is dragged, once that is over.
    dragged: Cell<Option<bool>>,
    /// The windows that were open when a panel took the keyboard from another program.
    beside: RefCell<Option<Vec<isize>>>,
}

/// When to draw.
#[derive(Default)]
struct Drawing {
    is_wanted: Cell<bool>,
    link: RefCell<Option<Retained<CADisplayLink>>>,
    /// Before macOS 14.
    timer: RefCell<Option<Timer>>,
    last: Cell<Option<Instant>>,
}

#[derive(Default)]
struct Mouse {
    held: RefCell<Vec<MouseButton>>,
    /// The left button is the right one while Control is held, until it is let go.
    is_turned: Cell<bool>,
    last: Cell<Option<Point>>,
    is_inside: Cell<bool>,
    wheel: Cell<Wheel>,
}

#[derive(Default)]
struct Typing {
    caret: Cell<Option<Rect>>,
    /// Letters that are still put together, and the caret in them in halves of letters.
    marked: RefCell<(String, usize)>,
    /// The time of the last key and whether it did something. macOS can tell the same one twice.
    last_key: Cell<(f64, bool)>,
}

thread_local! {
    static OWN: RefCell<BTreeMap<u64, Rc<Own>>> = const { RefCell::new(BTreeMap::new()) };
}

/// For all windows that are open: whether captures leave them out.
static LEFT_OUT: Mutex<BTreeMap<u32, bool>> = Mutex::new(BTreeMap::new());
static KEEPS_OUT: AtomicBool = AtomicBool::new(false);

/// From any thread. `is_ours`: of this program, also when it is not made here.
pub fn is_left_out(number: u32, is_ours: bool) -> bool {
    locked(&LEFT_OUT).get(&number).copied().unwrap_or_else(|| is_ours && KEEPS_OUT.load(Ordering::SeqCst))
}

fn find(window: Handle) -> Option<Rc<Own>> {
    OWN.with_borrow(|own| own.get(&window.0).cloned())
}

fn all() -> Vec<Rc<Own>> {
    OWN.with_borrow(|own| own.values().cloned().collect())
}

/// Every window hears it.
pub fn tell_all(input: &Input) {
    for own in all() {
        if matches!(input, Input::Scaled(_)) {
            own.lay_out();
        }
        own.tell(input.clone());
    }
}

/// `are_other`: the monitors themselves, and not only the room beside the Dock. What covers a monitor stays as it is then: a
/// capture does not end because the Dock comes or goes.
pub fn screens_changed(are_other: bool) {
    for own in all() {
        own.lay_out();
        if are_other || own.start.kind != Kind::Cover {
            own.tell(Input::ScreensChanged);
        }
    }
}

pub fn is_own(window: Handle) -> bool {
    find(window).is_some()
}

impl Own {
    /// Nothing may be borrowed here: this can close the window and open others.
    fn tell(&self, input: Input) -> bool {
        guarded(false, || (self.listener)(self.handle, input))
    }

    fn size(&self) -> (i32, i32) {
        (self.area.get().w, self.area.get().h)
    }

    fn is_titled(&self) -> bool {
        self.panel.is_none()
    }

    fn owner(&self) -> Handle {
        if let Kind::Titled { owner, .. } = self.start.kind { owner } else { NO_WINDOW }
    }

    /// The one that belongs to it and takes the input first.
    fn child(&self) -> Option<Rc<Own>> {
        all().into_iter().find(|other| other.owner() == self.handle && (other.window.isVisible() || other.window.isMiniaturized()))
    }

    /// Where the window has to be for `area`, and where the view goes in it.
    fn frames(&self, area: Rect) -> (CGRect, CGRect) {
        let space = space();
        let inside = space.points(area);
        if self.is_titled() {
            let content = place_of(space.flipped(Area { w: inside.w.ceil(), h: inside.h.ceil(), x: inside.x.round(), y: inside.y.round() }));
            return (self.window.frameRectForContentRect(content), CGRect::new(CGPoint::ZERO, content.size));
        }
        let inside = space.flipped(inside);
        let outside = inside.whole();
        (place_of(outside), place_of(Area { x: inside.x - outside.x, y: inside.y - outside.y, ..inside }))
    }

    fn place(&self, area: Rect) {
        self.area.set(area);
        let (window, view) = self.frames(area);
        self.window.setFrame_display(window, false);
        self.view.setFrame(view);
        self.lay_out();
    }

    /// The picture starts at the left top, also while the window has another size. One color goes all over it.
    fn lay_out(&self) {
        let space = space();
        let bounds = self.view.bounds();
        let (w, h) = self.drawn.get();
        let size = CGSize::new(space.length(w), space.length(h));
        let place = if (w, h) == (0, 0) { bounds } else { CGRect::new(CGPoint::new(0.0, bounds.size.height - size.height), size) };
        without_movement(|| self.picture.setFrame(place));
        self.glass.lay_out(self);
    }

    /// The user or the system changed it.
    fn has_moved(&self) {
        if !self.is_titled() || self.window.isMiniaturized() {
            return;
        }
        let before = self.size();
        self.area.set(from_appkit(self.window.contentRectForFrameRect(self.window.frame())));
        self.lay_out();
        if self.size() != before {
            self.tell(Input::Resized(self.size().0, self.size().1));
        }
    }

    /// Pictures of the screen are in the colors of the monitor, and look the same again only when they are shown in those.
    fn read_colors(&self) {
        let colors = self.window.colorSpace().or_else(|| NSScreen::mainScreen(main_thread())?.colorSpace());
        let colors = colors.and_then(|colors| colors.CGColorSpace()).map(CFRetained::from).or_else(srgb);
        *self.colors.borrow_mut() = colors;
    }

    fn draw(&self, pixels: &[u32], size: (i32, i32), part: Rect) {
        if size.0 <= 0 || size.1 <= 0 || pixels.len() < size.0 as usize * size.1 as usize {
            return;
        }
        if self.size() != size {
            let now = self.area.get();
            self.place(Rect::new(now.x, now.y, size.0, size.1));
        }
        let is_new = self.drawn.replace(size) != size;
        if is_new {
            self.lay_out();
        }
        let space = space();
        let alpha = if self.start.blends { Alpha::Multiplied } else { Alpha::Ignored };
        let colors = self.colors.borrow();
        let mut kept = self.tiles.borrow_mut();
        without_movement(|| {
            if is_new {
                kept.drain(..).flatten().for_each(|tile| tile.removeFromSuperlayer());
                kept.resize_with(tile_count(size), || None);
            }
            let part = if self.glass.is_new() || is_new { Rect::new(0, 0, size.0, size.1) } else { part };
            // Before this it could have been one color.
            self.picture.setBackgroundColor(None);
            for (number, area) in tiles(size, part) {
                let picture = match self.glass.seen_through(pixels, size.0, area) {
                    Some(seen) => part_of(&seen, area.w, Rect::new(0, 0, area.w, area.h), alpha, colors.as_deref()),
                    None => part_of(pixels, size.0, area, alpha, colors.as_deref()),
                };
                let Some(picture) = picture else { continue };
                let tile = kept[number].get_or_insert_with(|| {
                    let tile = CALayer::new();
                    let place = Area { x: space.length(area.x), y: space.length(size.1 - area.bottom()), w: space.length(area.w), h: space.length(area.h) };
                    tile.setFrame(place_of(place));
                    self.picture.addSublayer(&tile);
                    tile
                });
                // SAFETY: a picture is what a layer can show.
                unsafe { tile.setContents(Some(as_object(&picture))) };
            }
        });
        self.drawing.last.set(Some(Instant::now()));
    }

    fn fill(&self, color: Color) {
        self.drawn.set((0, 0));
        self.lay_out();
        without_movement(|| {
            self.tiles.borrow_mut().drain(..).flatten().for_each(|tile| tile.removeFromSuperlayer());
            self.picture.setBackgroundColor(Some(&to_color(color).CGColor()));
        });
    }

    fn want_draw(&self) {
        if self.drawing.is_wanted.replace(true) || !self.window.isVisible() {
            return;
        }
        self.wait_for_monitor();
    }

    fn wait_for_monitor(&self) {
        let selector = sel!(displayLinkWithTarget:selector:);
        if !self.view.respondsToSelector(selector) {
            // Before macOS 14 nothing tells when the monitor shows a picture, so that is only counted.
            let between = 1000 / super::screen::refresh_rate_of(self.window.screen().as_deref()).max(1);
            let since = self.drawing.last.get().map_or(between, |last| last.elapsed().as_millis() as u32);
            let window = self.handle;
            let timer = Timer::new(between.saturating_sub(since), false, move || {
                if let Some(own) = find(window) {
                    own.draws_now();
                }
            });
            *self.drawing.timer.borrow_mut() = Some(timer);
            return;
        }
        let mut link = self.drawing.link.borrow_mut();
        let link = link.get_or_insert_with(|| {
            // SAFETY: the view has this method, and stops the link when the window goes.
            unsafe {
                let link = self.view.displayLinkWithTarget_selector(&self.view, sel!(drawNow:));
                link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes);
                link
            }
        });
        link.setPaused(false);
    }

    fn draws_now(&self) {
        if self.drawing.is_wanted.replace(false) && self.window.isVisible() {
            self.tell(Input::Draw);
        }
        // Only while somebody waits, or it would keep the computer awake for nothing.
        if !self.drawing.is_wanted.get() {
            if let Some(link) = &*self.drawing.link.borrow() {
                link.setPaused(true);
            }
        }
    }

    /// Of a monitor that is there, for captures.
    fn leave_out(&self) {
        let out = match self.start.in_captures {
            InCaptures::Always => false,
            InCaptures::Usually => KEEPS_OUT.load(Ordering::SeqCst),
            InCaptures::Never => true,
        };
        set_left_out(&self.window, out);
    }

    /// A panel goes away with `act`. What it took from another program goes back there.
    fn without_keyboard(&self, act: impl FnOnce()) {
        let known = self.beside.take();
        let had_it = self.window.isKeyWindow() || known.is_some() && !app().isActive();
        act();
        if had_it && !self.is_titled() {
            focus::give_back(known);
        }
    }

    fn lose_mouse(&self) {
        let had = !std::mem::take(&mut *self.mouse.held.borrow_mut()).is_empty();
        self.mouse.is_turned.set(false);
        if had {
            self.tell(Input::LostMouse);
        }
    }
}

fn set_left_out(window: &NSWindow, out: bool) {
    // SAFETY: only says who may see it.
    window.setSharingType(if out { NSWindowSharingType::None } else { NSWindowSharingType::ReadOnly });
    locked(&LEFT_OUT).insert(window.windowNumber() as u32, out);
}

fn as_object(picture: &objc2_core_graphics::CGImage) -> &AnyObject {
    picture.as_ref()
}

fn without_movement(act: impl FnOnce()) {
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    act();
    CATransaction::commit();
}

fn to_color(color: Color) -> Retained<NSColor> {
    let part = |value: u8| f64::from(value) / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(part(color.r), part(color.g), part(color.b), part(color.a))
}

/// On every desktop, also over a program that has the whole screen, and not one of the windows that the user walks through.
fn above_everything(window: &NSWindow, level: NSWindowLevel) {
    window.setLevel(level);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::IgnoresCycle | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    // Appears at once.
    window.setAnimationBehavior(NSWindowAnimationBehavior::None);
}

fn make_titled(kind: &Kind) -> Option<Retained<NSWindow>> {
    let Kind::Titled { title, smallest, largest, owner, is_on_top, is_tool } = kind else { return None };
    let mut style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable;
    if smallest != largest {
        style |= NSWindowStyleMask::Resizable;
    }
    // SAFETY: it is made as Apple says, and lives as long as somebody holds it because it is not released when it closes.
    let window = unsafe {
        let window = NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(main_thread()), CGRect::ZERO, style, NSBackingStoreType::Buffered, false);
        window.setReleasedWhenClosed(false);
        window
    };
    window.setTitle(&NSString::from_str(title));
    let points = |size: (i32, i32)| CGSize::new(space().length(size.0), space().length(size.1));
    window.setContentMinSize(points(*smallest));
    window.setContentMaxSize(points(*largest));
    let below = find(*owner).map_or(NSNormalWindowLevel, |owner| owner.window.level());
    window.setLevel(below.max(if *is_on_top { NSFloatingWindowLevel } else { NSNormalWindowLevel }));
    if *is_tool {
        window.setCollectionBehavior(NSWindowCollectionBehavior::Transient | NSWindowCollectionBehavior::IgnoresCycle);
    }
    window.setTabbingMode(NSWindowTabbingMode::Disallowed);
    Some(window)
}

pub fn open(start: Start, listener: Rc<Listener>) -> Option<Handle> {
    let main = main_thread();
    let (window, panel) = match make_titled(&start.kind) {
        Some(window) => (window, None),
        None => {
            let panel = Panel::new(main, start.kind == Kind::Cover);
            let window = Retained::into_super(panel.clone());
            above_everything(&window, ABOVE_MENUS);
            (Retained::into_super(window), Some(panel))
        }
    };
    let handle = Handle(u64::try_from(window.windowNumber()).ok().filter(|number| *number > 0)?);
    if panel.is_some() {
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setHasShadow(false);
    } else if start.blends {
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
    }
    // Saying this at all also gives the mouse to parts that are see-through.
    window.setIgnoresMouseEvents(start.is_click_through);
    let view = View::new(main, handle);
    let content = window.contentView()?;
    content.addSubview(&view);
    if panel.is_none() {
        view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
    }
    view.setWantsLayer(true);
    if start.right_to_left {
        view.setUserInterfaceLayoutDirection(NSUserInterfaceLayoutDirection::RightToLeft);
    }
    let picture = CALayer::new();
    view.layer()?.addSublayer(&picture);
    window.setDelegate(Some(ProtocolObject::from_ref(&*view)));
    window.makeFirstResponder(Some(&view));
    let area = start.area;
    let own = Rc::new(Own {
        handle,
        start,
        window,
        panel,
        view,
        listener,
        glass: glass::Behind::default(),
        picture,
        tiles: RefCell::default(),
        area: Cell::new(area),
        drawn: Cell::new((0, 0)),
        colors: RefCell::new(None),
        timers: RefCell::default(),
        drawing: Drawing::default(),
        mouse: Mouse::default(),
        typing: Typing::default(),
        cursor: RefCell::new(NSCursor::arrowCursor()),
        readable: RefCell::default(),
        dragged: Cell::new(None),
        beside: RefCell::default(),
    });
    own.place(area);
    own.read_colors();
    own.leave_out();
    view::watch_keys();
    OWN.with_borrow_mut(|all| all.insert(handle.0, own));
    Some(handle)
}

pub fn close(window: Handle) {
    let Some(own) = find(window) else { return };
    for other in all().into_iter().filter(|other| other.owner() == window) {
        close(other.handle);
    }
    // One of those could have closed this one.
    if OWN.with_borrow_mut(|all| all.remove(&window.0)).is_none() {
        return;
    }
    own.timers.borrow_mut().clear();
    own.drawing.timer.replace(None);
    if let Some(link) = own.drawing.link.take() {
        link.invalidate();
    }
    own.window.setDelegate(None);
    if let Some(parent) = own.window.parentWindow() {
        parent.removeChildWindow(&own.window);
    }
    own.without_keyboard(|| own.window.close());
    locked(&LEFT_OUT).remove(&(window.0 as u32));
    own.tell(Input::Gone);
}

pub fn show(window: Handle, activates: bool) {
    let Some(own) = find(window) else { return };
    // Its colors depend on the monitor that it is on.
    own.read_colors();
    if activates {
        activate(window);
    } else {
        own.window.orderFrontRegardless();
    }
    // Before it is seen, macOS would show it together with its owner.
    if let Some(owner) = find(own.owner()).filter(|owner| owner.window.isVisible()) {
        // SAFETY: both are windows of this program, and neither is the parent of the other yet.
        unsafe { owner.window.addChildWindow_ordered(&own.window, NSWindowOrderingMode::Above) };
    }
    if own.drawing.is_wanted.get() {
        own.wait_for_monitor();
    }
}

pub fn hide(window: Handle) {
    if let Some(own) = find(window) {
        if let Some(parent) = own.window.parentWindow() {
            parent.removeChildWindow(&own.window);
        }
        own.without_keyboard(|| own.window.orderOut(None));
        if let Some(link) = &*own.drawing.link.borrow() {
            link.setPaused(true);
        }
        own.drawing.timer.replace(None);
    }
}

pub fn draw(window: Handle, pixels: &[u32], size: (i32, i32), part: Rect) {
    if let Some(own) = find(window) {
        own.draw(pixels, size, part);
    }
}

pub fn want_draw(window: Handle) {
    if let Some(own) = find(window) {
        own.want_draw();
    }
}

pub fn fill(window: Handle, color: Color) {
    if let Some(own) = find(window) {
        own.fill(color);
    }
}

pub fn add_shadow(window: Handle) {
    if let Some(own) = find(window) {
        own.window.setHasShadow(true);
    }
}

pub fn set_opacity(window: Handle, opacity: f32) {
    if let Some(own) = find(window) {
        own.window.setAlphaValue(opacity.clamp(0.0, 1.0).into());
    }
}

pub fn place(window: Handle, area: Rect) {
    let Some(own) = find(window) else { return };
    let before = own.size();
    own.place(area);
    if own.size() != before {
        own.tell(Input::Resized(area.w, area.h));
    }
}

pub fn area(window: Handle) -> Rect {
    find(window).map_or(Rect::EMPTY, |own| own.area.get())
}

pub fn frame(scale: f32, can_be_sized: bool) -> [i32; 4] {
    let mut style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable;
    if can_be_sized {
        style |= NSWindowStyleMask::Resizable;
    }
    let inside = CGRect::new(CGPoint::ZERO, CGSize::new(400.0, 400.0));
    let outside = NSWindow::frameRectForContentRect_styleMask(inside, style, main_thread());
    let pixels = |points: f64| (points * f64::from(scale)).round() as i32;
    let side = pixels(-outside.origin.x);
    [side, pixels(outside.origin.y + outside.size.height - 400.0), side, pixels(-outside.origin.y)]
}

pub fn scale(_window: Handle) -> f32 {
    space().factor as f32
}

pub fn activate(window: Handle) {
    let Some(own) = find(window) else { return };
    if let Some(child) = own.child() {
        return activate(child.handle);
    }
    if let Some(panel) = &own.panel {
        panel.can_take_keyboard(true);
    }
    if own.window.isMiniaturized() {
        own.window.deminiaturize(None);
    }
    let known = come_to_front();
    if known.is_some() && own.panel.is_some() {
        own.beside.replace(known);
    }
    own.window.makeKeyAndOrderFront(None);
}

pub fn can_take_keyboard(window: Handle) -> bool {
    find(window).is_some_and(|own| own.window.canBecomeKeyWindow())
}

/// Takes the keyboard from the program that has it. What came for this in macOS 14 only asks that program for it. Gives the
/// windows that were open before, or None when OddSnap had it already.
pub fn come_to_front() -> Option<Vec<isize>> {
    let known = focus::takes();
    let app = app();
    // SAFETY: an old method of every NSApplication that takes a yes or no.
    let () = unsafe { objc2::msg_send![&app, activateIgnoringOtherApps: true] };
    known
}

pub fn raise(window: Handle) {
    if let Some(own) = find(window).filter(|own| own.window.isVisible()) {
        own.window.orderFrontRegardless();
    }
}

pub fn set_title(window: Handle, title: &str) {
    if let Some(own) = find(window) {
        own.window.setTitle(&NSString::from_str(title));
    }
}

pub fn color_title(window: Handle, color: Color, is_dark: bool) {
    let Some(own) = find(window).filter(|own| own.is_titled()) else { return };
    own.window.setTitlebarAppearsTransparent(true);
    own.window.setBackgroundColor(Some(&to_color(color)));
    own.window.setAppearance(appearance(is_dark).as_deref());
}

pub fn appearance(is_dark: bool) -> Option<Retained<NSAppearance>> {
    NSAppearance::appearanceNamed(if is_dark { ns_string!("NSAppearanceNameDarkAqua") } else { ns_string!("NSAppearanceNameAqua") })
}

pub fn set_cursor(window: Handle, cursor: Option<Cursor>) {
    let Some(own) = find(window) else { return };
    let cursor = cursor::of(cursor);
    let before = own.cursor.replace(cursor.clone());
    if before != cursor {
        own.window.invalidateCursorRectsForView(&own.view);
        if own.mouse.is_inside.get() {
            cursor.set();
        }
    }
}

pub fn set_caret(window: Handle, caret: Option<Rect>) {
    let Some(own) = find(window) else { return };
    let before = own.typing.caret.replace(caret);
    if caret.is_none() && before.is_some() {
        own.stop_composing();
    } else if before != caret {
        if let Some(context) = own.view.inputContext() {
            context.invalidateCharacterCoordinates();
        }
    }
}

pub fn set_timer(window: Handle, which: usize, milliseconds: u32) {
    let Some(own) = find(window) else { return };
    let timer = Timer::new(milliseconds, false, move || {
        if let Some(own) = find(window) {
            // It is over, so it is gone before anybody hears of it and starts it anew.
            let over = own.timers.borrow_mut().remove(&which);
            own.tell(Input::Timer(which));
            drop(over);
        }
    });
    own.timers.borrow_mut().insert(which, timer);
}

pub fn next_frame(window: Handle, which: usize) {
    let rate = find(window).map_or(60, |own| super::screen::refresh_rate_of(own.window.screen().as_deref()));
    set_timer(window, which, 1000 / rate.max(1));
}

pub fn stop_timer(window: Handle, which: usize) {
    if let Some(own) = find(window) {
        own.timers.borrow_mut().remove(&which);
    }
}

pub fn keep_out(keeps: bool) {
    KEEPS_OUT.store(keeps, Ordering::SeqCst);
    all().iter().for_each(|own| own.leave_out());
    look_at_others();
}

/// The windows of the settings are not made here, but are kept out too. Also called when one of them is opened.
pub fn look_at_others() {
    let keeps = KEEPS_OUT.load(Ordering::SeqCst);
    let wanted = if keeps { NSWindowSharingType::None } else { NSWindowSharingType::ReadOnly };
    for window in app().windows().iter() {
        let number = window.windowNumber() as u32;
        // The symbol in the menu bar is a window too, and is not one that anybody wants to hide.
        if !locked(&LEFT_OUT).contains_key(&number) && window.styleMask().contains(NSWindowStyleMask::Titled) {
            window.setSharingType(wanted);
        }
    }
}

/// Nothing has to be hidden: macOS leaves out what it is told.
pub fn hide_from_picture() -> Vec<Handle> {
    Vec::new()
}

pub fn show_again(_windows: &[Handle]) {}

pub fn can_blend() -> bool {
    true
}

/// A menu or a question took the mouse, so nobody hears that its buttons are let go.
pub fn lose_mouse(window: Handle) {
    if let Some(own) = find(window) {
        own.lose_mouse();
    }
}

/// While this is there, menus or questions are above the windows of OddSnap.
pub struct Lowered(Vec<(Retained<NSWindow>, NSWindowLevel)>);

impl Lowered {
    fn to(level: NSWindowLevel) -> Self {
        let above = all().into_iter().map(|own| (own.window.clone(), own.window.level())).filter(|(_, now)| *now > level);
        let above: Vec<_> = above.collect();
        above.iter().for_each(|(window, _)| window.setLevel(level));
        Self(above)
    }

    pub fn below_menus() -> Self {
        Self::to(BELOW_MENUS)
    }

    pub fn below_questions() -> Self {
        Self::to(NSFloatingWindowLevel)
    }
}

impl Drop for Lowered {
    fn drop(&mut self) {
        self.0.iter().for_each(|(window, level)| window.setLevel(*level));
    }
}

/// The window and its view, for what of macOS opens beside one.
pub fn below(at: Point) -> Option<(Retained<NSView>, Point)> {
    let mut own = all();
    // Those above everything first.
    own.sort_by_key(|own| -own.window.level());
    let own = own.into_iter().find(|own| own.window.isVisible() && own.area.get().contains(at))?;
    let area = own.area.get();
    Some((Retained::into_super(own.view.clone()), Point { x: at.x - area.x, y: at.y - area.y }))
}

fn on_screen(own: &Own, event: &NSEvent) -> Point {
    let at = event.locationInWindow();
    point_from_appkit(own.window.convertPointToScreen(at))
}
