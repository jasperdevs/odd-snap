//! The captures on the History page. `oddsnap_gallery::Page` knows what is shown, this makes the cards that can be seen
//! and tells the app what to do with them.

use crate::cards::{self, Card, Part};
use crate::dates::SystemDates;
use crate::look::{begin_at_chosen, describe, heading, label, relabel, stop_with_escape, tip, without_arrow, Scale};
use crate::menus::{self, Line};
use crate::sizes::{around, mirrored};
use crate::window::{with, Window};
use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use oddsnap_core::image::Image;
use oddsnap_gallery::{Data, *};
use oddsnap_history::{Entry, Note, NoteKind, Sources};
use oddsnap_languages::Texts;
use oddsnap_pages::{pages, Setting};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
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
    /// Never called here: GTK drags the file on its own. It is there because the window for Windows needs it.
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
    with_history(|_, history| history.changes.start(300, |window, history| history.load(window)));
}

/// `Reads::changed`, but on the thread of the window.
pub fn index_changed() {
    with_history(|window, history| {
        if !history.index_waits.replace(true) {
            history.index.start(1250, |window, history| {
                history.index_waits.set(false);
                history.page.borrow_mut().index_changed();
                history.search(window);
                history.count_unread(window);
                history.show_status(window);
            });
        }
        history.show_status(window);
    });
}

pub fn is_there(p: usize) -> bool {
    pages()[p].title == "History" && SHELF.with_borrow(Option::is_some)
}

fn with_history(run: impl FnOnce(&Window, &Gallery)) {
    with(|window| {
        let history = window.history.borrow().clone();
        if let Some(history) = history {
            run(window, &history);
        }
    });
}

/// From every thread: runs on that of the window, and never before this returns. Not only when nothing else is to do: on a
/// slow computer something that moves on the page would keep it waiting forever.
fn send(run: impl FnOnce(&Window, &Gallery) + Send + 'static) {
    glib::timeout_add_once(Duration::ZERO, move || with_history(run));
}

/// Waits, and starts to wait again when it is asked again.
#[derive(Default)]
struct Timer(Rc<Cell<u32>>);

impl Timer {
    fn start(&self, milliseconds: u32, then: fn(&Window, &Gallery)) {
        let this = self.0.get().wrapping_add(1);
        self.0.set(this);
        let last = self.0.clone();
        glib::timeout_add_local_once(Duration::from_millis(milliseconds.into()), move || {
            if last.get() == this {
                with_history(then);
            }
        });
    }
}

struct Shown {
    key: String,
    /// The same text makes the same card, so an old one can stay.
    looks: String,
    card: Card,
    /// It still has none.
    waits: Option<Arc<Entry>>,
}

/// Where the keyboard was before the cards were made again.
struct Focused {
    key: String,
    place: usize,
    part: Part,
}

/// The controls around the cards.
struct Around {
    both: gtk4::Stack,
    to_captures: gtk4::ToggleButton,
    to_settings: gtk4::ToggleButton,
    select: gtk4::Button,
    delete: gtk4::Button,
    tab: gtk4::DropDown,
    uploads: gtk4::DropDown,
    provider: gtk4::DropDown,
    searching: gtk4::Box,
    search: gtk4::SearchEntry,
    filters: gtk4::MenuButton,
    checks: gio::SimpleActionGroup,
    index: gtk4::Button,
    busy: gtk4::Spinner,
    scroll: gtk4::ScrolledWindow,
    cards: gtk4::Fixed,
    empty: gtk4::Box,
    empty_title: gtk4::Label,
    empty_detail: gtk4::Label,
    retry: gtk4::Button,
    count: gtk4::Label,
    status: gtk4::Label,
}

pub struct Gallery {
    shelf: Rc<dyn Shelf>,
    pub view: gtk4::Box,
    around: Around,
    scale: Scale,
    page: RefCell<Page>,
    thumbnails: Thumbnails,
    layout: RefCell<Layout>,
    /// By their number in the layout.
    made: RefCell<BTreeMap<usize, Shown>>,
    /// The day of every item that is shown.
    days: RefCell<Vec<i64>>,
    /// How high the opened texts are.
    heights: RefCell<HashMap<String, f64>>,
    width: Cell<f64>,
    /// Only the last answer counts.
    asked: Cell<u32>,
    searching: Cell<bool>,
    index_waits: Cell<bool>,
    unread: Cell<usize>,
    providers: RefCell<Option<Vec<String>>>,
    /// We change controls, not the user.
    filling: Cell<bool>,
    shows_details: Cell<bool>,
    typed: Timer,
    changes: Timer,
    index: Timer,
    scrolled: Timer,
    files: Timer,
    /// The place for the cards has another size.
    resized: Timer,
}

