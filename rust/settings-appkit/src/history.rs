//! The captures on the History page. `oddsnap_gallery::Page` knows what is shown, this makes the cards that can be seen
//! and tells the app what to do with them.

use crate::card_view::{kind_of, CardItem, CardView, KINDS};
use crate::cards::{card, code_picture, Card, Said};
use crate::dates::SystemDates;
use crate::later::{guarded, later, on_main, Timer};
use crate::lists::open_below;
use crate::look::{announce, bits, color_danger, high, say, set_text, set_title, Ink, Look};
use crate::places::Area;
use crate::views::{keep, ns, on_act, on_typing, on_use, put, size_of, Room, Typing};
use crate::window::{with, Window};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, sel, ClassType, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::{NSArray, NSIndexPath, NSInteger, NSObject, NSRect, NSSize, NSString};
use oddsnap_gallery::*;
use oddsnap_history::{Entry, Note, NoteKind, Sources};
use oddsnap_languages::Texts;
use oddsnap_pages::{pages, Setting};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// Can be called from every thread. After the window closed it does nothing.
pub type Answer<T> = Box<dyn FnOnce(T) + Send>;

/// Everything was asked for already.
#[derive(Clone, Debug)]
pub enum Delete {
    /// All that a tab has.
    All(Tab),
    Entries(Vec<Arc<Entry>>),
    Notes(NoteKind, Vec<Arc<Note>>),
}

/// What the History page needs of the app. Nothing of the window is borrowed while it is called.
pub trait Shelf {
    /// Reads all of a tab, newest first, without making the window wait. An error is only for the log of the app.
    fn load(&self, tab: Tab, answer: Answer<Option<Data>>);
    /// Calls `history_changed` when files were changed or deleted since the last time. Nothing is told the first time.
    fn look_at_files(&self, is_first: bool);
    /// When to do that the next time, with this many captures on the page.
    fn look_again_after(&self, count: usize) -> Duration;
    /// None: screenshots cannot be searched.
    fn indexer(&self) -> Option<Arc<Indexer>>;
    fn pictures(&self) -> Arc<dyn Source>;
    fn is_uploading(&self, entry: &Entry) -> bool;
    /// Everything in the menu of a capture but `Delete`. The app tells the user how it went.
    fn act(&self, action: Action, entry: &Arc<Entry>);
    /// The card itself was clicked: its editor, or the default app for what cannot be edited here.
    fn open(&self, entry: &Arc<Entry>) {
        self.act(Action::Edit, entry);
    }
    fn copy_note(&self, kind: NoteKind, text: &str);
    /// The link in a code: http or https.
    fn open_link(&self, link: &str);
    /// Only for one whose file is gone: the app says so. The window drags all others itself.
    fn drag(&self, entry: &Arc<Entry>);
    /// The app says when it failed, and calls `history_changed` after it is done.
    fn delete(&self, what: Delete);
}

thread_local! {
    static SHELF: RefCell<Option<Rc<dyn Shelf>>> = const { RefCell::new(None) };
}

/// Before the window opens. Without it the History page only has its settings.
pub fn set_history(shelf: Rc<dyn Shelf>) {
    SHELF.set(Some(shelf));
}

/// A capture is new, changed or gone. Many of these in a row read history once. On the thread of the window.
pub fn history_changed() {
    with_history(|_, history| history.wait_for(Waits::Changed, 300));
}

/// `Reads::changed`, but on the thread of the window.
pub fn index_changed() {
    with_history(|window, history| {
        if history.timers.borrow()[Waits::Index as usize].is_none() {
            history.wait_for(Waits::Index, 1250);
        }
        history.show_status(window);
    });
}

pub fn is_there(p: usize) -> bool {
    pages()[p].title == "History" && SHELF.with_borrow(Option::is_some)
}

pub fn with_history(run: impl FnOnce(&Window, &Gallery)) {
    with(|window| {
        let history = window.history.borrow().clone();
        if let Some(history) = history {
            run(window, &history);
        }
    });
}

#[derive(Clone, Copy)]
enum Waits {
    /// Until the user stops typing.
    Typed,
    Changed,
    Index,
    /// Until the files are looked at again.
    Files,
}

/// What can be done with a card.
#[derive(Clone, Copy)]
pub enum Does {
    Press,
    Copy,
    /// The link of a code, or more or less of a text.
    Open,
    Menu,
    Delete,
}

const EDGE: f64 = 20.0;

struct Controls {
    /// Captures and settings.
    ways: Retained<NSSegmentedControl>,
    select: Retained<NSButton>,
    delete: Retained<NSButton>,
    tabs: Retained<NSPopUpButton>,
    uploads: Retained<NSPopUpButton>,
    provider: Retained<NSPopUpButton>,
    search: Retained<NSSearchField>,
    filters: Retained<NSButton>,
    index: Retained<NSButton>,
    busy: Retained<NSProgressIndicator>,
    count: Retained<NSTextField>,
    status: Retained<NSTextField>,
    empty_title: Retained<NSTextField>,
    empty_detail: Retained<NSTextField>,
    retry: Retained<NSButton>,
}

pub struct Gallery {
    shelf: Rc<dyn Shelf>,
    look: Look,
    room: Retained<Room>,
    controls: Controls,
    scroll: Retained<NSScrollView>,
    list: Retained<Cards>,
    page: RefCell<Page>,
    thumbnails: Thumbnails,
    layout: RefCell<Layout>,
    /// What is on the screen: the items in their order.
    keys: RefCell<Vec<String>>,
    /// The day of every item that is shown.
    days: RefCell<Vec<i64>>,
    /// How high the opened texts are.
    heights: RefCell<HashMap<String, f64>>,
    width: Cell<f64>,
    /// Only the last answer counts.
    asked: Cell<u32>,
    searching: Cell<bool>,
    unread: Cell<usize>,
    providers: RefCell<Option<Vec<String>>>,
    shows_details: Cell<bool>,
    shows_settings: Cell<bool>,
    wants_pictures: Cell<bool>,
    timers: RefCell<[Option<Timer>; 4]>,
    /// The card that the keys are for.
    current: RefCell<Option<String>>,
}

