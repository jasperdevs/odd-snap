//! The captures on the History page. `oddsnap_gallery::Page` knows what is shown, this makes the cards that can be seen
//! and tells the app what to do with them.

use crate::bindings::*;
use crate::cards::{self, CARDS};
use crate::dates::WindowsDates;
use crate::logos;
use crate::look::stay_flat;
use crate::motion::{self, Held};
use crate::window::{with, Window};
use crate::xaml::{boxed, find, load, on_click, reported, routed, set_text, show};
use oddsnap_core::image::Image;
use oddsnap_gallery::*;
use oddsnap_history::{Entry, Note, NoteKind, Sources};
use oddsnap_languages::Texts;
use oddsnap_pages::{pages, Setting};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows_collections::IVectorView;
use windows_core::{interface, IInspectable, IUnknown, IUnknown_Vtbl, Interface, Ref, Result, HRESULT, HSTRING};
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, PostMessageW, SM_SWAPBUTTON, WM_APP};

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
    /// The left button of the mouse is down. It can wait here until the button is up.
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
    reported(with_history(|window, _| {
        window.set_timer(CHANGED, 300);
        Ok(())
    }));
}

/// `Reads::changed`, but on the thread of the window.
pub fn index_changed() {
    reported(with_history(|window, history| {
        if !history.index_waits.replace(true) {
            window.set_timer(INDEX, 1250);
        }
        history.show_status(window)
    }));
}

/// There is something in the mail.
pub const MAIL: u32 = WM_APP + 0x51;
/// Timers: the user stopped typing, history changed, the search index changed.
const TYPED: usize = 0x51;
const CHANGED: usize = 0x52;
const INDEX: usize = 0x53;
const FILES: usize = 0x54;

type Letter = Box<dyn FnOnce(&Window) -> Result<()> + Send>;

/// Other threads leave here what has to happen on the thread of the window.
#[derive(Clone)]
pub struct Mail {
    to: isize,
    letters: Arc<Mutex<Vec<Letter>>>,
}

impl Mail {
    pub fn new(to: HWND) -> Self {
        Self { to: to as isize, letters: Arc::default() }
    }

    fn send(&self, letter: impl FnOnce(&Window) -> Result<()> + Send + 'static) {
        self.letters.lock().unwrap_or_else(|broken| broken.into_inner()).push(Box::new(letter));
        // SAFETY: a window that is gone only makes this fail.
        unsafe { PostMessageW(self.to as HWND, MAIL, 0, 0) };
    }

    pub fn open(&self, window: &Window) {
        let letters = std::mem::take(&mut *self.letters.lock().unwrap_or_else(|broken| broken.into_inner()));
        for letter in letters {
            reported(letter(window));
        }
    }
}

/// `robuffer.h`. It is in no metadata.
#[interface("905a0fef-bc53-11df-8c49-001e4fc686da")]
unsafe trait Bytes: IUnknown {
    fn bytes(&self, bytes: *mut *mut u8) -> HRESULT;
}

/// A picture for the controls. They want colors that are multiplied with how much of them there is.
pub fn picture(image: &Image) -> Result<WriteableBitmap> {
    let bitmap = WriteableBitmap::CreateInstanceWithDimensions(image.width, image.height)?;
    let buffer = bitmap.PixelBuffer()?;
    let bytes = multiplied(&image.pixels);
    let mut to = std::ptr::null_mut();
    // SAFETY: the buffer has four bytes for each pixel, which is checked, and lives until the copy is done.
    unsafe {
        buffer.cast::<Bytes>()?.bytes(&mut to).ok()?;
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), to, bytes.len().min(buffer.Capacity()? as usize));
    }
    bitmap.Invalidate()?;
    Ok(bitmap)
}

fn multiplied(pixels: &[u32]) -> Vec<u8> {
    let bytes = |pixel: &u32| {
        let [b, g, r, a] = pixel.to_le_bytes();
        let part = |c: u8| ((u32::from(c) * u32::from(a) + 127) / 255) as u8;
        [part(b), part(g), part(r), a]
    };
    pixels.iter().flat_map(bytes).collect()
}

struct Card {
    key: String,
    /// The same text makes the same card, so an old one can stay.
    xaml: String,
    element: FrameworkElement,
    /// It still has none.
    waits: Option<Arc<Entry>>,
    /// `OVER`, `FOCUSED` and `MENU`.
    used: Cell<u8>,
}

/// Why the "..." of a card is shown.
const OVER: u8 = 1;
const FOCUSED: u8 = 2;
const MENU: u8 = 4;

/// Where the keyboard was before the cards were made again.
struct Focused {
    key: String,
    place: usize,
    control: &'static str,
    state: FocusState,
}

/// The controls of a card that can have the keyboard.
const CONTROLS: [&str; 4] = ["card", "more", "open", "copy"];

pub struct Gallery {
    shelf: Rc<dyn Shelf>,
    view: FrameworkElement,
    page: RefCell<Page>,
    thumbnails: Thumbnails,
    layout: RefCell<Layout>,
    /// By their number in the layout.
    made: RefCell<BTreeMap<usize, Card>>,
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
    pressed_at: Cell<Option<POINT>>,
    shows_details: Cell<bool>,
}

pub fn is_there(p: usize) -> bool {
    pages()[p].title == "History" && SHELF.with_borrow(Option::is_some)
}

fn with_history(run: impl FnOnce(&Window, &Gallery) -> Result<()>) -> Result<()> {
    with(|window| {
        let history = window.history.borrow().clone();
        history.map_or(Ok(()), |history| run(window, &history))
    })
}

