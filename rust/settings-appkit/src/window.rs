//! The window itself, its side and its pages. There is one at a time.

use crate::controls::{has_value, Piece};
use crate::dialogs::{ask, choose_folder};
use crate::history::{self, Gallery};
use crate::keys;
use crate::later::{later, Timer};
use crate::look::{announce, high, set_dark, set_text, Ink, Look};
use crate::page::{At, Built, ControlView, Maker};
use crate::places::{first_size, grown, Area};
use crate::side::{Side, WIDTH};
use crate::views::{ns, on_tool, put, Room, Watcher, WindowParts};
use crate::visits::Visits;
use crate::wave::Bars;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::{ns_string, NSArray, NSPoint, NSRect, NSSize, NSString};
use oddsnap_core::preview_buttons::Button;
use oddsnap_languages::Texts;
use oddsnap_pages::{ask as question, pages, search, words, App, Concern, Control, Found, Hit, Kind, Row, Saving, Setting, Value, Values};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// What went wrong, for the log of the app.
pub type Error = String;

/// The narrowest page.
const PAGE: f64 = 484.0;
const LOWEST: f64 = 440.0;
/// How long a slider has to rest before it is saved.
const SLIDER_RESTS: f64 = 0.25;
/// How long someone has to stop typing before it is saved.
const TYPED: f64 = 0.45;
/// How long the frame around what was looked for is there.
const MARKED: f64 = 1.2;

pub struct Start {
    pub app: Rc<dyn App>,
    /// Not borrowed while the app is called.
    pub values: Rc<RefCell<Values>>,
    /// The title of a page in English. `None` is the first.
    pub page: Option<&'static str>,
    pub version: String,
    /// `None` follows the Mac.
    pub dark: Option<bool>,
}

pub struct Window {
    pub start: Start,
    pub window: Retained<NSWindow>,
    pub look: Cell<Look>,
    /// Where the pages are.
    room: Retained<Room>,
    side: RefCell<Option<Side>>,
    /// Back and forward.
    ways: Retained<NSToolbarItemGroup>,
    visits: RefCell<Visits>,
    built: RefCell<HashMap<usize, Rc<Built>>>,
    page: Cell<usize>,
    language: Cell<&'static str>,
    /// The button of a preview that gets another place.
    pub picked: Cell<Option<Button>>,
    found: RefCell<Vec<Found>>,
    /// The captures, once someone looked at them.
    pub history: RefCell<Option<Rc<Gallery>>>,
    /// What could not be saved, above the page. Hidden when there is nothing.
    problem: RefCell<Option<Retained<NSTextField>>>,
    /// Runs while someone types.
    typing: RefCell<Option<Timer>>,
    /// The slider that moved and is not saved yet, and when it will be.
    slid: Cell<Option<(usize, At)>>,
    sliding: RefCell<Option<Timer>>,
    mark: RefCell<Option<(Retained<NSBox>, Timer)>>,
    /// What the button that plays the sound shows.
    pub wave: RefCell<Option<Bars>>,
    pub wave_timer: RefCell<Option<Timer>>,
}

thread_local! {
    static OPEN: RefCell<Option<Rc<Window>>> = const { RefCell::new(None) };
}

fn current() -> Option<Rc<Window>> {
    OPEN.with_borrow(Clone::clone)
}

/// For what the controls call: they never keep the window alive.
pub fn with(run: impl FnOnce(&Window)) {
    if let Some(window) = current() {
        run(&window);
    }
}

pub fn main_thread() -> Result<MainThreadMarker, Error> {
    MainThreadMarker::new().ok_or_else(|| "Windows can only be opened on the main thread.".to_owned())
}

/// A program without a window of its own does not come to the front by itself.
pub fn to_front(here: MainThreadMarker) {
    // What came for this in macOS 14 only asks the program in front, so the window would stay behind it.
    #[expect(deprecated, reason = "the new one does something else")]
    NSApplication::sharedApplication(here).activateIgnoringOtherApps(true);
}