define_class!(
    #[unsafe(super(NSCollectionView, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
    struct Cards;

    impl Cards {
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts(&self) -> bool {
            true
        }

        #[unsafe(method(canBecomeKeyView))]
        fn can_become_key_view(&self) -> bool {
            !self.isHiddenOrHasHiddenAncestor()
        }

        #[unsafe(method(becomeFirstResponder))]
        fn become_first(&self) -> bool {
            later(|| with_history(|_, history| history.mark_all()));
            true
        }

        #[unsafe(method(resignFirstResponder))]
        fn resign_first(&self) -> bool {
            later(|| with_history(|_, history| history.mark_all()));
            true
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            let code = event.keyCode();
            let mut is_done = false;
            guarded(|| with_history(|window, history| is_done = history.key(window, code)));
            if !is_done {
                // SAFETY: the same method of the view.
                let _: () = unsafe { msg_send![super(self), keyDown: event] };
            }
        }

        /// From the menu, and so from its shortcut.
        #[unsafe(method(copy:))]
        fn copy(&self, _: Option<&AnyObject>) {
            later(|| with_history(|window, history| history.does_current(window, Does::Copy)));
        }
    }
);

define_class!(
    /// The places come from `arrange`, so AppKit only asks for those it shows.
    #[unsafe(super(NSCollectionViewLayout, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
    struct Places;

    impl Places {
        #[unsafe(method(collectionViewContentSize))]
        fn size(&self) -> NSSize {
            let mut size = NSSize::ZERO;
            guarded(|| with_history(|_, history| size = history.content_size()));
            size
        }

        #[unsafe(method_id(layoutAttributesForElementsInRect:))]
        fn within(&self, rect: NSRect) -> Retained<NSArray<NSCollectionViewLayoutAttributes>> {
            let mut all = Vec::new();
            guarded(|| {
                with_history(|_, history| {
                    let scale = history.look.scale;
                    let range = history.layout.borrow().between(rect.origin.y / scale, (rect.origin.y + rect.size.height) / scale);
                    all = range.filter_map(|n| history.attributes(n)).collect();
                });
            });
            NSArray::from_retained_slice(&all)
        }

        #[unsafe(method_id(layoutAttributesForItemAtIndexPath:))]
        fn of_item(&self, path: &NSIndexPath) -> Option<Retained<NSCollectionViewLayoutAttributes>> {
            let mut found = None;
            guarded(|| with_history(|_, history| found = history.attributes(path.item() as usize)));
            found
        }
    }
);

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
    struct Maker;

    unsafe impl NSObjectProtocol for Maker {}

    unsafe impl NSCollectionViewDataSource for Maker {
        #[unsafe(method(collectionView:numberOfItemsInSection:))]
        fn count(&self, _: &NSCollectionView, _: NSInteger) -> NSInteger {
            let mut count = 0;
            guarded(|| with_history(|_, history| count = history.layout.borrow().places.len() as NSInteger));
            count
        }

        #[unsafe(method_id(collectionView:itemForRepresentedObjectAtIndexPath:))]
        fn item(&self, view: &NSCollectionView, path: &NSIndexPath) -> Retained<NSCollectionViewItem> {
            let n = path.item() as usize;
            let mut made = None;
            guarded(|| with_history(|window, history| made = history.card_at(window, n)));
            let kind = made.as_ref().map_or(KINDS[0], |(card, _)| kind_of(card));
            let item = view.makeItemWithIdentifier_forIndexPath(&NSString::from_str(kind), path);
            if let (Some((card, i)), Some(shown)) = (made, item.downcast_ref::<CardItem>().and_then(CardItem::card)) {
                guarded(|| with_history(|_, history| history.show_card(&shown, card, i)));
            }
            item
        }
    }
);

fn search_of(window: &Window) -> Search {
    let values = window.values();
    let sources = values.get("ImageSearchSources").as_i64().unwrap_or(3);
    let on = |key: &str| *values.get(key) == true;
    Search { bar: on("ShowImageSearchBar"), sources: Sources { name: sources & 1 != 0, text: sources & 2 != 0 }, exact: on("ImageSearchExactMatch") }
}

fn symbol_of(action: Action) -> Option<&'static str> {
    Some(match action {
        Action::Copy | Action::CopyCapture => "doc.on.doc",
        Action::OpenLink => "link",
        Action::Upload => "arrow.up.to.line",
        Action::Edit => "pencil",
        Action::Pin => "pin",
        Action::Print => "printer",
        Action::MakeSmaller => "arrow.down.right.and.arrow.up.left",
        Action::ShowInFolder => "folder",
        Action::OpenFile => "arrow.up.right.square",
        Action::Delete => "trash",
        Action::CopyPath | Action::OpenIn(_) => return None,
    })
}

impl Controls {
    fn new(look: Look, texts: &Texts) -> Self {
        let text = |text: &str| texts.translate(text).into_owned();
        let said = |tip: &str, name: &str, help: &str| {
            let [tip, name, help] = [tip, name, help].map(|says| if says.is_empty() { String::new() } else { text(says) });
            Said { tip, name, help }
        };
        let list = |words: &[Words]| {
            let list = NSPopUpButton::new(look.here);
            let titles: Vec<String> = words.iter().map(|words| text(words.label)).collect();
            look.choices(&list, titles.iter().map(String::as_str));
            for (item, words) in list.itemArray().iter().zip(words) {
                item.setToolTip(Some(&NSString::from_str(&text(words.tip))));
            }
            look.fit(&list);
            list
        };
        let ways = NSSegmentedControl::new(look.here);
        look.fit(&ways);
        ways.setSegmentCount(2);
        for (n, title) in ["Captures", "Settings"].into_iter().enumerate() {
            ways.setLabel_forSegment(&NSString::from_str(&text(title)), n as isize);
        }
        ways.setSelectedSegment(0);
        let tabs = list(&Tab::ALL.map(Tab::words));
        say(&tabs, &said("Choose the history category", "History category", ""));
        let search = NSSearchField::new(look.here);
        look.fit(&search);
        look.align(&search);
        let filters = look.icon_button("line.3.horizontal.decrease.circle", 16.0, "");
        say(&filters, &said("Choose image search sources and exact matching", "Image search filters", "Open search source and exact-match options for History."));
        let delete = look.button("");
        delete.setHasDestructiveAction(true);
        delete.setContentTintColor(Some(&NSColor::systemRedColor()));
        let busy = NSProgressIndicator::new(look.here);
        busy.setStyle(NSProgressIndicatorStyle::Spinning);
        busy.setControlSize(NSControlSize::Small);
        busy.setDisplayedWhenStopped(false);
        let (empty_title, empty_detail) = (look.label("", 15.0, true, Ink::First), look.label("", 13.0, false, Ink::Second));
        for label in [&empty_title, &empty_detail] {
            label.setAlignment(NSTextAlignment::Center);
        }
        Self {
            ways,
            select: look.button(""),
            delete,
            tabs,
            uploads: list(&Uploads::ALL.map(Uploads::words)),
            provider: list(&[]),
            search,
            filters,
            index: look.button(""),
            busy,
            count: look.line("", 11.0, false, Ink::Second),
            status: look.line("", 11.0, false, Ink::Second),
            empty_title,
            empty_detail,
            retry: look.button(&text("Retry")),
        }
    }