/// Between the captures and the settings.
pub fn show_settings(page: &FrameworkElement, settings: bool) -> Result<()> {
    let mut tabs = [("h_to_captures", "h_captures"), ("h_to_settings", "h_settings")];
    if !settings {
        tabs.reverse();
    }
    let [(from, _), (to, view)] = tabs;
    let (to, view): (ToggleButton, UIElement) = (find(page, to)?, find(page, view)?);
    let is_new = view.Visibility()? == Visibility::Collapsed;
    to.SetIsChecked(&PropertyValue::CreateBoolean(true)?.cast::<IReference<bool>>()?)?;
    for (name, shown) in [("h_settings", settings), ("h_captures", !settings), ("h_buttons", !settings)] {
        show(&find::<UIElement>(page, name)?, shown)?;
    }
    // Pressing the tab comes here again, and by then the view is there.
    if is_new {
        motion::slide(&view, if settings { motion::From::End } else { motion::From::Start })?;
        motion::move_bar(&find::<DependencyObject>(page, from)?, &to.cast()?, 'X')?;
    }
    Ok(())
}

fn search_of(window: &Window) -> Search {
    let values = window.values();
    let sources = values.get("ImageSearchSources").as_i64().unwrap_or(3);
    let on = |key: &str| *values.get(key) == true;
    Search { bar: on("ShowImageSearchBar"), sources: Sources { name: sources & 1 != 0, text: sources & 2 != 0 }, exact: on("ImageSearchExactMatch") }
}