fn search_of(window: &Window) -> Search {
    let values = window.values();
    let sources = values.get("ImageSearchSources").as_i64().unwrap_or(3);
    let on = |key: &str| *values.get(key) == true;
    Search { bar: on("ShowImageSearchBar"), sources: Sources { name: sources & 1 != 0, text: sources & 2 != 0 }, exact: on("ImageSearchExactMatch") }
}

/// The names of the formats as `oddsnap_reading` wants them.
const FORMATS: [&str; 13] = [
    "QR_CODE", "AZTEC", "DATA_MATRIX", "PDF_417", "CODE_128", "CODE_39", "CODE_93", "CODABAR", "ITF", "EAN_13", "EAN_8", "UPC_A", "UPC_E",
];

fn code_picture(note: &Note) -> Option<Image> {
    code_shape(note)?;
    let format = FORMATS.iter().find(|name| note.format.eq_ignore_ascii_case(name))?;
    oddsnap_reading::draw(&oddsnap_reading::Code { text: note.text.clone(), format })
}

/// The checks in the menu with the filters: a name for the action, the text, the setting and its bit.
const CHECKS: [(&str, &str, &str, i64); 3] = [
    ("name", "File name", "ImageSearchSources", 1),
    ("text", "OCR text", "ImageSearchSources", 2),
    ("exact", "Exact match", "ImageSearchExactMatch", 0),
];