    fn all(&self) -> [&NSView; 15] {
        [
            &self.ways, &self.select, &self.delete, &self.tabs, &self.uploads, &self.provider, &self.search, &self.filters, &self.index, &self.busy,
            &self.count, &self.status, &self.empty_title, &self.empty_detail, &self.retry,
        ]
    }

    fn listen(&self) {
        on_use(&self.ways, |ways| {
            let settings = ways.selectedSegment() == 1;
            with_history(|window, history| history.show_settings(window, settings));
        });
        on_act(&self.select, || {
            with_history(|window, history| {
                let on = history.page.borrow().is_selecting();
                history.page.borrow_mut().set_selecting(!on);
                history.mark_all();
                history.show_status(window);
            });
        });
        on_act(&self.delete, || with_history(|window, history| history.delete_many(window)));
        on_act(&self.retry, || with_history(|window, history| history.load(window)));
        on_act(&self.index, || {
            with_history(|window, history| {
                history.read_screenshots(window);
                history.show_status(window);
            });
        });
        let chosen = |list: &Retained<NSPopUpButton>, run: fn(&Gallery, &Window, usize)| {
            on_use(list, move |list| {
                if let Ok(index) = usize::try_from(list.indexOfSelectedItem()) {
                    with_history(|window, history| run(history, window, index));
                }
            });
        };
        chosen(&self.tabs, |history, window, i| history.open_tab(window, Tab::ALL[i.min(Tab::ALL.len() - 1)]));
        chosen(&self.uploads, |history, window, i| {
            history.page.borrow_mut().set_uploads(Uploads::ALL[i.min(Uploads::ALL.len() - 1)]);
            history.to_top();
            history.changed(window);
        });
        chosen(&self.provider, |history, window, i| {
            let provider = history.providers.borrow().as_ref().and_then(|all| all.get(i.checked_sub(1)?).cloned()).unwrap_or_default();
            history.page.borrow_mut().set_provider(&provider);
            history.to_top();
            history.changed(window);
        });
        let typed = || {
            with_history(|_, history| {
                let patience = history.page.borrow().patience_ms();
                history.wait_for(Waits::Typed, patience);
            });
        };
        on_typing(
            &self.search,
            Typing {
                changed: Some(Rc::new(typed)),
                command: Some(Box::new(|command| {
                    // From the search to what it found.
                    let goes = command == sel!(moveDown:);
                    if goes {
                        later(|| with_history(|window, history| window.focus(&history.list)));
                    }
                    goes
                })),
                ..Typing::default()
            },
        );
        // The button that empties it does not count as typing.
        on_act(&self.search, typed);
        on_use(&self.filters, |button| {
            with_history(|window, history| open_below(&history.filter_menu(window), button));
        });
    }
}

impl Window {
    /// Someone looks at the page now, and what is on it can be old.
    pub fn history_shown(&self) {
        with_history(|window, history| {
            history.shelf.look_at_files(true);
            history.look_again();
            history.load(window);
        });
    }

    /// A setting can be different.
    pub fn history_follows(&self) {
        with_history(|window, history| {
            let (new, details) = (search_of(window), *window.values().get("ShowImageSearchDiagnostics") == true);
            let is_new = history.page.borrow().search() != new || history.shows_details.replace(details) != details;
            history.page.borrow_mut().set_search(new);
            if is_new {
                history.changed(window);
            }
        });
    }

    pub fn start_history(&self, parent: &Room) {
        let Some(shelf) = SHELF.with_borrow(Clone::clone) else { return };
        let look = self.look.get();
        let thumbnails = Thumbnails::new(shelf.pictures(), |_| on_main(|| with_history(|_, history| history.fill_pictures())));
        let controls = Controls::new(look, &self.texts());
        let room = Room::new(look.here);
        // SAFETY: the usual start of a view, a layout and an object.
        let (list, places, maker): (Retained<Cards>, Retained<Places>, Retained<Maker>) = unsafe {
            (
                msg_send![super(Cards::alloc(look.here).set_ivars(())), initWithFrame: NSRect::ZERO],
                msg_send![super(Places::alloc(look.here).set_ivars(())), init],
                msg_send![super(Maker::alloc(look.here).set_ivars(())), init],
            )
        };
        list.setSelectable(false);
        list.setBackgroundColors(Some(&NSArray::from_retained_slice(&[NSColor::clearColor()])));
        list.setCollectionViewLayout(Some(&places));
        for kind in KINDS {
            // SAFETY: the class is one of cards.
            unsafe { list.registerClass_forItemWithIdentifier(Some(CardItem::class()), &NSString::from_str(kind)) };
        }
        list.setAccessibilityLabel(Some(&NSString::from_str(&self.texts().translate("Captures"))));
        let scroll = crate::page::scrolling(look, &list);
        scroll.setAutomaticallyAdjustsContentInsets(false);
        room.addSubview(&scroll);
        for view in controls.all() {
            room.addSubview(view);
        }
        parent.addSubview(&room);
        controls.listen();
        self.history.replace(Some(Rc::new(Gallery {
            shelf, look, room, controls, scroll, list: list.clone(), page: RefCell::new(Page::new(search_of(self))), thumbnails, layout: RefCell::default(),
            keys: RefCell::default(), days: RefCell::default(), heights: RefCell::default(), width: Cell::new(0.0), asked: Cell::new(0),
            searching: Cell::new(false), unread: Cell::new(0), providers: RefCell::new(None),
            shows_details: Cell::new(*self.values().get("ShowImageSearchDiagnostics") == true), shows_settings: Cell::new(false),
            wants_pictures: Cell::new(false), timers: RefCell::default(), current: RefCell::new(None),
        })));
        // Only now, because it asks for the cards at once.
        keep(&list, &maker);
        list.setDataSource(Some(ProtocolObject::from_ref(&*maker)));
        with_history(|window, history| history.show_status(window));
    }
}