/// The key of the item that a text of the layout is about, and how it is made.
fn write(page: &Page, place: Place, picture: f64, details: &dyn Fn(&Entry) -> [String; 3], texts: &Texts) -> Option<(String, String)> {
    let i = match place {
        Place::Day(i) => {
            let title = day_title(&WindowsDates.clock(page.item(i)?.at()), &WindowsDates, texts);
            return Some((format!("day {title}"), cards::day(&title)));
        }
        Place::Card(i) => i,
    };
    let item = page.item(i)?;
    let xaml = match (item, page.tab()) {
        (Item::File(entry), _) => {
            let [status, found, details] = details(entry);
            cards::file(entry, &info(entry, &status, &found, &WindowsDates, texts), &details, picture, texts)
        }
        (Item::Note(note), Tab::Colors) => cards::color(note, &WindowsDates, texts),
        (Item::Note(note), Tab::Codes) => cards::code(note, &WindowsDates, texts),
        (Item::Note(note), _) => cards::text(note, page.is_opened(i), &WindowsDates, texts),
    };
    Some((item.key(), xaml))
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

impl Window {
    pub fn history_timer(&self, id: usize) -> Result<()> {
        with_history(|window, history| match id {
            // The page is only made ahead. It reads everything once someone looks at it.
            CHANGED | INDEX if history.asked.get() == 0 => {
                history.index_waits.set(false);
                Ok(())
            }
            TYPED => history.typed(window),
            FILES if is_there(window.page.get()) => {
                history.shelf.look_at_files(false);
                history.look_again(window);
                Ok(())
            }
            CHANGED => history.load(window),
            INDEX => {
                history.index_waits.set(false);
                history.page.borrow_mut().index_changed();
                history.search(window)?;
                history.count_unread(window);
                history.show_status(window)
            }
            _ => Ok(()),
        })
    }

    /// Someone looks at the page now, and what is on it can be old.
    pub fn history_shown(&self, p: usize) -> Result<()> {
        if !is_there(p) {
            return Ok(());
        }
        with_history(|window, history| {
            history.shelf.look_at_files(true);
            history.look_again(window);
            history.load(window)
        })
    }

    /// A setting can be different.
    pub fn history_follows(&self) -> Result<()> {
        with_history(|window, history| {
            let (new, details) = (search_of(window), *window.values().get("ShowImageSearchDiagnostics") == true);
            let is_new = history.page.borrow().search() != new || history.shows_details.replace(details) != details;
            history.page.borrow_mut().set_search(new);
            if is_new { history.changed(window) } else { Ok(()) }
        })
    }

    pub fn start_history(&self, view: &FrameworkElement) -> Result<()> {
        let Some(shelf) = SHELF.with_borrow(Clone::clone) else { return Ok(()) };
        let mail = self.mail.clone();
        let thumbnails = Thumbnails::new(shelf.pictures(), move |_| mail.send(|_| with_history(|_, history| history.fill_pictures())));
        let history = Gallery {
            shelf, view: view.clone(), page: RefCell::new(Page::new(search_of(self))), thumbnails, layout: RefCell::default(), made: RefCell::default(),
            days: RefCell::default(), heights: RefCell::default(), width: Cell::new(0.0), asked: Cell::new(0), searching: Cell::new(false),
            index_waits: Cell::new(false), unread: Cell::new(0), providers: RefCell::new(None), filling: Cell::new(false), pressed_at: Cell::new(None),
            shows_details: Cell::new(*self.values().get("ShowImageSearchDiagnostics") == true),
        };
        history.listen()?;
        self.history.replace(Some(Rc::new(history)));
        Ok(())
    }
}

impl Gallery {
    fn find<T: Interface>(&self, name: &str) -> Result<T> {
        find(&self.view, name)
    }

    fn listen(&self) -> Result<()> {
        for (name, settings) in [("h_to_captures", false), ("h_to_settings", true)] {
            self.find::<ToggleButton>(name)?.Checked(&routed(move |_| with_history(|_, history| show_settings(&history.view, settings))))?;
        }
        on_click(&self.find("h_select")?, |_| {
            with_history(|window, history| {
                let on = history.page.borrow().is_selecting();
                history.page.borrow_mut().set_selecting(!on);
                history.mark_all()?;
                history.show_status(window)
            })
        })?;
        on_click(&self.find("h_delete")?, |_| with_history(|window, history| history.delete_many(window)))?;
        on_click(&self.find("h_retry")?, |_| with_history(|window, history| history.load(window)))?;
        on_click(&self.find("h_index")?, |_| {
            with_history(|window, history| {
                history.read_screenshots(window);
                history.show_status(window)
            })
        })?;
        let chosen = |name: &'static str, run: fn(&Gallery, &Window, usize) -> Result<()>| {
            let list: Selector = self.find(name)?;
            stay_flat(&list.cast()?)?;
            list.SelectionChanged(&SelectionChangedEventHandler::new(move |list, _| {
                let index = list.ok()?.cast::<Selector>()?.SelectedIndex()?;
                reported(with_history(|window, history| match usize::try_from(index) {
                    Ok(index) if !history.filling.get() => run(history, window, index),
                    _ => Ok(()),
                }));
                Ok(())
            }))
        };
        chosen("h_tab", |history, window, i| {
            history.page.borrow_mut().open(Tab::ALL[i.min(Tab::ALL.len() - 1)]);
            history.providers.replace(None);
            history.heights.borrow_mut().clear();
            let query = history.find::<TextBox>("h_search")?;
            history.filled(|| query.SetText(&HSTRING::new()))?;
            history.to_top()?;
            history.changed(window)?;
            history.load(window)
        })?;
        chosen("h_uploads", |history, window, i| {
            history.page.borrow_mut().set_uploads(Uploads::ALL[i.min(Uploads::ALL.len() - 1)]);
            history.to_top()?;
            history.changed(window)
        })?;
        chosen("h_provider", |history, window, i| {
            let provider = history.providers.borrow().as_ref().and_then(|all| all.get(i.checked_sub(1)?).cloned()).unwrap_or_default();
            history.page.borrow_mut().set_provider(&provider);
            history.to_top()?;
            history.changed(window)
        })?;

        let search: TextBox = self.find("h_search")?;
        search.TextChanged(&TextChangedEventHandler::new(|_, _| {
            reported(with_history(|window, history| {
                if !history.filling.get() {
                    window.set_timer(TYPED, history.page.borrow().patience_ms());
                }
                Ok(())
            }));
            Ok(())
        }))?;
        search.KeyDown(&KeyEventHandler::new(|field, key: Ref<KeyRoutedEventArgs>| {
            if key.ok()?.Key()?.0 as u16 == VK_ESCAPE {
                field.ok()?.cast::<TextBox>()?.SetText(&HSTRING::new())?;
                key.ok()?.SetHandled(true)?;
            }
            Ok(())
        }))?;
        for (name, key, bit) in [("h_by_name", "ImageSearchSources", 1), ("h_by_text", "ImageSearchSources", 2), ("h_exact", "ImageSearchExactMatch", 0)] {
            self.find::<MenuFlyoutItem>(name)?.Click(&routed(move |_| {
                with(|window| {
                    window.change(|values| {
                        let old = values.get(key).clone();
                        let new = if bit == 0 { json!(old != true) } else { json!(old.as_i64().unwrap_or(3) ^ bit) };
                        values.write(Setting::Key(key), new)
                    })?;
                    // The item changed itself already, even when nothing was saved.
                    with_history(|window, history| history.show_status(window))
                })
            }))?;
        }

        let scroll: ScrollViewer = self.find("h_scroll")?;
        scroll.ViewChanged(&EventHandler::<ScrollViewerViewChangedEventArgs>::new(|_, _| {
            reported(with_history(|window, history| history.make_cards(window, false)));
            Ok(())
        }))?;
        scroll.SizeChanged(&SizeChangedEventHandler::new(|_, _| {
            reported(with_history(|window, history| {
                if history.free_width()? != history.width.get() {
                    history.heights.borrow_mut().clear();
                    history.place(window)
                } else {
                    history.make_cards(window, false)
                }
            }));
            Ok(())
        }))?;
        Ok(())
    }

    /// What `change` does to the controls is not from the user.
    fn filled(&self, change: impl FnOnce() -> Result<()>) -> Result<()> {
        let before = self.filling.replace(true);
        let done = change();
        self.filling.set(before);
        done
    }

    fn to_top(&self) -> Result<()> {
        let top = PropertyValue::CreateDouble(0.0)?.cast::<IReference<f64>>()?;
        self.find::<ScrollViewer>("h_scroll")?.ChangeViewWithOptionalAnimation(None, &top, None, true)?;
        Ok(())
    }

    // What is in the list

    fn load(&self, window: &Window) -> Result<()> {
        let ask = self.asked.get().wrapping_add(1);
        self.asked.set(ask);
        let tab = self.page.borrow().tab();
        if self.page.borrow().all().is_empty() {
            self.page.borrow_mut().loading();
        }
        self.show_status(window)?;
        let mail = window.mail.clone();
        self.shelf.load(
            tab,
            Box::new(move |data| {
                mail.send(move |_| with_history(|window, history| if history.asked.get() == ask { history.loaded(window, data) } else { Ok(()) }));
            }),
        );
        Ok(())
    }

    fn loaded(&self, window: &Window, data: Option<Data>) -> Result<()> {
        let is_read = data.is_some();
        self.page.borrow_mut().load(data);
        if is_read && self.page.borrow().tab() == Tab::Images {
            if *window.values().get("AutoIndexImages") == true && self.page.borrow().search().bar {
                self.read_screenshots(window);
            }
            self.count_unread(window);
        }
        self.changed(window)
    }

    /// Files can be changed by others while someone looks at them here.
    fn look_again(&self, window: &Window) {
        window.set_timer(FILES, self.shelf.look_again_after(self.page.borrow().all().len()).as_millis() as u32);
    }

    fn read_screenshots(&self, window: &Window) {
        let entries = self.page.borrow().entries();
        if let (Some(indexer), false) = (self.shelf.indexer(), entries.is_empty()) {
            indexer.request(entries, window.values().text("OcrLanguageTag"), false);
        }
    }

    /// It looks at every file, so on another thread.
    fn count_unread(&self, window: &Window) {
        let (entries, language, mail) = (self.page.borrow().entries(), window.values().text("OcrLanguageTag").to_owned(), window.mail.clone());
        let Some(indexer) = self.shelf.indexer().filter(|_| self.page.borrow().tab() == Tab::Images) else { return };
        std::thread::spawn(move || {
            let count = indexer.count_unread(&entries, &language);
            mail.send(move |_| {
                with_history(|window, history| {
                    history.unread.set(count);
                    history.show_status(window)
                })
            });
        });
    }

    fn typed(&self, window: &Window) -> Result<()> {
        let query = self.find::<TextBox>("h_search")?.Text()?.to_string();
        if self.page.borrow().query() != query {
            self.page.borrow_mut().set_query(&query);
            self.to_top()?;
            self.changed(window)?;
        }
        Ok(())
    }

    /// One search at a time. When it is done, the next question can be another one.
    fn search(&self, window: &Window) -> Result<()> {
        let Some(query) = self.page.borrow().wanted().filter(|_| !self.searching.get()) else { return Ok(()) };
        let Some(indexer) = self.shelf.indexer() else {
            self.page.borrow_mut().found(&query, None);
            return Ok(());
        };
        self.searching.set(true);
        let (entries, search, mail) = (self.page.borrow().entries(), self.page.borrow().search(), window.mail.clone());
        std::thread::spawn(move || {
            let found = indexer.index().search(&entries, &query, search.sources, search.exact).ok();
            mail.send(move |_| {
                with_history(|window, history| {
                    history.searching.set(false);
                    let is_same = history.page.borrow().search() == search;
                    if is_same {
                        history.page.borrow_mut().found(&query, found.as_deref());
                    }
                    history.changed(window)
                })
            });
        });
        Ok(())
    }

    /// Other items are shown, or the same ones look different.
    fn changed(&self, window: &Window) -> Result<()> {
        self.search(window)?;
        let days = self.page.borrow().items().map(|item| WindowsDates.clock(item.at()).day_number).collect();
        self.days.replace(days);
        self.place(window)?;
        self.show_status(window)
    }

    // Everything around the cards

    fn show_status(&self, window: &Window) -> Result<()> {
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

        let press = |name: &str, label: &str, says: &str, help: &str, enabled: bool| -> Result<()> {
            let button: ContentControl = self.find(name)?;
            button.SetContent(&boxed(label)?)?;
            describe(&button, help, says, help)?;
            button.SetIsEnabled(enabled)
        };
        press("h_select", &buttons.select, &buttons.select_help, &buttons.select_help, buttons.can_select)?;
        press("h_delete", &buttons.delete, &buttons.delete_name, &buttons.delete_help, buttons.can_delete)?;
        if let Some(index) = &index {
            press("h_index", &index.label, &index.label, &index.help, index.enabled)?;
        }
        show(&self.find::<UIElement>("h_index")?, index.is_some())?;
        let busy: ProgressBar = self.find("h_busy")?;
        busy.SetIsIndeterminate(is_waiting)?;
        show(&busy, is_waiting)?;
        set_text(&self.find("h_count")?, &count)?;
        set_text(&self.find("h_status")?, &status)?;

        show(&self.find::<UIElement>("h_empty")?, empty.is_some())?;
        if let Some(empty) = empty {
            set_text(&self.find("h_empty_title")?, &empty.title)?;
            set_text(&self.find("h_empty_detail")?, &empty.detail)?;
            show(&self.find::<UIElement>("h_retry")?, empty.can_retry)?;
        }

        show(&self.find::<UIElement>("h_searching")?, words.is_some())?;
        show(&self.find::<UIElement>("h_filters")?, tab == Tab::Images)?;
        if let Some(words) = words {
            let field: TextBox = self.find("h_search")?;
            field.SetPlaceholderText(&HSTRING::from(&*texts.translate(words.label)))?;
            describe(&field, "", &texts.translate(words.name), &texts.translate(words.help))?;
        }
        for (name, on) in [("h_by_name", search.sources.name), ("h_by_text", search.sources.text), ("h_exact", search.exact)] {
            self.find::<ToggleMenuFlyoutItem>(name)?.SetIsChecked(on)?;
        }
        for (name, (says, help)) in ["h_uploads", "h_provider"].into_iter().zip(&of_uploads) {
            let list: Control = self.find(name)?;
            describe(&list, help, says, help)?;
            show(&list, tab.has_files())?;
        }
        self.show_providers(providers, &provider, &texts)
    }

    fn show_providers(&self, all: Vec<String>, chosen: &str, texts: &Texts) -> Result<()> {
        let list: Selector = self.find("h_provider")?;
        if self.providers.borrow().as_ref() != Some(&all) {
            let first = texts.translate("All providers");
            let items = std::iter::once(&*first).chain(all.iter().map(String::as_str)).map(|name| boxed(name).map(Some));
            let items: Vec<_> = items.collect::<Result<_>>()?;
            self.filled(|| list.SetItemsSource(&IVectorView::<IInspectable>::from(items)))?;
            self.providers.replace(Some(all));
        }
        let at = self.providers.borrow().iter().flatten().position(|one| one.eq_ignore_ascii_case(chosen)).map_or(0, |i| i + 1) as i32;
        if list.SelectedIndex()? != at {
            self.filled(|| list.SetSelectedIndex(at))?;
        }
        Ok(())
    }

    // Cards

    fn free_width(&self) -> Result<f64> {
        Ok((self.find::<FrameworkElement>("h_scroll")?.ActualWidth()? - 48.0).max(0.0))
    }

    /// Gives every card its place, and makes those that can be seen.
    fn place(&self, window: &Window) -> Result<()> {
        let width = self.free_width()?;
        self.width.set(width);
        // The page is not on the screen yet. It tells when it has a size.
        if width == 0.0 {
            return Ok(());
        }
        let page = self.page.borrow();
        let texts = window.texts();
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
        let canvas: FrameworkElement = self.find(CARDS)?;
        canvas.SetWidth(width)?;
        canvas.SetHeight(layout.height)?;
        self.layout.replace(layout);
        self.make_cards(window, true)
    }

    /// `again`: the places are other ones. Else only those are made that came into the view.
    fn make_cards(&self, window: &Window, again: bool) -> Result<()> {
        let scroll: ScrollViewer = self.find("h_scroll")?;
        let (top, view) = (scroll.VerticalOffset()?, scroll.ActualHeight()?);
        let (range, near) = {
            let layout = self.layout.borrow();
            (layout.between(top - view * 0.5, top + view * 1.5), layout.between(top - view * 1.5, top + view * 2.5))
        };
        let focused = if again { self.focused()? } else { None };
        let mut old = Vec::new();
        {
            let mut made = self.made.borrow_mut();
            let gone: Vec<usize> = made.keys().copied().filter(|n| again || !near.contains(n)).collect();
            old.extend(gone.iter().filter_map(|n| made.remove(n)));
        }
        for n in range {
            if !self.made.borrow().contains_key(&n) {
                // One that fails must not take the others with it.
                reported(self.make_card(window, n, &mut old));
            }
        }
        let children = self.find::<Panel>(CARDS)?.Children()?;
        for card in old {
            let mut at = 0;
            if children.IndexOf(&card.element.cast::<UIElement>()?, &mut at)? {
                children.RemoveAt(at)?;
            }
        }
        if let Some(focused) = focused {
            self.focus_again(focused)?;
        }
        self.fill_pictures()?;
        let layout = self.layout.borrow();
        let page = self.page.borrow();
        let first = layout.pictures_first(top, top + view).into_iter().filter_map(|i| match page.item(i)? {
            Item::File(entry) => Some(entry.clone()),
            Item::Note(_) => None,
        });
        self.thumbnails.want(first.filter(|entry| self.thumbnails.get(entry).is_none()));
        Ok(())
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
            diagnostics(record.as_ref(), &text, &entry.file_name, &WindowsDates, texts),
        ]
    }

    /// Takes one from `old` when it is the same.
    fn make_card(&self, window: &Window, n: usize, old: &mut Vec<Card>) -> Result<()> {
        let texts = window.texts();
        let (Some(at), high) = (self.layout.borrow().places.get(n).copied(), self.layout.borrow().picture) else { return Ok(()) };
        let Some((key, xaml)) = write(&self.page.borrow(), at.place, high, &|entry| self.details(entry, &texts), &texts) else { return Ok(()) };
        let same = old.iter().position(|card| card.key == key && card.xaml == xaml);
        let is_new = same.is_none();
        let item = if let Place::Card(i) = at.place { self.page.borrow().item(i).cloned() } else { None };
        let card = match same {
            Some(i) => old.swap_remove(i),
            None => {
                let element: FrameworkElement = load(&xaml)?;
                Held::default().hold(&element)?;
                let waits = if let Some(Item::File(entry)) = &item { Some(entry.clone()) } else { None };
                if let Some(item) = &item {
                    listen_to(&element, &key, item)?;
                }
                Card { key: key.clone(), xaml, element, waits, used: Cell::new(0) }
            }
        };
        let element = card.element.clone();
        Canvas::SetLeft(&element, at.x)?;
        Canvas::SetTop(&element, at.y)?;
        element.SetWidth(at.w)?;
        let is_opened = if let Place::Card(i) = at.place { self.page.borrow().is_opened(i) } else { false };
        element.SetHeight(if is_opened { f64::NAN } else { at.h })?;
        if item.is_some() {
            for (more, name) in CONTROLS.iter().enumerate() {
                if let Ok(control) = find::<Control>(&element, name) {
                    control.SetTabIndex((n * CONTROLS.len() + more) as i32)?;
                }
            }
        }
        self.made.borrow_mut().insert(n, card);
        if is_new {
            self.find::<Panel>(CARDS)?.Children()?.Append(&element)?;
            if let Some(Item::File(entry)) = &item {
                if let Some(logo) = entry.upload_provider.as_deref().and_then(oddsnap_uploads::history_logo).filter(|_| find::<UIElement>(&element, "logo").is_ok()) {
                    logos::fill(&element, "logo", logo, window.is_dark())?;
                }
            }
            if let Some(Item::Note(note)) = &item {
                if self.page.borrow().tab() == Tab::Codes {
                    if let Some(image) = code_picture(note) {
                        find::<ImageBrush>(&element, "picture")?.SetImageSource(&picture(&image)?)?;
                    }
                }
            }
        }
        if let Place::Card(i) = at.place {
            self.mark(&element, i)?;
        }
        // Nobody knows how high all of a text is before it is there. The others then move.
        if is_opened && !self.heights.borrow().contains_key(&key) {
            element.UpdateLayout()?;
            self.heights.borrow_mut().insert(key, element.ActualHeight()?.ceil());
            window.mail.send(|_| with_history(|window, history| history.place(window)));
        }
        Ok(())
    }

    fn fill_pictures(&self) -> Result<()> {
        for card in self.made.borrow_mut().values_mut() {
            let Some(small) = card.waits.as_ref().and_then(|entry| self.thumbnails.get(entry)) else { continue };
            find::<ImageBrush>(&card.element, "picture")?.SetImageSource(&picture(&small)?)?;
            show(&find::<UIElement>(&card.element, "waits")?, false)?;
            card.waits = None;
        }
        Ok(())
    }

    fn mark(&self, element: &FrameworkElement, i: usize) -> Result<()> {
        let (selecting, selected) = (self.page.borrow().is_selecting(), self.page.borrow().is_selected(i));
        for (name, shown) in [("mark", selecting), ("chosen", selected), ("ring", selected)] {
            show(&find::<UIElement>(element, name)?, shown)?;
        }
        for name in ["more", "beside"] {
            if let Ok(button) = find::<UIElement>(element, name) {
                show(&button, !selecting)?;
            }
        }
        Ok(())
    }

    fn mark_all(&self) -> Result<()> {
        for (n, card) in &*self.made.borrow() {
            if let Some(Place::Card(i)) = self.layout.borrow().places.get(*n).map(|p| p.place) {
                self.mark(&card.element, i)?;
            }
        }
        Ok(())
    }

    fn focused(&self) -> Result<Option<Focused>> {
        for (n, card) in &*self.made.borrow() {
            for name in CONTROLS {
                let Ok(control) = find::<Control>(&card.element, name) else { continue };
                let state = control.FocusState()?;
                if state != FocusState::Unfocused {
                    return Ok(Some(Focused { key: card.key.clone(), place: *n, control: name, state }));
                }
            }
        }
        Ok(None)
    }

    /// On the same card, or on the one that is in its place now.
    fn focus_again(&self, was: Focused) -> Result<()> {
        let control = {
            let made = self.made.borrow();
            let card = made.values().find(|card| card.key == was.key).map(|card| (card, was.control));
            let near = || made.range(was.place..).chain(made.range(..was.place).rev()).find(|(_, card)| !card.key.starts_with("day "));
            let Some((card, name)) = card.or_else(|| near().map(|(_, card)| (card, "card"))) else { return Ok(()) };
            let Ok(control) = find::<Control>(&card.element, name) else { return Ok(()) };
            control
        };
        if control.FocusState()? == FocusState::Unfocused {
            control.Focus(was.state)?;
        }
        Ok(())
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

    fn press(&self, window: &Window, key: &str) -> Result<()> {
        self.pressed_at.set(None);
        let Some((i, item)) = self.item(key) else { return Ok(()) };
        if self.page.borrow_mut().press(i) {
            self.mark_all()?;
            return self.show_status(window);
        }
        match &item {
            Item::File(entry) => self.shelf.open(entry),
            Item::Note(note) => self.shelf.copy_note(self.note_kind(), &note.text),
        }
        Ok(())
    }

    fn copy(&self, key: &str) {
        match self.item(key) {
            Some((_, Item::File(entry))) => self.shelf.act(Action::Copy, &entry),
            Some((_, Item::Note(note))) => self.shelf.copy_note(self.note_kind(), &note.text),
            None => {}
        }
    }

    /// The link of a code, or more or less of a text.
    fn open(&self, window: &Window, key: &str) -> Result<()> {
        let Some((i, Item::Note(note))) = self.item(key) else { return Ok(()) };
        if self.page.borrow().tab() == Tab::Codes {
            if let Some(link) = link_in(&note.text) {
                self.shelf.open_link(&link);
            }
            return Ok(());
        }
        let open = !self.page.borrow().is_opened(i);
        self.page.borrow_mut().set_opened(i, open);
        self.place(window)
    }

    /// True when the key did something.
    fn key(&self, window: &Window, key: &str, pressed: u16) -> Result<bool> {
        // SAFETY: only reads which keys are down.
        let control = unsafe { GetKeyState(i32::from(VK_CONTROL)) } < 0;
        let Some((i, item)) = self.item(key) else { return Ok(false) };
        let to_end = if window.texts().language.right_to_left { -1 } else { 1 };
        let (across, down) = match pressed {
            VK_C if control => {
                self.copy(key);
                return Ok(true);
            }
            VK_DELETE => {
                if self.page.borrow().is_selecting() {
                    self.delete_many(window)?;
                } else if let Item::File(entry) = &item {
                    self.delete_one(window, entry)?;
                }
                return Ok(true);
            }
            VK_LEFT => (-to_end, 0),
            VK_RIGHT => (to_end, 0),
            VK_UP => (0, -1),
            VK_DOWN => (0, 1),
            _ => return Ok(false),
        };
        let place = {
            let layout = self.layout.borrow();
            let next = layout.next(i, across, down);
            next.and_then(|next| layout.places.iter().position(|p| p.place == Place::Card(next)))
        };
        let Some(n) = place else { return Ok(true) };
        if !self.made.borrow().contains_key(&n) {
            self.make_card(window, n, &mut Vec::new())?;
        }
        let element = self.made.borrow().get(&n).map(|card| card.element.clone());
        if let Some(element) = element {
            // This also scrolls there.
            find::<Control>(&element, "card")?.Focus(FocusState::Keyboard)?;
        }
        Ok(true)
    }

    /// Below its button, or where the pointer is.
    fn open_menu(&self, window: &Window, key: &str, over: &FrameworkElement, at: Option<Point>) -> Result<()> {
        let Some((_, Item::File(entry))) = self.item(key) else { return Ok(()) };
        let exists = std::path::Path::new(&entry.path).exists();
        let list = menu(&entry, exists, self.shelf.is_uploading(&entry), &window.texts());
        let made: MenuFlyout = load(&cards::menu(&list))?;
        made.SetAreOpenCloseAnimationsEnabled(!motion::is_off())?;
        let listen = |item: MenuFlyoutItemBase, action: Action| -> Result<()> {
            let key = key.to_owned();
            item.cast::<MenuFlyoutItem>()?.Click(&routed(move |_| {
                with_history(|window, history| match history.item(&key) {
                    Some((_, Item::File(entry))) if action == Action::Delete => history.delete_one(window, &entry),
                    Some((_, Item::File(entry))) => {
                        history.shelf.act(action, &entry);
                        Ok(())
                    }
                    _ => Ok(()),
                })
            }))?;
            Ok(())
        };
        let items = made.Items()?;
        for (n, one) in list.iter().enumerate() {
            let item = items.GetAt(n as u32)?;
            match one {
                Menu::Item(one) => listen(item, one.action)?,
                Menu::Under(_, all) => {
                    let below = item.cast::<MenuFlyoutSubItem>()?.Items()?;
                    for (n, one) in all.iter().enumerate() {
                        listen(below.GetAt(n as u32)?, one.action)?;
                    }
                }
                Menu::Line => {}
            }
        }
        self.used(key, MENU, true)?;
        let of = key.to_owned();
        made.Closed(&EventHandler::new(move |_, _| {
            reported(with_history(|_, history| history.used(&of, MENU, false)));
            Ok(())
        }))?;
        match at {
            Some(at) => made.ShowAt2(over, at),
            None => made.ShowAt(over),
        }
    }

    /// The "..." of a card is there while something is done with it.
    fn used(&self, key: &str, reason: u8, is_on: bool) -> Result<()> {
        // The cards can just be made again, which takes the mouse away from one.
        let Ok(made) = self.made.try_borrow() else { return Ok(()) };
        let Some(card) = made.values().find(|card| card.key == key) else { return Ok(()) };
        let before = card.used.get();
        let now = if is_on { before | reason } else { before & !reason };
        card.used.set(now);
        if let (true, Ok(more)) = ((before == 0) != (now == 0), find::<UIElement>(&card.element, "more")) {
            more.SetOpacity(if now == 0 { 0.0 } else { 1.0 })?;
        }
        Ok(())
    }

    fn delete_one(&self, window: &Window, entry: &Arc<Entry>) -> Result<()> {
        let (question, entry) = (Page::ask_delete(entry, &window.texts()), entry.clone());
        window.ask(vec![question], true, move |_| {
            with_history(|_, history| {
                history.shelf.delete(Delete::Entries(vec![entry]));
                Ok(())
            })
        })
    }

    /// Those that are selected, or everything in the tab.
    fn delete_many(&self, window: &Window) -> Result<()> {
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
            return Ok(());
        }
        window.ask(questions, true, move |_| {
            with_history(|window, history| {
                history.shelf.delete(what);
                history.page.borrow_mut().set_selecting(false);
                history.mark_all()?;
                history.show_status(window)
            })
        })
    }

    /// Dragging starts a few pixels away from where the button went down.
    fn pointer_moved(&self, window: &Window, key: &str, card: &UIElement) -> Result<()> {
        let mut now = POINT::default();
        // SAFETY: fills in the point.
        unsafe { GetCursorPos(&mut now) };
        let down = left_is_down();
        let Some(from) = self.pressed_at.get().filter(|_| down) else {
            self.pressed_at.set(down.then_some(now));
            return Ok(());
        };
        let Some((_, Item::File(_))) = self.item(key).filter(|_| (now.x - from.x).abs() >= 5 || (now.y - from.y).abs() >= 5) else { return Ok(()) };
        self.pressed_at.set(None);
        // Else letting go would also press the card.
        card.ReleasePointerCaptures()?;
        // Not from here: the controls must not get other messages while they handle this one.
        let key = key.to_owned();
        window.mail.send(move |_| {
            with_history(|_, history| {
                if let Some((_, Item::File(entry))) = history.item(&key) {
                    history.shelf.drag(&entry);
                }
                Ok(())
            })
        });
        Ok(())
    }
}