impl Window {
    /// Someone looks at the page now, and what is on it can be old.
    pub fn history_shown(&self, p: usize) {
        if is_there(p) {
            with_history(|window, history| {
                history.shelf.look_at_files(true);
                history.look_again();
                history.load(window);
            });
        }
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

    /// `settings` is what other pages have only.
    pub fn start_history(&self, settings: &gtk4::ScrolledWindow) {
        let Some(shelf) = SHELF.with_borrow(Clone::clone) else { return };
        let thumbnails = Thumbnails::new(shelf.pictures(), |_| send(|_, history| history.fill_pictures()));
        let (view, around) = frame(settings, &self.texts(), self.scale());
        let history = Rc::new(Gallery {
            shelf,
            view,
            around,
            scale: self.scale(),
            page: RefCell::new(Page::new(search_of(self))),
            thumbnails,
            layout: RefCell::default(),
            made: RefCell::default(),
            days: RefCell::default(),
            heights: RefCell::default(),
            width: Cell::new(0.0),
            asked: Cell::new(0),
            searching: Cell::new(false),
            index_waits: Cell::new(false),
            unread: Cell::new(0),
            providers: RefCell::new(None),
            filling: Cell::new(false),
            shows_details: Cell::new(*self.values().get("ShowImageSearchDiagnostics") == true),
            typed: Timer::default(),
            changes: Timer::default(),
            index: Timer::default(),
            scrolled: Timer::default(),
            files: Timer::default(),
            resized: Timer::default(),
        });
        history.listen();
        self.history.replace(Some(history));
    }
}

/// The captures and the settings, with the controls around them.
fn frame(settings: &gtk4::ScrolledWindow, texts: &Texts, scale: Scale) -> (gtk4::Box, Around) {
    let text = |text: &str| texts.translate(text).into_owned();
    let line = || {
        let line = gtk4::Box::builder().spacing(scale.of(8)).build();
        line.set_margin_start(scale.of(24));
        line.set_margin_end(scale.of(24));
        line.set_margin_bottom(scale.of(8));
        line
    };
    let to_captures = gtk4::ToggleButton::builder().label(text("Captures")).active(true).build();
    let to_settings = gtk4::ToggleButton::builder().label(text("Settings")).group(&to_captures).build();
    let switch = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    switch.add_css_class("linked");
    switch.append(&to_captures);
    switch.append(&to_settings);
    let (select, delete) = (gtk4::Button::new(), gtk4::Button::new());
    delete.add_css_class("destructive-action");
    let top = line();
    top.set_margin_top(scale.of(12));
    top.append(&switch);
    let room = gtk4::Box::builder().hexpand(true).build();
    top.append(&room);
    top.append(&select);
    top.append(&delete);

    let list = |words: &[Words]| {
        let labels: Vec<String> = words.iter().map(|words| text(words.label)).collect();
        let list = gtk4::DropDown::from_strings(&labels.iter().map(String::as_str).collect::<Vec<_>>());
        list.set_hexpand(true);
        begin_at_chosen(&list);
        list
    };
    let tab = list(&Tab::ALL.map(Tab::words));
    tip(&tab, &text("Choose the history category"));
    describe(&tab, &text("History category"), "");
    let (uploads, provider) = (list(&Uploads::ALL.map(Uploads::words)), list(&[]));
    let choices = line();
    choices.set_homogeneous(true);
    choices.append(&tab);
    choices.append(&uploads);
    choices.append(&provider);

    let search = gtk4::SearchEntry::builder().hexpand(true).build();
    let menu = gio::Menu::new();
    let sources = gio::Menu::new();
    let exact = gio::Menu::new();
    for (name, says, _, bit) in CHECKS {
        let section = if bit == 0 { &exact } else { &sources };
        section.append(Some(&text(says)), Some(&format!("filter.{name}")));
    }
    menu.append_section(None, &sources);
    menu.append_section(None, &exact);
    let filters = gtk4::MenuButton::builder().label(text("Filters")).menu_model(&menu).build();
    if let Some(over) = filters.popover() {
        without_arrow(&over);
    }
    tip(&filters, &text("Choose image search sources and exact matching"));
    describe(&filters, &text("Image search filters"), &text("Open search source and exact-match options for History."));
    let checks = gio::SimpleActionGroup::new();
    let searching = line();
    searching.append(&search);
    searching.append(&filters);

    let index = gtk4::Button::builder().halign(gtk4::Align::Start).visible(false).build();
    let busy = gtk4::Spinner::builder().visible(false).build();
    let work = line();
    work.append(&index);
    work.append(&busy);

    let cards = gtk4::Fixed::builder().halign(gtk4::Align::Start).valign(gtk4::Align::Start).build();
    cards.set_margin_start(scale.of(24));
    cards.set_margin_end(scale.of(24));
    cards.set_margin_bottom(scale.of(16));
    // The places are counted from the left, also in Arabic: `mirrored` turns them.
    cards.set_direction(gtk4::TextDirection::Ltr);
    // Never would keep the window as wide as the cards are now.
    let scroll = gtk4::ScrolledWindow::builder().hscrollbar_policy(gtk4::PolicyType::External).vexpand(true).child(&cards).build();
    let empty_title = heading("", "title-2");
    let empty_detail = label("", &["dim-label"]);
    for text in [&empty_title, &empty_detail] {
        text.set_xalign(0.5);
        text.set_justify(gtk4::Justification::Center);
        text.set_max_width_chars(40);
    }
    let retry = gtk4::Button::builder().label(text("Retry")).halign(gtk4::Align::Center).build();
    let empty = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(scale.of(8))
        .halign(gtk4::Align::Center)
        .valign(gtk4::Align::Center)
        .visible(false)
        .build();
    empty.append(&empty_title);
    empty.append(&empty_detail);
    empty.append(&retry);
    let over = gtk4::Overlay::builder().child(&scroll).vexpand(true).build();
    over.add_overlay(&empty);

    let (count, status) = (label("", &["dim-label", "caption"]), label("", &["dim-label", "caption"]));
    let bottom = line();
    bottom.set_margin_top(scale.of(4));
    bottom.append(&count);
    bottom.append(&status);

    let captures = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    for part in [&choices, &searching, &work] {
        captures.append(part);
    }
    captures.append(&over);
    captures.append(&bottom);
    let both = gtk4::Stack::new();
    both.add_named(&captures, Some("captures"));
    both.add_named(settings, Some("settings"));
    let view = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    view.append(&top);
    view.append(&both);
    view.insert_action_group("filter", Some(&checks));
    let around = Around {
        both, to_captures, to_settings, select, delete, tab, uploads, provider, searching, search, filters, checks, index, busy, scroll, cards, empty,
        empty_title, empty_detail, retry, count, status,
    };
    (view, around)
}

fn chosen(list: &gtk4::DropDown, run: fn(&Gallery, &Window, usize)) {
    list.connect_selected_notify(move |list| {
        let index = list.selected();
        with_history(|window, history| {
            if index != gtk4::INVALID_LIST_POSITION && !history.filling.get() {
                run(history, window, index as usize);
            }
        });
    });
}

impl Gallery {
    /// Between the captures and the settings.
    pub fn show_settings(&self, settings: bool) {
        if settings {
            self.around.to_settings.set_active(true);
        } else {
            self.around.to_captures.set_active(true);
        }
        self.around.both.set_visible_child_name(if settings { "settings" } else { "captures" });
        self.around.select.set_visible(!settings);
        self.around.delete.set_visible(!settings);
    }