impl Gallery {
    pub fn set_shown(&self, is_shown: bool) {
        self.room.setHidden(!is_shown);
    }

    pub fn show_settings(&self, window: &Window, settings: bool) {
        self.controls.ways.setSelectedSegment(isize::from(settings));
        self.shows_settings.set(settings);
        self.show_status(window);
        self.place(window);
    }

    fn wait_for(&self, what: Waits, ms: u32) {
        let timer = Timer::after(f64::from(ms) / 1000.0, move || {
            with_history(|window, history| {
                history.timers.borrow_mut()[what as usize] = None;
                match what {
                    Waits::Typed => history.typed(window),
                    Waits::Changed => history.load(window),
                    Waits::Files if window.is_history() => {
                        history.shelf.look_at_files(false);
                        history.look_again();
                    }
                    Waits::Files => {}
                    Waits::Index => {
                        history.page.borrow_mut().index_changed();
                        history.search(window);
                        history.count_unread(window);
                        history.show_status(window);
                    }
                }
            });
        });
        self.timers.borrow_mut()[what as usize] = Some(timer);
    }

    /// Files can be changed by others while someone looks at them here.
    fn look_again(&self) {
        let count = self.page.borrow().all().len();
        self.wait_for(Waits::Files, self.shelf.look_again_after(count).as_millis() as u32);
    }

    fn to_top(&self) {
        self.list.scrollPoint(objc2_foundation::NSPoint::ZERO);
    }

    // What is in the list

    fn open_tab(&self, window: &Window, tab: Tab) {
        self.page.borrow_mut().open(tab);
        self.providers.replace(None);
        self.heights.borrow_mut().clear();
        self.current.replace(None);
        self.controls.search.setStringValue(&NSString::new());
        self.to_top();
        self.changed(window);
        self.load(window);
    }

    /// Opens a tab as if the user chose it, for pictures of the window.
    #[doc(hidden)]
    pub fn try_tab(&self, window: &Window, tab: Tab) {
        self.controls.tabs.selectItemAtIndex(Tab::ALL.iter().position(|other| *other == tab).unwrap_or(0) as isize);
        self.open_tab(window, tab);
    }

    fn load(&self, window: &Window) {
        let ask = self.asked.get().wrapping_add(1);
        self.asked.set(ask);
        let tab = self.page.borrow().tab();
        if self.page.borrow().all().is_empty() {
            self.page.borrow_mut().loading();
        }
        self.show_status(window);
        self.shelf.load(
            tab,
            Box::new(move |data| {
                on_main(move || {
                    with_history(|window, history| {
                        if history.asked.get() == ask {
                            history.loaded(window, data);
                        }
                    });
                });
            }),
        );
    }

    fn loaded(&self, window: &Window, data: Option<Data>) {
        let is_read = data.is_some();
        self.page.borrow_mut().load(data);
        if is_read && self.page.borrow().tab() == Tab::Images {
            if *window.values().get("AutoIndexImages") == true && self.page.borrow().search().bar {
                self.read_screenshots(window);
            }
            self.count_unread(window);
        }
        self.changed(window);
    }

    fn read_screenshots(&self, window: &Window) {
        let entries = self.page.borrow().entries();
        if let (Some(indexer), false) = (self.shelf.indexer(), entries.is_empty()) {
            indexer.request(entries, window.values().text("OcrLanguageTag"), false);
        }
    }

    /// It looks at every file, so on another thread.
    fn count_unread(&self, window: &Window) {
        let (entries, language) = (self.page.borrow().entries(), window.values().text("OcrLanguageTag").to_owned());
        let Some(indexer) = self.shelf.indexer().filter(|_| self.page.borrow().tab() == Tab::Images) else { return };
        std::thread::spawn(move || {
            let count = indexer.count_unread(&entries, &language);
            on_main(move || {
                with_history(|window, history| {
                    history.unread.set(count);
                    history.show_status(window);
                });
            });
        });
    }

    fn typed(&self, window: &Window) {
        let query = self.controls.search.stringValue().to_string();
        let is_new = self.page.borrow().query() != query;
        if is_new {
            self.page.borrow_mut().set_query(&query);
            self.to_top();
            self.changed(window);
        }
    }

    /// One search at a time. When it is done, the next question can be another one.
    fn search(&self, _: &Window) {
        let Some(query) = self.page.borrow().wanted().filter(|_| !self.searching.get()) else { return };
        let Some(indexer) = self.shelf.indexer() else {
            self.page.borrow_mut().found(&query, None);
            return;
        };
        self.searching.set(true);
        let (entries, search) = (self.page.borrow().entries(), self.page.borrow().search());
        std::thread::spawn(move || {
            let found = indexer.index().search(&entries, &query, search.sources, search.exact).ok();
            on_main(move || {
                with_history(|window, history| {
                    history.searching.set(false);
                    let is_same = history.page.borrow().search() == search;
                    if is_same {
                        history.page.borrow_mut().found(&query, found.as_deref());
                    }
                    history.changed(window);
                });
            });
        });
    }

    /// Other items are shown, or the same ones look different.
    fn changed(&self, window: &Window) {
        self.search(window);
        let days = self.page.borrow().items().map(|item| SystemDates.clock(item.at()).day_number).collect();
        self.days.replace(days);
        self.show_status(window);
        self.arrange(window);
    }

    // Everything around the cards