/// Shows the window, or the page in the window that is open already. The program needs a main menu, or nothing hears the
/// shortcuts to copy and paste.
/// The screen with the pointer. A new window opens there.
pub fn pointed_screen(here: MainThreadMarker) -> Option<Retained<NSScreen>> {
    let at = NSEvent::mouseLocation();
    let has_it = |screen: &Retained<NSScreen>| {
        let (from, size) = (screen.frame().origin, screen.frame().size);
        (from.x..=from.x + size.width).contains(&at.x) && (from.y..=from.y + size.height).contains(&at.y)
    };
    NSScreen::screens(here).to_vec().into_iter().find(has_it).or_else(|| NSScreen::mainScreen(here))
}

pub fn open(start: Start) -> Result<(), Error> {
    let here = main_thread()?;
    if let Some(window) = current() {
        if let Some(page) = start.page {
            window.go_to_page(page);
        }
        window.window.deminiaturize(None);
        to_front(here);
        window.window.makeKeyAndOrderFront(None);
        return Ok(());
    }
    let page = start.page.and_then(|title| pages().iter().position(|page| page.title == title)).unwrap_or(0);
    let window = Window::new(start, here);
    OPEN.set(Some(window.clone()));
    window.fill(page);
    // By hand, because `center` takes the main screen for a window that was never shown.
    if let Some(screen) = pointed_screen(here) {
        let (free, size) = (screen.visibleFrame(), window.window.frame().size);
        // As macOS has it: a little above the middle.
        let (x, y) = ((free.size.width - size.width) / 2.0, (free.size.height - size.height) * 0.75);
        window.window.setFrameOrigin(NSPoint::new((free.origin.x + x).round(), (free.origin.y + y).round()));
    }
    // Not the field to search in, which would be the first.
    if let Some(side) = &*window.side.borrow() {
        window.window.setInitialFirstResponder(Some(&side.list));
    }
    to_front(here);
    window.window.makeKeyAndOrderFront(None);
    // By now it is known how high the bar of the window is.
    later(|| with(Window::place));
    Ok(())
}

pub fn close() {
    if let Some(window) = current() {
        window.keep_texts();
        window.window.close();
    }
}

/// The number of the window, for dialogs of the app that belong to it.
pub fn handle() -> Option<u64> {
    u64::try_from(current()?.window.windowNumber()).ok()
}

/// Something is different that the window did not do itself: a setting, a fact, an install, or a text of the app.
pub fn refresh() {
    with(Window::refresh);
}

/// The view of the whole window, for pictures of it.
#[doc(hidden)]
pub fn whole() -> Option<Retained<NSView>> {
    let content = current()?.window.contentView()?;
    // SAFETY: this is the main thread.
    Some(unsafe { content.superview() }.unwrap_or(content))
}

fn look_of(values: &Values, texts: &Texts, here: MainThreadMarker) -> Look {
    Look { here, scale: values.number("UiScale").clamp(0.8, 1.4), turn: texts.language.right_to_left }
}

/// Back and forward, next to each other.
fn ways(here: MainThreadMarker, texts: &Texts) -> Retained<NSToolbarItemGroup> {
    let half = |name: &str, symbol: &str, back: bool| {
        let item = NSToolbarItem::initWithItemIdentifier(NSToolbarItem::alloc(here), &NSString::from_str(symbol));
        let name = NSString::from_str(&texts.translate(name));
        item.setImage(NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(symbol), Some(&name)).as_deref());
        item.setLabel(&name);
        item.setToolTip(Some(&name));
        item.setBordered(true);
        item.setAutovalidates(false);
        on_tool(&item, move || with(|window| window.go(back)));
        item
    };
    let group = NSToolbarItemGroup::initWithItemIdentifier(NSToolbarItemGroup::alloc(here), ns_string!("oddsnap.ways"));
    group.setSubitems(&NSArray::from_retained_slice(&[half("Back", "chevron.backward", true), half("Next", "chevron.forward", false)]));
    group.setNavigational(true);
    group.setAutovalidates(false);
    group
}