    fn listen(&self) {
        let around = &self.around;
        around.to_settings.connect_active_notify(|button| {
            let settings = button.is_active();
            with_history(|_, history| history.show_settings(settings));
        });
        around.select.connect_clicked(|_| {
            with_history(|window, history| {
                let on = history.page.borrow().is_selecting();
                history.page.borrow_mut().set_selecting(!on);
                history.mark_all();
                history.show_status(window);
            });
        });
        around.delete.connect_clicked(|_| with_history(|window, history| history.delete_many(window)));
        around.retry.connect_clicked(|_| with_history(|window, history| history.load(window)));
        around.index.connect_clicked(|_| {
            with_history(|window, history| {
                history.read_screenshots(window);
                history.show_status(window);
            });
        });
        chosen(&around.tab, |history, window, i| {
            history.page.borrow_mut().open(Tab::ALL[i.min(Tab::ALL.len() - 1)]);
            history.providers.replace(None);
            history.heights.borrow_mut().clear();
            history.filled(|| history.around.search.set_text(""));
            history.to_top();
            history.changed(window);
            history.load(window);
        });
        chosen(&around.uploads, |history, window, i| {
            history.page.borrow_mut().set_uploads(Uploads::ALL[i.min(Uploads::ALL.len() - 1)]);
            history.to_top();
            history.changed(window);
        });
        chosen(&around.provider, |history, window, i| {
            let provider = history.providers.borrow().as_ref().and_then(|all| all.get(i.checked_sub(1)?).cloned()).unwrap_or_default();
            history.page.borrow_mut().set_provider(&provider);
            history.to_top();
            history.changed(window);
        });
        around.search.connect_changed(|_| {
            with_history(|_, history| {
                if !history.filling.get() {
                    let patience = history.page.borrow().patience_ms();
                    history.typed.start(patience, |window, history| history.search_typed(window));
                }
            });
        });
        around.search.connect_stop_search(|search| search.set_text(""));
        for (name, _, key, bit) in CHECKS {
            let action = gio::SimpleAction::new_stateful(name, None, &false.to_variant());
            action.connect_activate(move |_, _| {
                with(|window| {
                    window.change(|values| {
                        let old = values.get(key).clone();
                        let new = if bit == 0 { json!(old != true) } else { json!(old.as_i64().unwrap_or(3) ^ bit) };
                        values.write(Setting::Key(key), new)
                    });
                });
                // Also when nothing was saved.
                with_history(|window, history| history.show_status(window));
            });
            around.checks.add_action(&action);
        }
        // Not at once: GTK can be giving everything its place. It is still before the next picture on the screen.
        around.scroll.vadjustment().connect_value_changed(|_| {
            with_history(|_, history| history.scrolled.start(0, |_, history| history.make_cards(false)));
        });
        let resized = |_: &gtk4::Adjustment| {
            with_history(|_, history| {
                history.resized.start(0, |_, history| {
                    if history.free_width() != history.width.get() {
                        history.heights.borrow_mut().clear();
                        history.place();
                    } else {
                        history.make_cards(false);
                    }
                });
            });
        };
        around.scroll.hadjustment().connect_page_size_notify(resized);
        around.scroll.vadjustment().connect_page_size_notify(resized);
    }

    /// What `change` does to the controls is not from the user.
    fn filled(&self, change: impl FnOnce()) {
        let before = self.filling.replace(true);
        change();
        self.filling.set(before);
    }

    fn to_top(&self) {
        self.around.scroll.vadjustment().set_value(0.0);
    }