    fn show_status(&self, window: &Window) {
        let texts = window.texts();
        let progress = self.shelf.indexer().map(|indexer| indexer.progress()).unwrap_or_default();
        let is_settings = self.shows_settings.get();
        let page = self.page.borrow();
        let controls = &self.controls;
        let press = |button: &NSButton, label: &str, name: &str, help: &str, enabled: bool| {
            set_title(button, label);
            say(button, &Said { tip: help.to_owned(), name: name.to_owned(), help: help.to_owned() });
            button.setEnabled(enabled);
            color_danger(button);
        };
        let buttons = page.buttons(&texts);
        press(&controls.select, &buttons.select, &buttons.select_help, &buttons.select_help, buttons.can_select);
        press(&controls.delete, &buttons.delete, &buttons.delete_name, &buttons.delete_help, buttons.can_delete);
        let index = page.index_button(&progress, self.unread.get(), &texts);
        if let Some(index) = &index {
            press(&controls.index, &index.label, &index.label, &index.help, index.enabled);
        }
        // SAFETY: it takes any sender.
        unsafe {
            if progress.is_running() || self.searching.get() || page.state() == State::Loading {
                controls.busy.startAnimation(None);
            } else {
                controls.busy.stopAnimation(None);
            }
        }
        set_text(&controls.count, &page.count(&texts));
        let status = page.search_status(&progress, &texts);
        if controls.status.stringValue().to_string() != status {
            set_text(&controls.status, &status);
            if !self.room.isHidden() {
                announce(&window.window, &status);
            }
        }
        let empty = page.empty(&texts);
        let can_retry = empty.as_ref().is_some_and(|empty| empty.can_retry);
        if let Some(empty) = &empty {
            set_text(&controls.empty_title, &empty.title);
            set_text(&controls.empty_detail, &empty.detail);
        }
        let words = page.search_words(progress.is_running());
        if let Some(words) = &words {
            controls.search.setPlaceholderString(Some(&NSString::from_str(&texts.translate(words.label))));
            let [name, help] = [words.name, words.help].map(|text| texts.translate(text).into_owned());
            say(&controls.search, &Said { tip: String::new(), name, help });
        }
        let has_files = page.tab().has_files();
        for (list, (name, help)) in [&controls.uploads, &controls.provider].into_iter().zip(page.upload_filter_words(&texts)) {
            say(list, &Said { tip: help.clone(), name, help });
        }
        let shown: [(&NSView, bool); 13] = [
            (&controls.select, true), (&controls.delete, true), (&controls.tabs, true), (&controls.uploads, has_files), (&controls.provider, has_files),
            (&controls.search, words.is_some()), (&controls.filters, words.is_some() && page.tab() == Tab::Images), (&controls.index, index.is_some()),
            (&controls.count, true), (&controls.status, true), (&controls.empty_title, empty.is_some()), (&controls.empty_detail, empty.is_some()),
            (&controls.retry, can_retry),
        ];
        let mut is_new = false;
        for (view, is_shown) in shown {
            let is_hidden = !is_shown || is_settings;
            is_new |= view.isHidden() != is_hidden;
            view.setHidden(is_hidden);
        }
        self.scroll.setHidden(is_settings);
        self.show_providers(page.providers(), page.provider(), &texts);
        drop(page);
        if is_new {
            later(|| with_history(|window, history| history.place(window)));
        }
        self.place_texts();
    }

    fn show_providers(&self, all: Vec<String>, chosen: &str, texts: &Texts) {
        let list = &self.controls.provider;
        if self.providers.borrow().as_ref() != Some(&all) {
            let first = texts.translate("All providers");
            self.look.choices(list, std::iter::once(&*first).chain(all.iter().map(String::as_str)));
            self.providers.replace(Some(all));
        }
        let at = self.providers.borrow().iter().flatten().position(|one| one.eq_ignore_ascii_case(chosen)).map_or(0, |i| i + 1) as isize;
        if list.indexOfSelectedItem() != at {
            list.selectItemAtIndex(at);
        }
    }