impl Window {
    fn new(start: Start, here: MainThreadMarker) -> Rc<Self> {
        let texts = start.app.texts();
        let look = look_of(&start.values.borrow(), &texts, here);
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable
            | NSWindowStyleMask::FullSizeContentView;
        let free = pointed_screen(here).map_or(NSSize::new(1280.0, 720.0), |screen| screen.visibleFrame().size);
        let (width, height) = first_size((free.width, free.height), look.scale);
        let area = ns(Area::new(0.0, 0.0, width, height));
        // SAFETY: the window is not released when it closes, because we have it.
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(here), area, style, NSBackingStoreType::Buffered, false);
            window.setReleasedWhenClosed(false);
            window
        };
        window.setTabbingMode(NSWindowTabbingMode::Disallowed);
        // Once a window has a first place for the keyboard, macOS no longer finds the order for Tab by itself.
        window.setAutorecalculatesKeyViewLoop(true);
        window.setCollectionBehavior(NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::MoveToActiveSpace);
        set_dark(&window, start.dark);
        let ways = ways(here, &texts);
        // SAFETY: the name is one of the system.
        let line = NSString::from_str(&unsafe { NSToolbarSidebarTrackingSeparatorItemIdentifier }.to_string());
        let parts = WindowParts {
            closes: Some(Box::new(|| {
                with(Window::keep_texts);
                true
            })),
            closed: Some(Rc::new(closed)),
            tools: vec![(line, None), (NSString::from_str("oddsnap.ways"), Some(Retained::into_super(ways.clone())))],
            ..WindowParts::default()
        };
        let watcher = Watcher::watch(&window, parts);
        let toolbar = NSToolbar::initWithIdentifier(NSToolbar::alloc(here), ns_string!("oddsnap.pages"));
        toolbar.setDelegate(Some(objc2::runtime::ProtocolObject::from_ref(&*watcher)));
        toolbar.setAllowsUserCustomization(false);
        toolbar.setDisplayMode(NSToolbarDisplayMode::IconOnly);
        window.setToolbarStyle(NSWindowToolbarStyle::Unified);
        window.setToolbar(Some(&toolbar));
        let room = Room::new(here);
        room.set_place(|_| with(Window::place));
        Rc::new(Self {
            start,
            window,
            look: Cell::new(look),
            room,
            side: RefCell::new(None),
            ways,
            visits: RefCell::default(),
            built: RefCell::default(),
            page: Cell::new(0),
            language: Cell::new(""),
            picked: Cell::new(None),
            found: RefCell::default(),
            history: RefCell::new(None),
            problem: RefCell::new(None),
            typing: RefCell::new(None),
            slid: Cell::new(None),
            sliding: RefCell::new(None),
            mark: RefCell::new(None),
            wave: RefCell::new(None),
            wave_timer: RefCell::new(None),
        })
    }

    pub fn texts(&self) -> Rc<Texts> {
        self.start.app.texts()
    }

    pub fn values(&self) -> std::cell::Ref<'_, Values> {
        self.start.values.borrow()
    }

    /// Everything, in the language and the size that are set.
    fn fill(&self, page: usize) {
        keys::stop();
        let texts = self.texts();
        let here = self.window.mtm();
        let look = look_of(&self.values(), &texts, here);
        let by = look.scale / self.look.replace(look).scale;
        self.language.set(texts.language.code);
        self.found.take();
        self.history.replace(None);
        self.wave.take();
        self.mark.take();
        for (_, built) in self.built.take() {
            built.scroll.removeFromSuperview();
        }
        for view in self.room.subviews() {
            view.removeFromSuperview();
        }
        let problem = look.label("", 11.0, false, Ink::Danger);
        problem.setHidden(true);
        self.room.addSubview(&problem);
        self.problem.replace(Some(problem));

        let side = Side::new(look, &texts, &self.start.version);
        let split = NSSplitViewController::new(here);
        let holds = |view: &NSView| {
            let holder = NSViewController::new(here);
            holder.setView(view);
            holder
        };
        let first = NSSplitViewItem::sidebarWithViewController(&holds(&side.room));
        let wide = WIDTH * look.scale;
        first.setMinimumThickness(wide);
        first.setMaximumThickness(wide);
        first.setCanCollapse(false);
        let second = NSSplitViewItem::splitViewItemWithViewController(&holds(&self.room));
        second.setMinimumThickness(PAGE * look.scale);
        split.addSplitViewItem(&first);
        split.addSplitViewItem(&second);
        let (before, is_zoomed) = (self.window.frame(), self.window.isZoomed());
        self.window.setContentViewController(Some(&split));
        let least = NSSize::new(wide + PAGE * look.scale, LOWEST * look.scale);
        self.window.setContentMinSize(least);
        // It takes the size of what is in it otherwise.
        self.window.setFrame_display(if by == 1.0 || is_zoomed { before } else { self.grown(before, by, least) }, true);
        self.side.replace(Some(side));
        self.show_page(page);
    }

    fn grown(&self, now: NSRect, by: f64, least: NSSize) -> NSRect {
        let Some(free) = self.window.screen().map(|screen| screen.visibleFrame()) else { return now };
        let area = |of: NSRect| Area::new(of.origin.x, of.origin.y, of.size.width, of.size.height);
        let new = grown(area(now), by, (least.width, least.height), area(free));
        NSRect::new(NSPoint::new(new.x, new.y), NSSize::new(new.w, new.h))
    }

    /// Under the bar of the window, and under the problem when there is one.
    pub fn top(&self) -> f64 {
        let bar = self.room.safeAreaInsets().top;
        let problem = self.problem.borrow();
        let Some(problem) = problem.as_ref().filter(|problem| !problem.isHidden()) else { return bar };
        let (edge, gap) = (24.0 * self.look.get().scale, 8.0 * self.look.get().scale);
        let width = (self.room.bounds().size.width - 2.0 * edge).max(1.0);
        let height = high(problem, width);
        put(problem, Area::new(edge, bar + gap / 2.0, width, height));
        bar + gap / 2.0 + height + gap
    }

    fn place(&self) {
        let bounds = self.room.bounds();
        let Some(built) = self.shown_page() else { return };
        let history = self.history.borrow().clone().filter(|_| self.is_history());
        match history {
            Some(history) => history.place(self),
            None => {
                // The page goes on under the bar of the window, but not under the problem.
                let has_problem = self.problem.borrow().as_ref().is_some_and(|problem| !problem.isHidden());
                let top = if has_problem { self.top() } else { 0.0 };
                built.scroll.setFrame(ns(Area::new(0.0, top, bounds.size.width, (bounds.size.height - top).max(1.0))));
            }
        }
        built.place();
        if let Some(side) = &*self.side.borrow() {
            side.room.setNeedsLayout(true);
        }
    }

    pub fn shown_page(&self) -> Option<Rc<Built>> {
        self.built.borrow().get(&self.page.get()).cloned()
    }

    pub fn go_to_page(&self, title: &str) {
        let p = pages().iter().position(|page| page.title == title).unwrap_or(0);
        if p != self.page.get() || self.shown_page().is_none() {
            self.show_page(p);
        }
    }

    /// The one that is marked in the list.
    pub fn chose_page(&self) {
        let chosen = self.side.borrow().as_ref().and_then(|side| side.marked());
        if let Some(p) = chosen.filter(|p| *p != self.page.get()) {
            self.show_page(p);
            if let Some(built) = self.shown_page() {
                built.to_top();
            }
        }
    }

    pub fn is_history(&self) -> bool {
        history::is_there(self.page.get())
    }

    /// Back or forward.
    fn go(&self, back: bool) {
        let to = self.visits.borrow_mut().go(back);
        if let Some(p) = to {
            self.show_page(p);
        }
    }

    fn show_page(&self, p: usize) {
        keys::stop();
        // What cannot be saved now is said above the next page.
        self.say_problem("");
        self.keep_texts();
        self.picked.set(None);
        self.page.set(p);
        self.visits.borrow_mut().open(p);
        self.start.app.opened(Some(pages()[p].title));
        let is_built = self.built.borrow().contains_key(&p);
        if !is_built {
            self.build(p);
        }
        for (other, built) in &*self.built.borrow() {
            built.scroll.setHidden(*other != p);
        }
        if let Some(history) = &*self.history.borrow() {
            history.set_shown(history::is_there(p));
        }
        let texts = self.texts();
        self.window.setTitle(&NSString::from_str(&texts.translate(pages()[p].title)));
        if let Some(side) = &*self.side.borrow() {
            side.mark(p);
        }
        for (n, half) in self.ways.subitems().iter().enumerate() {
            half.setEnabled(self.visits.borrow().can_go(n == 0));
        }
        self.refresh();
        self.place();
        if history::is_there(p) {
            self.history_shown();
        }
    }

    fn build(&self, p: usize) {
        let app = &self.start.app;
        let texts = self.texts();
        let built = Rc::new(Maker { look: self.look.get(), texts: &texts, more: &|more| app.more(more), p }.page(&pages()[p]));
        self.room.addSubview(&built.scroll);
        self.built.borrow_mut().insert(p, built.clone());
        if history::is_there(p) {
            self.start_history(&self.room);
        }
    }

    pub fn unfold(&self, p: usize, fold: &'static str) {
        let built = self.built.borrow().get(&p).cloned();
        if let Some(built) = built {
            built.unfold(fold, None);
        }
    }

    /// Where the cursor is.
    pub fn add_tag(&self, p: usize, at: At, tag: &str) {
        let built = self.built.borrow().get(&p).cloned();
        if let Some(view) = built.as_ref().and_then(|built| built.control(at)) {
            view.piece.put_tag(tag);
            self.changed(p, at);
        }
    }

    /// Someone types in it. It is saved a little later.
    pub fn written(&self, p: usize, at: At) {
        let built = self.built.borrow().get(&p).cloned();
        if let Some(view) = built.as_ref().and_then(|built| built.control(at)) {
            view.piece.show_example(&self.texts());
        }
        self.typing.replace(Some(Timer::after(TYPED, || with(|window| window.keep_written(false)))));
    }

    /// It is saved, and heard, when it rests. The number follows at once.
    pub fn moved_slider(&self, p: usize, at: At) {
        let built = self.built.borrow().get(&p).cloned();
        if let Some(view) = built.as_ref().and_then(|built| built.control(at)) {
            if let Some(number) = view.piece.value(&self.shown(view.control)) {
                view.piece.show(&view.control.kind, &number);
            }
        }
        self.slid.set(Some((p, at)));
        self.sliding.replace(Some(Timer::after(SLIDER_RESTS, || with(|window| window.keep_slider()))));
    }

    fn keep_slider(&self) {
        self.sliding.take();
        if let Some((p, at)) = self.slid.take() {
            self.changed(p, at);
        }
    }

    /// The button that takes a shortcut away.
    pub fn cleared(&self, p: usize, at: At) {
        let setting = self.built.borrow().get(&p).and_then(|built| built.control(at)).map(|view| view.control.setting);
        if let Some(Setting::Shortcut(tool)) = setting {
            keys::stop();
            self.clear_shortcut(tool);
        }
    }

    pub fn pressed(&self, p: usize, at: At) {
        let Some(control) = self.built.borrow().get(&p).and_then(|built| built.control(at)).map(|view| view.control) else { return };
        let app = &self.start.app;
        match &control.kind {
            Kind::Link(address) => app.open_web(address),
            Kind::Shortcut => {
                if let Setting::Shortcut(tool) = control.setting {
                    self.hear(tool);
                }
            }
            Kind::Folder(_) => {
                let old = self.values().read(control.setting);
                let owner = handle().unwrap_or(0);
                if let Ok(Some(folder)) = choose_folder(owner, old.as_str().unwrap_or("")) {
                    self.change(|values| values.write(control.setting, json!(folder)));
                }
            }
            Kind::Button { action, later, questions, .. } => {
                let state = app.button(action);
                let asks = if state.label == later.len() { &questions[..] } else { &[] };
                let asks = asks.iter().map(|q| question(q, &self.texts(), &[&state.about])).collect();
                self.ask(asks, true, move |window| {
                    let mut done = false;
                    window.change(|values| {
                        done = values.act(action);
                        done
                    });
                    if !done {
                        window.start.app.act(action);
                    }
                    window.refresh();
                });
            }
            _ => {}
        }
    }

    pub fn ask(&self, questions: Vec<[String; 4]>, danger: bool, then: impl FnOnce(&Window) + 'static) {
        ask(&self.window, questions, danger, move || with(then));
    }

    /// Writes what the control shows. Nothing when that is what is set already.
    pub fn changed(&self, p: usize, at: At) {
        let built = self.built.borrow().get(&p).cloned();
        let Some(setting) = built.as_ref().and_then(|built| built.control(at)).map(|view| view.control.setting) else { return };
        let before = self.values().read(setting);
        self.keep(p, |view| view.at == at);
        let next = self.values().next_after(setting).filter(|_| self.values().read(setting) != before);
        let Some(built) = self.shown_page().filter(|_| next.is_some()) else { return };
        let view = built.controls().find(|view| Some(view.control.setting) == next && view.is_shown.get());
        if let Some(first) = view.and_then(|view| view.piece.first()) {
            self.focus(first);
        }
    }

    /// Reads all of them before it saves one: after that, every control shows what is saved.
    fn keep(&self, p: usize, wanted: impl Fn(&ControlView) -> bool) {
        let Some(built) = self.built.borrow().get(&p).cloned() else { return };
        let (mut new, mut changed) = (Vec::new(), None);
        for view in built.controls().filter(|view| has_value(view.control) && wanted(view)) {
            let old = self.shown(view.control);
            if let Some(value) = view.piece.value(&old).filter(|value| *value != old) {
                new.push((view.control.setting, value));
                changed.get_or_insert(title(p, view));
            }
        }
        if new.is_empty() {
            // What was typed can be no value, and then the old one comes back.
            return self.refresh();
        }
        let app = self.start.app.clone();
        let (what, mut is_kept) = (changed.unwrap_or(words::SETTINGS), true);
        self.change_of(what, |values| {
            // One that cannot be saved does not stop the others.
            new.into_iter().fold(false, |any, (setting, value)| {
                any | match setting {
                    Setting::Key(key) if setting.is_secret() => {
                        let is_new = values.set_secret(key, value.as_str().unwrap_or(""), app.secrets());
                        is_kept &= is_new;
                        is_new
                    }
                    setting => values.write(setting, value),
                }
            })
        });
        if !is_kept {
            self.not_saved(what);
        }
    }

    /// The value of a setting. A secret that cannot be read is empty, and stays until there is a new one.
    fn shown(&self, control: &Control) -> Value {
        let values = self.values();
        match control.setting {
            Setting::Key(key) if control.setting.is_secret() => json!(values.secret(key, self.start.app.secrets()).unwrap_or_default()),
            setting => values.read(setting),
        }
    }

    /// Saves what `edit` does, or takes it back.
    pub fn change(&self, edit: impl FnOnce(&mut Values) -> bool) {
        self.change_of(words::SETTINGS, edit);
    }

    /// `what` is changed, in English.
    fn change_of(&self, what: &str, edit: impl FnOnce(&mut Values) -> bool) {
        let mut new = self.values().clone();
        if edit(&mut new) {
            match self.start.app.save(&mut new) {
                Saving::Done => {
                    self.start.values.replace(new);
                    self.say_problem("");
                }
                Saving::Failed => self.not_saved(what),
                Saving::Asks => {}
            }
        }
        self.refresh();
    }

    fn not_saved(&self, what: &str) {
        let texts = self.texts();
        self.say_problem(&texts.format(words::NOT_SAVED, &[(&*texts.translate(what)).into()]));
    }

    /// Above the page. Nothing takes it away.
    fn say_problem(&self, text: &str) {
        let Some(problem) = self.problem.borrow().clone() else { return };
        if problem.stringValue().to_string() == text {
            return;
        }
        set_text(&problem, text);
        problem.setHidden(text.is_empty());
        announce(&self.window, text);
        self.place();
    }

    /// Text is written when the keyboard leaves it, which does not happen when the window or the page goes away.
    fn keep_texts(&self) {
        self.keep_slider();
        self.keep_written(true);
    }

    /// Not the numbers while someone still writes: half of one is another number.
    fn keep_written(&self, with_numbers: bool) {
        self.typing.take();
        // What is hidden has nothing in it, and that is not a value.
        self.keep(self.page.get(), |view| view.is_filled.get() && view.piece.is_text() && (with_numbers || !matches!(view.piece, Piece::Number { .. })));
    }

    /// Fills, shows and hides everything on the page that is open. It is quick enough to do after every change.
    pub fn refresh(&self) {
        let texts = self.texts();
        let scale = look_of(&self.values(), &texts, self.window.mtm()).scale;
        if texts.language.code != self.language.get() || scale != self.look.get().scale {
            return self.fill(self.page.get());
        }
        if let Some(built) = self.shown_page() {
            self.fill_page(&built, &texts);
            self.draw_wave();
            built.changed();
        }
        self.history_follows();
    }

    fn fill_page(&self, built: &Built, texts: &Texts) {
        let here = self.start.app.here();
        let holds = |rule: &oddsnap_pages::Rule| rule.holds(&self.values(), &here);
        built.controls().for_each(|view| view.is_filled.set(false));
        for group in &built.groups {
            group.is_shown.set(holds(&group.group.shown));
            for row in group.rows.iter().filter(|_| group.is_shown.get()) {
                row.is_shown.set(holds(&row.row.shown));
                if !row.is_shown.get() {
                    continue;
                }
                let says = self.says(row.row, texts, &here);
                built.describe(row, &says);
                for view in &row.controls {
                    let is_whole = crate::page::is_button(row.row);
                    let is_shown = is_whole || holds(&view.control.shown);
                    view.is_shown.set(is_shown);
                    view.piece.set_shown(is_shown);
                    self.fill_control(view, holds(&view.control.enabled), texts);
                    view.is_filled.set(true);
                }
                if let Some(list) = &row.list {
                    list.fill(self);
                }
            }
        }
    }

    fn says(&self, row: &Row, texts: &Texts, here: &oddsnap_pages::Here) -> String {
        if let Some(says) = row.live.and_then(|name| self.start.app.live(name)) {
            return says;
        }
        // The folder is what there is to say about it.
        if let [Control { kind: Kind::Folder(_), setting, .. }] = row.controls[..] {
            return self.values().read(setting).as_str().unwrap_or("").to_owned();
        }
        texts.translate(row.says(&self.values(), here)).into_owned()
    }

    fn fill_control(&self, view: &ControlView, mut is_enabled: bool, texts: &Texts) {
        let control = view.control;
        match &control.kind {
            Kind::Shortcut => {
                if let (Setting::Shortcut(tool), Piece::Shortcut { keys, clear }) = (control.setting, &view.piece) {
                    self.show_shortcut(keys, tool);
                    clear.setHidden(!view.is_shown.get() || self.values().shortcut(tool).1 == 0);
                }
            }
            Kind::Button { label, action, later, .. } => {
                let state = self.start.app.button(action);
                is_enabled &= state.enabled;
                if !label.is_empty() {
                    let label = state.label.checked_sub(1).and_then(|n| later.get(n)).unwrap_or(label);
                    view.piece.set_title(&texts.translate(label));
                }
            }
            // Someone still moves it.
            Kind::Slider { .. } if self.slid.get().is_some() => {}
            _ if has_value(control) => {
                view.piece.show(&control.kind, &self.shown(control));
                view.piece.show_example(texts);
            }
            _ => {}
        }
        view.piece.set_enabled(is_enabled);
    }

    // Shortcuts

    /// The next keys are the shortcut of the tool.
    pub fn hear(&self, tool: &'static str) {
        let Some(built) = self.shown_page() else { return };
        let of_row = built.controls().find_map(|view| match (&view.piece, view.control.setting) {
            (Piece::Shortcut { keys: button, .. }, Setting::Shortcut(of)) if of == tool => Some(button.clone()),
            _ => None,
        });
        let Some(button) = of_row.or_else(|| built.lists().find_map(|list| list.keys_of(tool))) else { return };
        let of = button.clone();
        let back = move || with(|window| window.show_shortcut(&of, tool));
        keys::hear(&button, &self.texts().translate(words::PRESS_KEYS), back, move |modifiers, key| {
            later(move || with(|window| window.set_shortcut(tool, modifiers, key)));
        });
    }

    fn set_shortcut(&self, tool: &'static str, modifiers: u32, key: u32) {
        let concerns = self.values().concerns(tool, modifiers, key);
        let texts = self.texts();
        let questions: Result<Vec<_>, _> = concerns.iter().map(|concern| concern.question(modifiers, key, &texts)).collect();
        match questions {
            Err((title, text)) => self.start.app.tell(title, text),
            Ok(questions) => self.ask(questions, false, move |window| {
                window.change(|values| {
                    for concern in &concerns {
                        if let Concern::UsedBy(other, _) = concern {
                            values.set_shortcut(other, 0, 0);
                        }
                    }
                    values.write(Setting::Shortcut(tool), json!([modifiers, key]))
                });
            }),
        }
    }

    // Search

    pub fn look_for(&self) {
        let side = self.side.borrow();
        let Some(side) = &*side else { return };
        let query = side.search.stringValue().to_string();
        if side.query.replace(query.clone()) == query {
            return;
        }
        // It finds nothing for a single letter.
        if query.trim().chars().count() < 2 {
            self.found.take();
            if side.is_found() {
                side.show_pages();
                side.mark(self.page.get());
            }
            return;
        }
        let found = search(&query, &self.texts(), &self.values(), &self.start.app.here());
        side.show_found(&found);
        self.found.replace(found);
    }

    /// Goes to the one that is marked in the list.
    pub fn go_to_found(&self) {
        let hit = {
            let side = self.side.borrow();
            let Some(side) = side.as_ref().filter(|side| side.is_found()) else { return };
            let row = usize::try_from(side.list.selectedRow()).unwrap_or(0);
            let mut found = self.found.borrow_mut();
            if row >= found.len() {
                return;
            }
            let one = found.swap_remove(row);
            found.clear();
            side.search.setStringValue(&NSString::new());
            side.query.take();
            side.show_pages();
            one
        };
        let p = pages().iter().position(|page| std::ptr::eq(page, hit.page)).unwrap_or(0);
        self.show_page(p);
        self.show_hit(&hit.hit);
    }

    /// Scrolls to it, and gives it the keyboard: the frame around the control says where it is.
    fn show_hit(&self, hit: &Hit) {
        let Some(built) = self.shown_page() else { return };
        match hit {
            Hit::Page => {}
            Hit::Tool(id) => self.show_tool(id),
            Hit::Row(wanted) => {
                let rows = built.groups.iter().flat_map(|group| group.rows.iter().map(move |row| (group, row)));
                let Some((group, row)) = rows.into_iter().find(|(_, row)| std::ptr::eq(row.row, *wanted)) else { return };
                if let Some(history) = self.history.borrow().as_ref().filter(|_| self.is_history()) {
                    history.show_settings(self, true);
                }
                if let Some(fold) = group.group.fold {
                    built.unfold(fold, Some(true));
                }
                built.place();
                built.show(&row.room);
                let usable = row.controls.iter().find(|view| view.is_shown.get() && view.piece.is_enabled());
                if let Some(first) = usable.and_then(|view| view.piece.first()) {
                    self.focus(first);
                }
                self.put_mark(&row.room);
            }
        }
    }

    /// A frame around it for a moment. It is behind the controls, so they can be used at once.
    pub fn put_mark(&self, view: &NSView) {
        if let Some((old, _)) = self.mark.take() {
            old.removeFromSuperview();
        }
        let frame = NSBox::new(self.window.mtm());
        frame.setBoxType(NSBoxType::Custom);
        frame.setTitlePosition(NSTitlePosition::NoTitle);
        frame.setFillColor(&NSColor::clearColor());
        frame.setBorderColor(&NSColor::controlAccentColor());
        frame.setBorderWidth(2.0);
        frame.setCornerRadius(6.0);
        frame.setFrame(view.bounds());
        frame.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
        view.addSubview_positioned_relativeTo(&frame, NSWindowOrderingMode::Below, None);
        let gone = Timer::after(MARKED, || {
            with(|window| {
                if let Some((frame, _)) = window.mark.take() {
                    frame.removeFromSuperview();
                }
            });
        });
        self.mark.replace(Some((frame, gone)));
    }

    pub fn focus(&self, view: &NSView) {
        // A button only takes the keyboard when the user turned that on for the whole Mac.
        if view.canBecomeKeyView() {
            self.window.makeFirstResponder(Some(view));
        }
    }
}

/// What a control is called when it could not be saved.
fn title(p: usize, view: &ControlView) -> &'static str {
    let (g, r, _) = view.at;
    let row = &pages()[p].groups[g].rows[r];
    if row.title.is_empty() { view.control.name } else { row.title }
}

fn closed() {
    keys::stop();
    let window = OPEN.take();
    if let Some(window) = &window {
        window.start.app.opened(None);
    }
    // Not from inside of its own event.
    later(move || drop(window));
}