/// Of the mouse, also for who has changed its buttons.
pub fn left_is_down() -> bool {
    // SAFETY: only reads.
    unsafe {
        let left = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
        GetAsyncKeyState(i32::from(left)) < 0
    }
}

fn describe(control: &impl Interface, tip: &str, name: &str, help: &str) -> Result<()> {
    let control: DependencyObject = control.cast()?;
    let is_same = AutomationProperties::GetName(&control)? == name && AutomationProperties::GetHelpText(&control)? == help;
    if is_same {
        return Ok(());
    }
    AutomationProperties::SetName(&control, &HSTRING::from(name))?;
    AutomationProperties::SetHelpText(&control, &HSTRING::from(help))?;
    if !tip.is_empty() {
        ToolTipService::SetToolTip(&control, &boxed(tip)?)?;
    }
    Ok(())
}

fn listen_to(element: &FrameworkElement, key: &str, item: &Item) -> Result<()> {
    let card: ButtonBase = find(element, "card")?;
    let of = key.to_owned();
    on_click(&card, move |_| with_history(|window, history| history.press(window, &of)))?;
    let of = key.to_owned();
    card.KeyDown(&KeyEventHandler::new(move |_, key: Ref<KeyRoutedEventArgs>| {
        let (key, mut mine) = (key.ok()?, false);
        reported(with_history(|window, history| {
            mine = history.key(window, &of, key.Key()?.0 as u16)?;
            Ok(())
        }));
        if mine { key.SetHandled(true) } else { Ok(()) }
    }))?;
    if matches!(item, Item::Note(_)) {
        let of = key.to_owned();
        on_click(&find(element, "copy")?, move |_| {
            with_history(|_, history| {
                history.copy(&of);
                Ok(())
            })
        })?;
        if let Ok(open) = find::<ButtonBase>(element, "open") {
            let of = key.to_owned();
            on_click(&open, move |_| with_history(|window, history| history.open(window, &of)))?;
        }
        return Ok(());
    }
    let of = key.to_owned();
    on_click(&find(element, "more")?, move |button| {
        with_history(|window, history| history.open_menu(window, &of, &button.cast()?, None))
    })?;
    let used = |reason: u8, is_on: bool| {
        let of = key.to_owned();
        move || reported(with_history(|_, history| history.used(&of, reason, is_on)))
    };
    let (over, off) = (used(OVER, true), used(OVER, false));
    element.PointerEntered(&PointerEventHandler::new(move |_, _| {
        over();
        Ok(())
    }))?;
    element.PointerExited(&PointerEventHandler::new(move |_, _| {
        off();
        Ok(())
    }))?;
    let (got, lost) = (used(FOCUSED, true), used(FOCUSED, false));
    element.GotFocus(&routed(move |_| {
        got();
        Ok(())
    }))?;
    element.LostFocus(&routed(move |_| {
        lost();
        Ok(())
    }))?;
    let of = key.to_owned();
    element.ContextRequested(&TypedEventHandler::new(move |over: Ref<UIElement>, asked: Ref<ContextRequestedEventArgs>| {
        let (over, asked) = (over.ok()?, asked.ok()?);
        // It has no place when it was a key.
        let mut at = Point::default();
        let at = asked.TryGetPosition(over, &mut at)?.then_some(at);
        reported(with_history(|window, history| history.open_menu(window, &of, &over.cast()?, at)));
        asked.SetHandled(true)
    }))?;
    let of = key.to_owned();
    card.PointerMoved(&PointerEventHandler::new(move |card, _| {
        reported(with_history(|window, history| history.pointer_moved(window, &of, &card.ok()?.cast()?)));
        Ok(())
    }))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::tests::check;
    use crate::page::whole;
    use oddsnap_history::{Kind, Moment};
    use std::time::SystemTime;

    #[test]
    fn colors_are_multiplied_for_the_controls() {
        assert_eq!(multiplied(&[0xFF10_2030, 0x80FF_0000, 0]), [0x30, 0x20, 0x10, 0xFF, 0, 0, 0x80, 0x80, 0, 0, 0, 0]);
    }

    #[test]
    fn every_format_of_a_code_has_a_picture() {
        let long = |format: &str| match format {
            "EAN_13" => "4006381333931",
            "EAN_8" => "96385074",
            "UPC_A" => "036000291452",
            "UPC_E" => "01234565",
            "ITF" => "1234567890",
            "CODABAR" => "A1234B",
            _ => "ODDSNAP",
        };
        for format in FORMATS {
            let note = Note::new(long(format), format, Moment::local(SystemTime::now()));
            assert!(code_picture(&note).is_some(), "{format}");
        }
    }

    #[test]
    fn every_place_of_the_list_can_be_written() {
        let texts = Texts::new("de", "en");
        let now = Moment::local(SystemTime::now());
        let search = Search { bar: true, sources: Sources { name: true, text: true }, exact: false };
        for tab in Tab::ALL {
            let mut page = Page::new(search);
            page.open(tab);
            let entry = |i: usize| {
                Arc::new(Entry {
                    file_name: format!("{i}.png"), path: format!("C:\\made up\\{i}.png"), captured_at: now, width: 1, height: 1, size: 1,
                    kind: tab.kinds().first().copied().unwrap_or(Kind::Image), upload_url: None, upload_provider: None, upload_error: None,
                })
            };
            page.load(Some(match tab.has_files() {
                true => Data::Files { entries: (0..5).map(entry).collect(), elsewhere: false },
                false => Data::Notes((0..5).map(|i| Note::new(&format!("#0{i}0{i}0{i}"), "QR_CODE", now)).collect()),
            }));
            let layout = arrange(tab, 700.0, page.len(), &Heights::new(), &|_| 1, Some(&|_| 1));
            assert_eq!(layout.places.len(), 6);
            for place in &layout.places {
                let (key, xaml) = write(&page, place.place, layout.picture, &|_| Default::default(), &texts).unwrap();
                check(&whole(&xaml));
                assert!(matches!(place.place, Place::Day(_)) == key.starts_with("day "));
            }
        }
    }
}