    fn filter_menu(&self, window: &Window) -> Retained<NSMenu> {
        let (texts, search, menu) = (window.texts(), self.page.borrow().search(), self.look.menu());
        let add = |label: &str, help: &str, is_on: bool, key: &'static str, bit: i64| {
            let item = self.look.menu_item(&texts.translate(label), None, true, move || {
                with(|window| {
                    window.change(|values| {
                        let old = values.get(key).clone();
                        let new = if bit == 0 { json!(old != true) } else { json!(old.as_i64().unwrap_or(3) ^ bit) };
                        values.write(Setting::Key(key), new)
                    });
                });
            });
            item.setState(if is_on { NSControlStateValueOn } else { NSControlStateValueOff });
            item.setToolTip(Some(&NSString::from_str(&texts.translate(help))));
            menu.addItem(&item);
        };
        add("File name", "Search screenshot file names", search.sources.name, "ImageSearchSources", 1);
        add("OCR text", "Search recognized screenshot text", search.sources.text, "ImageSearchSources", 2);
        menu.addItem(&NSMenuItem::separatorItem(self.look.here));
        add("Exact match", "Require exact phrase/token matches", search.exact, "ImageSearchExactMatch", 0);
        menu
    }

    // Places

    /// Where everything is. The settings of History are under the same head.
    pub fn place(&self, window: &Window) {
        // SAFETY: this is the main thread.
        let Some(parent) = (unsafe { self.room.superview() }).filter(|_| window.is_history()) else { return };
        let (all, controls, scale) = (parent.bounds().size, &self.controls, self.look.scale);
        if all.width < 1.0 {
            return;
        }
        let (edge, gap) = (EDGE * scale, 8.0 * scale);
        let at = |view: &NSView, x: f64, y: f64, w: f64, h: f64| put(view, Area::new(x, y.round(), w.max(1.0), h).turned(self.look.turn, all.width));
        let mut y = window.top() + 4.0 * scale;
        let (w, h) = size_of(&controls.ways);
        at(&controls.ways, edge, y, w, h);
        let mut end = all.width - edge;
        for button in [&controls.delete, &controls.select] {
            let (w, high) = size_of(button);
            end -= w;
            at(button, end, y + (h - high) / 2.0, w, high);
            end -= gap;
        }
        y += h + gap;
        let settings = window.shown_page();
        let is_settings = self.shows_settings.get();
        if let Some(settings) = &settings {
            settings.scroll.setHidden(!is_settings);
        }
        if is_settings {
            self.room.setFrame(ns(Area::new(0.0, 0.0, all.width, y)));
            if let Some(settings) = settings {
                settings.scroll.setAutomaticallyAdjustsContentInsets(false);
                // It keeps the room for the title bar otherwise, below the tabs.
                settings.scroll.setContentInsets(objc2_foundation::NSEdgeInsets { top: 0.0, left: 0.0, bottom: 0.0, right: 0.0 });
                settings.scroll.setFrame(ns(Area::new(0.0, y, all.width, all.height - y)));
                settings.place();
            }
            return;
        }
        self.room.setFrame(ns(Area::new(0.0, 0.0, all.width, all.height)));

        let wide = all.width - 2.0 * edge;
        let lists = [&controls.tabs, &controls.uploads, &controls.provider];
        let each = ((wide - 2.0 * gap) / 3.0).min(220.0 * scale);
        for (n, list) in lists.into_iter().enumerate() {
            let h = size_of(list).1;
            at(list, edge + n as f64 * (each + gap), y, each, h);
        }
        y += size_of(&controls.tabs).1 + gap;
        if !controls.search.isHidden() {
            let h = size_of(&controls.search).1;
            let mut room = wide;
            if !controls.filters.isHidden() {
                let (w, high) = size_of(&controls.filters);
                at(&controls.filters, all.width - edge - w, y + (h - high) / 2.0, w, high);
                room -= w + gap;
            }
            at(&controls.search, edge, y, room, h);
            y += h + gap;
        }
        if !controls.index.isHidden() {
            let (w, h) = size_of(&controls.index);
            at(&controls.index, edge, y, w.min(wide), h);
            y += h + gap;
        }
        let bottom = 26.0 * scale;
        self.scroll.setFrame(ns(Area::new(0.0, y, all.width, all.height - y - bottom)));
        self.place_texts();
        self.arrange(window);
    }

    /// Under the cards, and in their middle when there are none.
    fn place_texts(&self) {
        let (all, controls, scale) = (self.room.bounds().size, &self.controls, self.look.scale);
        if self.shows_settings.get() || all.width < 1.0 {
            return;
        }
        let at = |view: &NSView, x: f64, y: f64, w: f64, h: f64| put(view, Area::new(x, y.round(), w.max(1.0), h).turned(self.look.turn, all.width));
        let (edge, bottom) = (EDGE * scale, 26.0 * scale);
        let middle = |h: f64| all.height - bottom + (bottom - h) / 2.0;
        let (w, h) = size_of(&controls.count);
        at(&controls.count, edge, middle(h), w, h);
        let start = edge + w + 12.0 * scale;
        let h = size_of(&controls.status).1;
        at(&controls.status, start, middle(h), all.width - edge - 24.0 * scale - start, h);
        at(&controls.busy, all.width - edge - 16.0, middle(16.0), 16.0, 16.0);
        let wide = (300.0 * scale).min(all.width - 2.0 * edge);
        let (x, frame) = ((all.width - wide) / 2.0, self.scroll.frame());
        let (title, detail) = (high(&controls.empty_title, wide), high(&controls.empty_detail, wide));
        let mut y = frame.origin.y + (frame.size.height - title - detail - 60.0 * scale).max(0.0) / 2.0;
        at(&controls.empty_title, x, y, wide, title);
        y += title + 6.0 * scale;
        at(&controls.empty_detail, x, y, wide, detail);
        y += detail + 12.0 * scale;
        let (w, h) = size_of(&controls.retry);
        at(&controls.retry, (all.width - w) / 2.0, y, w, h);
    }

    /// Gives every card its place, and shows what is different.
    fn arrange(&self, window: &Window) {
        let scale = self.look.scale;
        let width = ((self.scroll.contentSize().width - 2.0 * EDGE * scale) / scale).floor();
        if width < 1.0 {
            return;
        }
        if self.width.replace(width) != width {
            self.heights.borrow_mut().clear();
        }
        let texts = window.texts();
        let page = self.page.borrow();
        let more = usize::from(self.shows_details.get() && !page.has_days());
        let lines = |i: usize| match page.item(i) {
            Some(Item::File(entry)) => lines_of(entry) + more,
            Some(Item::Note(note)) if page.tab() == Tab::Text => {
                let long = long_text(&note.text, &texts);
                text_lines(&long.start, width, long.is_long)
            }
            _ => 1,
        };
        let is_text = page.tab() == Tab::Text;
        let opened = (0..page.len()).filter(|i| is_text && page.is_opened(*i));
        let heights = opened.filter_map(|i| Some((i, self.height_of(page.item(i)?, width)))).collect();
        let days = self.days.borrow();
        let day = |i: usize| days.get(i).copied().unwrap_or(0);
        let layout = arrange(page.tab(), width, page.len(), &heights, &lines, page.has_days().then_some(&day));
        let keys: Vec<String> = page.items().map(Item::key).collect();
        drop((page, days));
        let is_same = self.layout.replace(layout.clone()) == layout && *self.keys.borrow() == keys;
        self.keys.replace(keys);
        if is_same {
            self.fill_shown(window);
        } else {
            self.list.reloadData();
            if let Some(places) = self.list.collectionViewLayout() {
                places.invalidateLayout();
            }
        }
        self.want_pictures();
    }

    /// All of an opened text, with what is around it.
    fn height_of(&self, item: &Item, width: f64) -> f64 {
        let Item::Note(note) = item else { return 0.0 };
        *self.heights.borrow_mut().entry(item.key()).or_insert_with(|| {
            let scale = self.look.scale;
            let label = self.look.label(&note.text, 12.0, false, Ink::First);
            // While captures are selected, there is a sign before the text.
            (high(&label, (width - 50.0) * scale) / scale).ceil() + 52.0
        })
    }

    fn content_size(&self) -> NSSize {
        NSSize::new(self.scroll.contentSize().width, (self.layout.borrow().height + 16.0) * self.look.scale)
    }

    fn attributes(&self, n: usize) -> Option<Retained<NSCollectionViewLayoutAttributes>> {
        let place = *self.layout.borrow().places.get(n)?;
        let scale = self.look.scale;
        let area = Area::new(EDGE + place.x, place.y, place.w, place.h);
        let area = Area { x: area.x * scale, y: area.y * scale, w: area.w * scale, h: area.h * scale };
        let path = NSIndexPath::indexPathForItem_inSection(n as isize, 0);
        let made = NSCollectionViewLayoutAttributes::layoutAttributesForItemWithIndexPath(&path, self.look.here);
        made.setFrame(ns(area.turned(self.look.turn, self.scroll.contentSize().width)));
        Some(made)
    }

    // Cards

    /// The status of a screenshot in the search index, where the search found something, and all that is known about it.
    fn details(&self, entry: &Entry, texts: &Texts) -> [String; 3] {
        let page = self.page.borrow();
        let Some(indexer) = self.shelf.indexer().filter(|_| self.shows_details.get() && page.tab() == Tab::Images) else {
            return Default::default();
        };
        let record = indexer.index().record(&entry.path);
        let text = indexer.index().text(&entry.path).unwrap_or_default();
        let search = page.search();
        let found = if page.has_days() { String::new() } else { match_text(page.query(), &text, &entry.file_name, search.sources, search.exact) };
        [
            record.as_ref().map_or("", |record| record.status()).to_owned(),
            found,
            diagnostics(record.as_ref(), &text, &entry.file_name, &SystemDates, texts),
        ]
    }

    /// The card at a place, and the number of its item when it is no day.
    fn card_at(&self, window: &Window, n: usize) -> Option<(Card, Option<usize>)> {
        let place = self.layout.borrow().places.get(n)?.place;
        let texts = window.texts();
        let made = card(&self.page.borrow(), place, &|entry| self.details(entry, &texts), &SystemDates, &texts)?;
        Some((made, if let Place::Card(i) = place { Some(i) } else { None }))
    }

    fn show_card(&self, view: &CardView, card: Card, i: Option<usize>) {
        view.fill(self.look, card, self.layout.borrow().picture * self.look.scale);
        if let Some(i) = i {
            self.mark(view, i);
            self.fill_picture(view, i);
        }
        // Many cards come at once, and then this is needed once.
        if !self.wants_pictures.replace(true) {
            later(|| with_history(|_, history| history.want_pictures()));
        }
    }

    fn shown(&self) -> Vec<(usize, Retained<CardView>)> {
        let of = |item: Retained<NSCollectionViewItem>| {
            let n = self.list.indexPathForItem(&item)?.item() as usize;
            Some((n, item.downcast_ref::<CardItem>()?.card()?))
        };
        self.list.visibleItems().iter().filter_map(of).collect()
    }

    fn item_at(&self, n: usize) -> Option<usize> {
        self.layout.borrow().places.get(n).and_then(|p| if let Place::Card(i) = p.place { Some(i) } else { None })
    }

    fn fill_shown(&self, window: &Window) {
        for (n, view) in self.shown() {
            if let Some((card, i)) = self.card_at(window, n) {
                self.show_card(&view, card, i);
            }
        }
    }

    fn fill_picture(&self, view: &CardView, i: usize) {
        if !view.is_waiting() {
            return;
        }
        let page = self.page.borrow();
        let image = match page.item(i) {
            Some(Item::File(entry)) => self.thumbnails.get(entry).and_then(|small| bits(&small)),
            Some(Item::Note(note)) if page.tab() == Tab::Codes => code_picture(note).and_then(|image| bits(&image)),
            _ => None,
        };
        if let Some(image) = image {
            view.set_picture(Some(&image));
        }
    }

    fn fill_pictures(&self) {
        for (n, view) in self.shown() {
            if let Some(i) = self.item_at(n) {
                self.fill_picture(&view, i);
            }
        }
    }

    fn want_pictures(&self) {
        self.wants_pictures.set(false);
        let (seen, scale) = (self.scroll.documentVisibleRect(), self.look.scale);
        let (top, bottom) = (seen.origin.y / scale, (seen.origin.y + seen.size.height) / scale);
        let first = self.layout.borrow().pictures_first(top, bottom);
        let page = self.page.borrow();
        let first = first.into_iter().filter_map(|i| match page.item(i)? {
            Item::File(entry) => Some(entry.clone()),
            Item::Note(_) => None,
        });
        self.thumbnails.want(first.filter(|entry| self.thumbnails.get(entry).is_none()));
    }

    fn mark(&self, view: &CardView, i: usize) {
        let page = self.page.borrow();
        let is_current = self.has_keyboard() && page.item(i).map(Item::key) == *self.current.borrow();
        view.mark(page.is_selecting(), page.is_selected(i), is_current);
    }

    fn mark_all(&self) {
        if self.has_keyboard() && self.current.borrow().is_none() {
            self.current.replace(self.page.borrow().item(0).map(Item::key));
        }
        for (n, view) in self.shown() {
            if let Some(i) = self.item_at(n) {
                self.mark(&view, i);
            }
        }
    }

    fn has_keyboard(&self) -> bool {
        let first = self.list.window().and_then(|window| window.firstResponder());
        first.is_some_and(|first| std::ptr::addr_eq(&*first, &*self.list))
    }

    // What the user does with a card

    fn item(&self, key: &str) -> Option<(usize, Item)> {
        let page = self.page.borrow();
        let i = page.position(key)?;
        Some((i, page.item(i)?.clone()))
    }

    fn note_kind(&self) -> NoteKind {
        self.page.borrow().tab().note_kind().unwrap_or(NoteKind::Text)
    }

    pub fn does(&self, window: &Window, key: &str, what: Does) {
        let Some((i, item)) = self.item(key) else { return };
        match (what, &item) {
            (Does::Press, _) => {
                self.current.replace(Some(key.to_owned()));
                let is_selecting = self.page.borrow_mut().press(i);
                self.mark_all();
                match &item {
                    _ if is_selecting => self.show_status(window),
                    Item::File(entry) => self.shelf.open(entry),
                    Item::Note(note) => self.shelf.copy_note(self.note_kind(), &note.text),
                }
            }
            (Does::Copy, Item::File(entry)) => self.shelf.act(Action::Copy, entry),
            (Does::Copy, Item::Note(note)) => self.shelf.copy_note(self.note_kind(), &note.text),
            (Does::Open, Item::Note(note)) => {
                if self.page.borrow().tab() == Tab::Codes {
                    if let Some(link) = link_in(&note.text) {
                        self.shelf.open_link(&link);
                    }
                    return;
                }
                let open = !self.page.borrow().is_opened(i);
                self.page.borrow_mut().set_opened(i, open);
                self.arrange(window);
            }
            (Does::Menu, _) => {
                let Some(menu) = self.menu_of(window, key) else { return };
                let button = self.shown().into_iter().find(|(_, view)| view.key().as_deref() == Some(key)).and_then(|(_, view)| view.more_button());
                if let Some(button) = button {
                    open_below(&menu, &button);
                }
            }
            (Does::Delete, _) if self.page.borrow().is_selecting() => self.delete_many(window),
            (Does::Delete, Item::File(entry)) => self.delete_one(window, entry),
            (Does::Open, Item::File(_)) | (Does::Delete, Item::Note(_)) => {}
        }
    }

    fn does_current(&self, window: &Window, what: Does) {
        let current = self.current.borrow().clone();
        if let Some(key) = current {
            self.does(window, &key, what);
        }
    }

    /// True when the key did something.
    fn key(&self, window: &Window, code: u16) -> bool {
        const RETURN: u16 = 36;
        const SPACE: u16 = 49;
        const ENTER: u16 = 76;
        const BACK: u16 = 51;
        const DELETE: u16 = 117;
        const LEFT: u16 = 123;
        const RIGHT: u16 = 124;
        const DOWN: u16 = 125;
        const UP: u16 = 126;
        let to_end = if self.look.turn { -1 } else { 1 };
        let does = |what: Does| {
            later(move || with_history(|window, history| history.does_current(window, what)));
            true
        };
        let (across, down) = match code {
            RETURN | SPACE | ENTER => return does(Does::Press),
            BACK | DELETE => return does(Does::Delete),
            LEFT => (-to_end, 0),
            RIGHT => (to_end, 0),
            DOWN => (0, 1),
            UP => (0, -1),
            _ => return false,
        };
        let current = self.current.borrow().as_ref().and_then(|key| self.page.borrow().position(key));
        let next = match current {
            Some(i) => self.layout.borrow().next(i, across, down),
            None => (!self.page.borrow().is_empty()).then_some(0),
        };
        let Some(next) = next else { return true };
        self.current.replace(self.page.borrow().item(next).map(Item::key));
        let n = self.layout.borrow().places.iter().position(|p| p.place == Place::Card(next));
        if let Some(n) = n {
            if let Some(place) = self.attributes(n) {
                self.list.scrollRectToVisible(place.frame());
            }
        }
        self.mark_all();
        if let Some(card) = n.and_then(|n| self.card_at(window, n)) {
            announce(&window.window, &card.0.said.name);
        }
        true
    }

    pub fn menu_of(&self, window: &Window, key: &str) -> Option<Retained<NSMenu>> {
        let (_, Item::File(entry)) = self.item(key)? else { return None };
        let exists = std::path::Path::new(&entry.path).exists();
        let all = menu(&entry, exists, self.shelf.is_uploading(&entry), &window.texts());
        let look = self.look;
        let item = |one: &MenuItem| {
            let (key, action) = (key.to_owned(), one.action);
            let made = look.menu_item(&one.label, symbol_of(action), one.enabled, move || {
                with_history(|window, history| match history.item(&key) {
                    Some((_, Item::File(entry))) if action == Action::Delete => history.delete_one(window, &entry),
                    Some((_, Item::File(entry))) => history.shelf.act(action, &entry),
                    _ => {}
                });
            });
            made.setToolTip(Some(&NSString::from_str(&one.help)));
            made
        };
        let made = look.menu();
        for one in &all {
            match one {
                Menu::Item(one) => made.addItem(&item(one)),
                Menu::Under(label, under) => {
                    let (top, below) = (NSMenuItem::new(look.here), look.menu());
                    top.setTitle(&NSString::from_str(label));
                    for one in under {
                        below.addItem(&item(one));
                    }
                    top.setSubmenu(Some(&below));
                    made.addItem(&top);
                }
                Menu::Line => made.addItem(&NSMenuItem::separatorItem(look.here)),
            }
        }
        Some(made)
    }

    /// `None` when there is nothing to drag. The app then says that the file is gone.
    pub fn file_to_drag(&self, key: &str) -> Option<String> {
        let (_, Item::File(entry)) = self.item(key)? else { return None };
        if std::path::Path::new(&entry.path).exists() {
            return Some(entry.path.clone());
        }
        let shelf = self.shelf.clone();
        later(move || shelf.drag(&entry));
        None
    }

    fn delete_one(&self, window: &Window, entry: &Arc<Entry>) {
        let (question, entry) = (Page::ask_delete(entry, &window.texts()), entry.clone());
        window.ask(vec![question], true, move |_| {
            with_history(|_, history| history.shelf.delete(Delete::Entries(vec![entry])));
        });
    }

    /// Those that are selected, or everything in the tab.
    fn delete_many(&self, window: &Window) {
        let texts = window.texts();
        let (questions, what) = {
            let page = self.page.borrow();
            if page.is_selecting() {
                let (mut entries, mut notes) = (Vec::new(), Vec::new());
                for item in page.selected() {
                    match item {
                        Item::File(entry) => entries.push(entry),
                        Item::Note(note) => notes.push(note),
                    }
                }
                let what = page.tab().note_kind().map_or(Delete::Entries(entries), |kind| Delete::Notes(kind, notes));
                (page.ask_delete_selected(&texts), what)
            } else {
                let recycles = *window.values().get("HistoryRetentionRecyclesFiles") == true;
                (page.ask_clear(recycles, &texts), Delete::All(page.tab()))
            }
        };
        if questions.is_empty() {
            return;
        }
        window.ask(questions, true, move |_| {
            with_history(|window, history| {
                history.shelf.delete(what);
                history.page.borrow_mut().set_selecting(false);
                history.mark_all();
                history.show_status(window);
            });
        });
    }
}