    // What is in the list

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
                send(move |window, history| {
                    if history.asked.get() == ask {
                        history.loaded(window, data);
                    }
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

    /// Files can be changed by others while someone looks at them here.
    fn look_again(&self) {
        let wait = self.shelf.look_again_after(self.page.borrow().all().len());
        self.files.start(wait.as_millis() as u32, |window, history| {
            if is_there(window.page.get()) {
                history.shelf.look_at_files(false);
                history.look_again();
            }
        });
    }

    fn read_screenshots(&self, window: &Window) {
        let entries = self.page.borrow().entries();
        if let (Some(indexer), false) = (self.shelf.indexer(), entries.is_empty()) {
            let language = window.values().text("OcrLanguageTag").to_owned();
            indexer.request(entries, &language, false);
        }
    }

    /// It looks at every file, so on another thread.
    fn count_unread(&self, window: &Window) {
        let (entries, language) = (self.page.borrow().entries(), window.values().text("OcrLanguageTag").to_owned());
        let Some(indexer) = self.shelf.indexer().filter(|_| self.page.borrow().tab() == Tab::Images) else { return };
        std::thread::spawn(move || {
            let count = indexer.count_unread(&entries, &language);
            send(move |window, history| {
                history.unread.set(count);
                history.show_status(window);
            });
        });
    }

    fn search_typed(&self, window: &Window) {
        let query = self.around.search.text();
        if self.page.borrow().query() != query {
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
            send(move |window, history| {
                history.searching.set(false);
                let is_same = history.page.borrow().search() == search;
                if is_same {
                    history.page.borrow_mut().found(&query, found.as_deref());
                }
                history.changed(window);
            });
        });
    }

    /// Other items are shown, or the same ones look different.
    fn changed(&self, window: &Window) {
        self.search(window);
        let days = self.page.borrow().items().map(|item| SystemDates.clock(item.at()).day_number).collect();
        self.days.replace(days);
        self.place();
        self.show_status(window);
    }

    // Everything around the cards

    fn show_status(&self, window: &Window) {
        let texts = window.texts();
        let progress = self.shelf.indexer().map(|indexer| indexer.progress()).unwrap_or_default();
        let page = self.page.borrow();
        let (buttons, count, empty) = (page.buttons(&texts), page.count(&texts), page.empty(&texts));
        let (status, index) = (page.search_status(&progress, &texts), page.index_button(&progress, self.unread.get(), &texts));
        let (words, search, tab) = (page.search_words(progress.is_running()), page.search(), page.tab());
        let (of_uploads, providers, provider) = (page.upload_filter_words(&texts), page.providers(), page.provider().to_owned());
        let is_waiting = progress.is_running() || self.searching.get() || page.state() == State::Loading;
        // Controls can tell about a change at once, and that needs the page too.
        drop(page);

        let around = &self.around;
        let press = |button: &gtk4::Button, label: &str, says: &str, help: &str, enabled: bool| {
            relabel(button, label);
            tip(button, help);
            describe(button, says, help);
            button.set_sensitive(enabled);
        };
        press(&around.select, &buttons.select, &buttons.select_help, &buttons.select_help, buttons.can_select);
        press(&around.delete, &buttons.delete, &buttons.delete_name, &buttons.delete_help, buttons.can_delete);
        if let Some(index) = &index {
            press(&around.index, &index.label, &index.label, &index.help, index.enabled);
        }
        around.index.set_visible(index.is_some());
        around.busy.set_visible(is_waiting);
        around.busy.set_spinning(is_waiting);
        around.count.set_text(&count);
        around.status.set_text(&status);

        around.empty.set_visible(empty.is_some());
        if let Some(empty) = empty {
            around.empty_title.set_text(&empty.title);
            around.empty_detail.set_text(&empty.detail);
            around.retry.set_visible(empty.can_retry);
        }

        around.searching.set_visible(words.is_some());
        around.filters.set_visible(tab == Tab::Images);
        if let Some(words) = words {
            around.search.set_property("placeholder-text", &*texts.translate(words.label));
            describe(&around.search, &texts.translate(words.name), &texts.translate(words.help));
        }
        for ((name, ..), on) in CHECKS.iter().zip([search.sources.name, search.sources.text, search.exact]) {
            around.checks.change_action_state(name, &on.to_variant());
        }
        for (list, (says, help)) in [&around.uploads, &around.provider].into_iter().zip(&of_uploads) {
            tip(list, help);
            describe(list, says, help);
            list.set_visible(tab.has_files());
        }
        self.show_providers(providers, &provider, &texts);
    }

    fn show_providers(&self, all: Vec<String>, chosen: &str, texts: &Texts) {
        let list = &self.around.provider;
        if self.providers.borrow().as_ref() != Some(&all) {
            let first = texts.translate("All providers");
            let names: Vec<&str> = std::iter::once(&*first).chain(all.iter().map(String::as_str)).collect();
            self.filled(|| list.set_model(Some(&gtk4::StringList::new(&names))));
            self.providers.replace(Some(all));
        }
        let at = self.providers.borrow().iter().flatten().position(|one| one.eq_ignore_ascii_case(chosen)).map_or(0, |i| i + 1) as u32;
        if list.selected() != at {
            self.filled(|| list.set_selected(at));
        }
    }

    // Cards

    /// All sizes here are those before the user made everything larger or smaller.
    fn free_width(&self) -> f64 {
        (self.around.scroll.hadjustment().page_size() / self.scale.times() - 48.0).max(0.0)
    }

    /// Gives every card its place, and makes those that can be seen.
    fn place(&self) {
        let width = self.free_width();
        self.width.set(width);
        // The page is not on the screen yet. It tells when it has a size.
        if width == 0.0 {
            return;
        }
        let mut texts = None;
        with(|window| texts = Some(window.texts()));
        let Some(texts) = texts else { return };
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
        let known = self.heights.borrow();
        let opened = (0..page.len()).filter(|i| !known.is_empty() && page.is_opened(*i));
        let heights = opened.filter_map(|i| Some((i, *known.get(&page.item(i)?.key())?))).collect();
        let days = self.days.borrow();
        let day = |i: usize| days.get(i).copied().unwrap_or(0);
        let layout = arrange(page.tab(), width, page.len(), &heights, &lines, page.has_days().then_some(&day));
        drop((page, known, days));
        let dots = |size: f64| (size * self.scale.times()).round() as i32;
        self.around.cards.set_size_request(dots(width), dots(layout.height));
        self.layout.replace(layout);
        self.make_cards(true);
    }

    /// `again`: the places are other ones. Else only those are made that came into the view.
    fn make_cards(&self, again: bool) {
        let mut texts = None;
        with(|window| texts = Some(window.texts()));
        let Some(texts) = texts else { return };
        let way = self.around.scroll.vadjustment();
        let (top, view) = (way.value() / self.scale.times(), way.page_size() / self.scale.times());
        let (range, near) = {
            let layout = self.layout.borrow();
            let (made, kept) = (around(top, view, 0.5), around(top, view, 1.5));
            (layout.between(made.start, made.end), layout.between(kept.start, kept.end))
        };
        let focused = if again { self.focused() } else { None };
        let mut old = Vec::new();
        {
            let mut made = self.made.borrow_mut();
            let gone: Vec<usize> = made.keys().copied().filter(|n| again || !near.contains(n)).collect();
            old.extend(gone.iter().filter_map(|n| made.remove(n)));
        }
        for n in range {
            if !self.made.borrow().contains_key(&n) {
                self.make_card(n, &mut old, &texts);
            }
        }
        for card in old {
            self.around.cards.remove(&card.card.whole);
        }
        if let Some(focused) = focused {
            self.focus_again(&focused);
        }
        self.fill_pictures();
        let layout = self.layout.borrow();
        let page = self.page.borrow();
        let first = layout.pictures_first(top, top + view).into_iter().filter_map(|i| match page.item(i)? {
            Item::File(entry) => Some(entry.clone()),
            Item::Note(_) => None,
        });
        self.thumbnails.want(first.filter(|entry| self.thumbnails.get(entry).is_none()));
    }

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

    /// Takes one from `old` when it is the same.
    fn make_card(&self, n: usize, old: &mut Vec<Shown>, texts: &Texts) {
        let Some(at) = self.layout.borrow().places.get(n).copied() else { return };
        let size = (at.w, self.layout.borrow().picture);
        let page = self.page.borrow();
        let (Place::Day(i) | Place::Card(i)) = at.place;
        let Some(item) = page.item(i).cloned() else { return };
        let (tab, is_day) = (page.tab(), matches!(at.place, Place::Day(_)));
        let is_opened = !is_day && page.is_opened(i);
        drop(page);

        // What the card says comes first: with the same words the old one can stay.
        let when = |note: &Note| format!("{} {tab:?} {is_opened} {}", ago(note.captured_at, &SystemDates, texts), note.text);
        let mut of_file = None;
        let (key, looks) = match &item {
            _ if is_day => {
                let title = day_title(&SystemDates.clock(item.at()), &SystemDates, texts);
                (format!("day {title}"), title)
            }
            Item::File(entry) => {
                let [status, found, details] = self.details(entry, texts);
                let info = info(entry, &status, &found, &SystemDates, texts);
                let looks = format!("{info:?} {details} {size:?} {:?}", entry.kind);
                of_file = Some((info, details));
                (item.key(), looks)
            }
            Item::Note(note) => (item.key(), when(note)),
        };
        let same = old.iter().position(|shown| shown.key == key && shown.looks == looks);
        let is_new = same.is_none();
        let shown = match same {
            Some(i) => old.swap_remove(i),
            None => {
                let card = match (&item, of_file) {
                    _ if is_day => cards::day(&looks),
                    (Item::File(entry), Some((info, details))) => cards::file(entry, &info, &details, size, texts, self.scale),
                    (Item::Note(note), _) if tab == Tab::Colors => cards::color(note, &SystemDates, texts, self.scale),
                    (Item::Note(note), _) if tab == Tab::Codes => cards::code(note, &SystemDates, texts, self.scale),
                    (Item::Note(note), _) => cards::text(note, is_opened, &SystemDates, texts, self.scale),
                    (Item::File(_), None) => return,
                };
                if !is_day {
                    listen_to(&card, &key);
                }
                match &item {
                    Item::Note(note) if tab == Tab::Codes && !is_day => {
                        if let Some(image) = code_picture(note) {
                            card.show_picture(&image);
                        }
                    }
                    _ => {}
                }
                let waits = if let (Item::File(entry), false) = (&item, is_day) { Some(entry.clone()) } else { None };
                Shown { key: key.clone(), looks, card, waits }
            }
        };

        let times = self.scale.times();
        let x = mirrored(at.x, at.w, self.width.get(), gtk4::Widget::default_direction() == gtk4::TextDirection::Rtl);
        let whole = shown.card.whole.clone();
        let width = (at.w * times).round() as i32;
        whole.set_size_request(width, if is_opened { -1 } else { (at.h * times).round() as i32 });
        if is_new {
            self.around.cards.put(&whole, (x * times).round(), (at.y * times).round());
        } else {
            self.around.cards.move_(&whole, (x * times).round(), (at.y * times).round());
        }
        if !is_day {
            shown.card.mark(self.page.borrow().is_selecting(), self.page.borrow().is_selected(i));
        }
        self.made.borrow_mut().insert(n, shown);
        // Nobody knows how high all of a text is before it is there. The others then move.
        if is_opened && !self.heights.borrow().contains_key(&key) {
            let (_, high, ..) = whole.measure(gtk4::Orientation::Vertical, width);
            self.heights.borrow_mut().insert(key, (f64::from(high) / times).ceil());
            send(|_, history| history.place());
        }
    }

    fn fill_pictures(&self) {
        for shown in self.made.borrow_mut().values_mut() {
            let Some(small) = shown.waits.as_ref().and_then(|entry| self.thumbnails.get(entry)) else { continue };
            shown.card.show_picture(&small);
            shown.waits = None;
        }
    }

    fn mark_all(&self) {
        for (n, shown) in &*self.made.borrow() {
            if let Some(Place::Card(i)) = self.layout.borrow().places.get(*n).map(|placed| placed.place) {
                shown.card.mark(self.page.borrow().is_selecting(), self.page.borrow().is_selected(i));
            }
        }
    }

    fn focused(&self) -> Option<Focused> {
        let made = self.made.borrow();
        made.iter().find_map(|(n, shown)| Some(Focused { key: shown.key.clone(), place: *n, part: shown.card.focused()? }))
    }

    /// On the same card, or on the one that is in its place now.
    fn focus_again(&self, was: &Focused) {
        let part = {
            let made = self.made.borrow();
            let same = made.values().find(|shown| shown.key == was.key).and_then(|shown| shown.card.part(was.part));
            let near = || made.range(was.place..).chain(made.range(..was.place).rev()).find_map(|(_, shown)| shown.card.part(Part::Card));
            same.or_else(near).cloned()
        };
        if let Some(part) = part.filter(|part| !part.has_focus()) {
            part.grab_focus();
        }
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

    fn press(&self, window: &Window, key: &str) {
        let Some((i, item)) = self.item(key) else { return };
        if self.page.borrow_mut().press(i) {
            self.mark_all();
            return self.show_status(window);
        }
        match &item {
            Item::File(entry) => self.shelf.open(entry),
            Item::Note(note) => self.shelf.copy_note(self.note_kind(), &note.text),
        }
    }

    fn copy(&self, key: &str) {
        match self.item(key) {
            Some((_, Item::File(entry))) => self.shelf.act(Action::Copy, &entry),
            Some((_, Item::Note(note))) => self.shelf.copy_note(self.note_kind(), &note.text),
            None => {}
        }
    }

    /// The link of a code, or more or less of a text.
    fn open(&self, key: &str) {
        let Some((i, Item::Note(note))) = self.item(key) else { return };
        if self.page.borrow().tab() == Tab::Codes {
            if let Some(link) = link_in(&note.text) {
                self.shelf.open_link(&link);
            }
            return;
        }
        let open = !self.page.borrow().is_opened(i);
        self.page.borrow_mut().set_opened(i, open);
        self.place();
    }

    /// True when the key did something.
    fn key(&self, window: &Window, key: &str, pressed: gdk::Key, has_control: bool) -> bool {
        let Some((i, item)) = self.item(key) else { return false };
        let to_end = if window.texts().language.right_to_left { -1 } else { 1 };
        let (across, down) = match pressed {
            gdk::Key::c | gdk::Key::C if has_control => {
                self.copy(key);
                return true;
            }
            gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::space => {
                self.press(window, key);
                return true;
            }
            gdk::Key::Delete => {
                if self.page.borrow().is_selecting() {
                    self.delete_many(window);
                } else if let Item::File(entry) = &item {
                    self.delete_one(window, entry);
                }
                return true;
            }
            gdk::Key::Left => (-to_end, 0),
            gdk::Key::Right => (to_end, 0),
            gdk::Key::Up => (0, -1),
            gdk::Key::Down => (0, 1),
            _ => return false,
        };
        let next = {
            let layout = self.layout.borrow();
            let next = layout.next(i, across, down);
            next.and_then(|next| layout.places.iter().position(|placed| placed.place == Place::Card(next)))
        };
        let Some(n) = next else { return true };
        if !self.made.borrow().contains_key(&n) {
            self.make_card(n, &mut Vec::new(), &window.texts());
        }
        // Scrolling makes other cards, so this must be known before.
        let placed = self.layout.borrow().places.get(n).copied();
        let card = self.made.borrow().get(&n).and_then(|shown| shown.card.card.clone());
        if let (Some(placed), Some(card)) = (placed, card) {
            card.grab_focus();
            let (way, times) = (self.around.scroll.vadjustment(), self.scale.times());
            way.clamp_page((placed.y - 8.0) * times, (placed.y + placed.h + 8.0) * times);
        }
        true
    }

    /// Below its button, or where the pointer is.
    fn open_menu(&self, window: &Window, key: &str, over: &gtk4::Widget, at: Option<(f64, f64)>) {
        let Some((_, Item::File(entry))) = self.item(key) else { return };
        let exists = std::path::Path::new(&entry.path).exists();
        let list = menu(&entry, exists, self.shelf.is_uploading(&entry), &window.texts());
        let line = |one: MenuItem| {
            let (key, action) = (key.to_owned(), one.action);
            Line::new(one.label, one.enabled, move || {
                with_history(|window, history| match history.item(&key) {
                    Some((_, Item::File(entry))) if action == Action::Delete => history.delete_one(window, &entry),
                    Some((_, Item::File(entry))) => history.shelf.act(action, &entry),
                    _ => {}
                });
            })
        };
        let lines = list.into_iter().map(|one| match one {
            Menu::Item(one) => line(one),
            Menu::Under(label, all) => Line::Under(label, all.into_iter().map(line).collect()),
            Menu::Line => Line::Gap,
        });
        menus::show(lines.collect(), &window.window, over, at);
    }

    fn delete_one(&self, window: &Window, entry: &Arc<Entry>) {
        let (question, entry) = (Page::ask_delete(entry, &window.texts()), entry.clone());
        window.ask(vec![question], true, move |_| with_history(|_, history| history.shelf.delete(Delete::Entries(vec![entry]))));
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

    /// The file of a card, for another program.
    fn file(&self, key: &str) -> Option<gio::File> {
        let Some((_, Item::File(entry))) = self.item(key) else { return None };
        std::path::Path::new(&entry.path).is_file().then(|| gio::File::for_path(&entry.path))
    }
}

fn listen_to(shown: &Card, key: &str) {
    let Some(card) = &shown.card else { return };
    let click = gtk4::GestureClick::builder().button(gdk::BUTTON_PRIMARY).build();
    let of = key.to_owned();
    click.connect_released(move |click, _, x, y| {
        let Some(card) = click.widget().filter(|card| card.contains(x, y)) else { return };
        // A click alone does not give it the keyboard, and then Delete would go to another button.
        card.grab_focus();
        with_history(|window, history| history.press(window, &of));
    });
    card.add_controller(click);

    let keys = gtk4::EventControllerKey::new();
    let of = key.to_owned();
    keys.connect_key_pressed(move |_, pressed, _, state| {
        let mut is_mine = false;
        with_history(|window, history| is_mine = history.key(window, &of, pressed, state.contains(gdk::ModifierType::CONTROL_MASK)));
        if is_mine { glib::Propagation::Stop } else { glib::Propagation::Proceed }
    });
    card.add_controller(keys);

    for (button, run) in [
        (&shown.copy, (|_, history, key| history.copy(key)) as fn(&Window, &Gallery, &str)),
        (&shown.open, |_, history, key| history.open(key)),
        (&shown.more, |window, history, key| {
            let button = history.made.borrow().values().find(|shown| shown.key == key).and_then(|shown| shown.card.more.clone());
            if let Some(button) = button {
                history.open_menu(window, key, button.upcast_ref(), None);
            }
        }),
    ] {
        if let Some(button) = button {
            let of = key.to_owned();
            button.connect_clicked(move |_| with_history(|window, history| run(window, history, &of)));
        }
    }
    if shown.more.is_none() {
        return;
    }
    let (of, over) = (key.to_owned(), card.downgrade());
    menus::when_asked(card, move |at| {
        if let Some(over) = over.upgrade() {
            with_history(|window, history| history.open_menu(window, &of, over.upcast_ref(), at));
        }
    });

    let drag = gtk4::DragSource::builder().actions(gdk::DragAction::COPY).build();
    let of = key.to_owned();
    drag.connect_prepare(move |_, _, _| {
        let mut file = None;
        with_history(|_, history| file = history.file(&of));
        // GTK gives it to other programs as the address of a file, which is what they expect.
        file.map(|file| gdk::ContentProvider::for_value(&file.to_value()))
    });
    drag.connect_drag_begin(|drag, _| drag.set_icon(Some(&gtk4::WidgetPaintable::new(drag.widget().as_ref())), 16, 16));
    stop_with_escape(&drag);
    card.add_controller(drag);
}
