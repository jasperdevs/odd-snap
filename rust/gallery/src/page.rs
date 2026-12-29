//! The list on the History page: what is in it, which of it is shown, and what is selected.

use crate::dates::size;
use crate::indexer::Progress;
use crate::notes::{code_words, color_words, terms, text_matches};
use crate::tabs::{filled, Tab, Uploads, Words};
use oddsnap_history::{path_key, Entry, Moment, Note, Sources};
use oddsnap_languages::{Arg, Texts};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// What the app read for a tab, newest first.
#[derive(Clone, Debug)]
pub enum Data {
    /// `elsewhere`: some of the files are in folders that are not OddSnap's own.
    Files { entries: Vec<Arc<Entry>>, elsewhere: bool },
    Notes(Vec<Note>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    File(Arc<Entry>),
    Note(Arc<Note>),
}

impl Item {
    /// The same for the same capture after history was read again.
    pub fn key(&self) -> String {
        match self {
            Self::File(entry) => path_key(&entry.path),
            Self::Note(note) => format!("{} {} {}", note.captured_at.0, note.format, note.text),
        }
    }

    pub fn at(&self) -> Moment {
        match self {
            Self::File(entry) => entry.captured_at,
            Self::Note(note) => note.captured_at,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Loading,
    Ready,
    /// The list is as it was before.
    Failed,
}

/// How screenshots are searched, from the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Search {
    pub bar: bool,
    pub sources: Sources,
    pub exact: bool,
}

/// A title, a text, yes and no.
pub type Question = [String; 4];

/// What is in the middle of a page without cards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Empty {
    pub title: String,
    pub detail: String,
    pub can_retry: bool,
}

/// The two buttons at the top. The second one clears everything or deletes what is selected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Buttons {
    pub select: String,
    pub select_help: String,
    pub can_select: bool,
    pub delete: String,
    pub delete_name: String,
    pub delete_help: String,
    pub can_delete: bool,
}

/// The button below the search field that reads screenshots which were not read yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchButton {
    pub label: String,
    pub help: String,
    pub enabled: bool,
    pub is_busy: bool,
}

/// With this many it takes too long to count again and again what is left to read.
const MANY: usize = 120;

pub struct Page {
    tab: Tab,
    uploads: Uploads,
    provider: String,
    queries: [String; Tab::ALL.len()],
    search: Search,
    all: Vec<Item>,
    /// Of colors and codes, everything that they can be found with.
    words: Vec<String>,
    shown: Vec<usize>,
    bytes: i64,
    elsewhere: bool,
    state: State,
    selecting: bool,
    selected: HashSet<String>,
    opened: HashSet<String>,
    /// The last search of screenshots, and the place of each one in what it found.
    found: Option<(String, HashMap<String, usize>)>,
    /// History or the way of searching is different since then.
    is_old: bool,
    search_failed: bool,
}

impl Page {
    pub fn new(search: Search) -> Self {
        Self {
            tab: Tab::Images, uploads: Uploads::All, provider: String::new(), queries: Default::default(), search, all: vec![], words: vec![],
            shown: vec![], bytes: 0, elsewhere: false, state: State::Loading, selecting: false, selected: HashSet::new(),
            opened: HashSet::new(), found: None, is_old: false, search_failed: false,
        }
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// Starts from the beginning, without a selection or a search. The upload filter stays. The app has to read it now.
    pub fn open(&mut self, tab: Tab) {
        *self = Self { tab, uploads: self.uploads, provider: std::mem::take(&mut self.provider), ..Self::new(self.search) };
    }

    /// `None` when history could not be read. Search, filters and the selection stay.
    pub fn load(&mut self, data: Option<Data>) {
        let Some(data) = data else {
            self.state = State::Failed;
            return;
        };
        self.state = State::Ready;
        (self.all, self.elsewhere) = match data {
            Data::Files { entries, elsewhere } => (entries.into_iter().map(Item::File).collect(), elsewhere),
            Data::Notes(notes) => (notes.into_iter().map(|note| Item::Note(Arc::new(note))).collect(), false),
        };
        self.words = self
            .all
            .iter()
            .filter_map(|item| match (self.tab, item) {
                (Tab::Colors, Item::Note(note)) => Some(color_words(note)),
                (Tab::Codes, Item::Note(note)) => Some(code_words(note)),
                _ => None,
            })
            .collect();
        let there: HashSet<String> = self.all.iter().map(Item::key).collect();
        self.opened.retain(|key| there.contains(key));
        // One whose last capture is gone would leave an empty page that nobody can explain.
        if !self.provider.is_empty() && !self.providers().iter().any(|p| p.eq_ignore_ascii_case(&self.provider)) {
            self.provider.clear();
        }
        self.is_old = true;
        self.filter();
    }

    pub fn loading(&mut self) {
        self.state = State::Loading;
    }

    fn filter(&mut self) {
        let query = self.query().trim().to_owned();
        let has = |i: usize, item: &Item| match item {
            Item::File(entry) => {
                let provider = filled(&entry.upload_provider).unwrap_or("").trim();
                self.uploads.has(entry) && (self.provider.is_empty() || provider.eq_ignore_ascii_case(&self.provider))
            }
            Item::Note(_) if query.is_empty() => true,
            Item::Note(note) => match self.words.get(i) {
                Some(words) => terms(&query).iter().all(|term| words.contains(term)),
                None => text_matches(note, &query),
            },
        };
        let mut shown: Vec<usize> = self.all.iter().enumerate().filter(|(i, item)| has(*i, item)).map(|(i, _)| i).collect();
        if let (true, Some((_, places))) = (self.is_searching(), &self.found) {
            let mut placed: Vec<_> = shown.iter().filter_map(|i| Some((*places.get(&self.all[*i].key())?, *i))).collect();
            placed.sort_unstable();
            shown = placed.into_iter().map(|(_, i)| i).collect();
        }
        self.bytes = shown.iter().map(|i| if let Item::File(entry) = &self.all[*i] { entry.size.max(0) } else { 0 }).sum();
        self.shown = shown;
        // Nobody deletes what they cannot see.
        if !self.selected.is_empty() {
            let there: HashSet<String> = self.items().map(Item::key).collect();
            self.selected.retain(|key| there.contains(key));
        }
    }

    pub fn len(&self) -> usize {
        self.shown.len()
    }

    pub fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }

    /// Everything in the tab, whether it is shown or not.
    pub fn all(&self) -> &[Item] {
        &self.all
    }

    pub fn item(&self, i: usize) -> Option<&Item> {
        self.shown.get(i).map(|i| &self.all[*i])
    }

    /// Where it is now, if it is shown.
    pub fn position(&self, key: &str) -> Option<usize> {
        self.items().position(|item| item.key() == key)
    }

    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.shown.iter().map(|i| &self.all[*i])
    }

    pub fn entries(&self) -> Vec<Arc<Entry>> {
        self.all.iter().filter_map(|item| if let Item::File(entry) = item { Some(entry.clone()) } else { None }).collect()
    }

    /// The best ones are first after a search of screenshots, and days in between would come again and again.
    pub fn has_days(&self) -> bool {
        !self.is_searching()
    }

    // Filters

    pub fn uploads(&self) -> Uploads {
        self.uploads
    }

    pub fn set_uploads(&mut self, uploads: Uploads) {
        self.uploads = uploads;
        self.filter();
    }

    /// Those that have an upload in this tab, sorted.
    pub fn providers(&self) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        for item in &self.all {
            let Item::File(entry) = item else { continue };
            if let Some(name) = filled(&entry.upload_provider).map(str::trim) {
                if !all.iter().any(|one| one.eq_ignore_ascii_case(name)) {
                    all.push(name.into());
                }
            }
        }
        all.sort_by_key(|name| name.to_uppercase());
        all
    }

    /// Empty is all of them.
    pub fn provider(&self) -> &str {
        &self.provider
    }

    pub fn set_provider(&mut self, provider: &str) {
        self.provider = provider.into();
        self.filter();
    }

    /// What the two lists for uploads are, for a screen reader and for the pointer.
    pub fn upload_filter_words(&self, texts: &Texts) -> [(String, String); 2] {
        let (within, first) = self.tab.of_uploads();
        let format = |text: &str, what: &str| texts.format(text, &[(&*texts.translate(what)).into()]);
        [
            (format("{0} upload state filter", first), format("Filter {0} by upload state.", within)),
            (format("{0} upload provider filter", first), format("Filter {0} by upload provider.", within)),
        ]
    }

    fn is_filtered(&self) -> bool {
        self.tab.has_files() && (self.uploads != Uploads::All || !self.provider.is_empty())
    }

    // Search

    /// None when this tab has no search field.
    pub fn search_words(&self, is_reading: bool) -> Option<Words> {
        let words = self.tab.search().filter(|_| self.tab != Tab::Images || self.search.bar)?;
        Some(match (self.tab, is_reading) {
            (Tab::Images, true) => Words {
                label: "Search screenshots (indexing...)",
                help: "Search screenshots while the image search index continues updating.",
                ..words
            },
            _ => words,
        })
    }

    pub fn query(&self) -> &str {
        &self.queries[self.tab as usize]
    }

    /// A moment after the user stopped typing.
    pub fn set_query(&mut self, query: &str) {
        self.queries[self.tab as usize] = query.into();
        self.search_failed = false;
        if self.query().trim().is_empty() {
            self.found = None;
        }
        self.filter();
    }

    /// How long to wait after a key.
    pub fn patience_ms(&self) -> u32 {
        if self.tab == Tab::Images { 90 } else { 180 }
    }

    pub fn search(&self) -> Search {
        self.search
    }

    pub fn set_search(&mut self, search: Search) {
        if self.search != search {
            self.search = search;
            self.is_old = true;
            self.search_failed = false;
            self.filter();
        }
    }

    /// The text of more screenshots is known now.
    pub fn index_changed(&mut self) {
        self.is_old = true;
    }

    fn is_searching(&self) -> bool {
        self.tab == Tab::Images && self.search.bar && !self.query().trim().is_empty() && (self.search.sources.name || self.search.sources.text)
    }

    /// Screenshots are searched in the index, which takes a while. The app gives the result to `found`.
    pub fn wanted(&self) -> Option<String> {
        let query = self.query().trim();
        let known = self.found.as_ref().is_some_and(|(last, _)| last == query) && !self.is_old;
        (self.is_searching() && self.state == State::Ready && !known && !self.search_failed).then(|| query.to_owned())
    }

    /// The best first, `None` when it failed. An answer to an earlier question changes nothing.
    pub fn found(&mut self, query: &str, entries: Option<&[Arc<Entry>]>) {
        if !self.is_searching() || self.query().trim() != query {
            return;
        }
        self.search_failed = entries.is_none();
        if let Some(entries) = entries {
            let places = entries.iter().enumerate().map(|(i, entry)| (path_key(&entry.path), i)).collect();
            self.found = Some((query.into(), places));
            self.is_old = false;
        }
        self.filter();
    }

    /// Next to the number of captures.
    pub fn search_status(&self, progress: &Progress, texts: &Texts) -> String {
        if self.tab != Tab::Images || !self.search.bar {
            return String::new();
        }
        let Search { sources, exact, .. } = self.search;
        if self.search_failed {
            texts.translate("Search failed. Edit the query or retry from History.").into_owned()
        } else if progress.is_running() {
            progress.text(texts)
        } else if !exact && !sources.name && !sources.text {
            texts.translate("Search off").into_owned()
        } else {
            String::new()
        }
    }

    /// `unread` is how many screenshots the index does not know yet. None when there is nothing to press.
    pub fn index_button(&self, progress: &Progress, unread: usize, texts: &Texts) -> Option<SearchButton> {
        if self.tab != Tab::Images || !self.search.bar {
            return None;
        }
        let button = |label: String, help: String, is_busy: bool| Some(SearchButton { label, help, enabled: !is_busy, is_busy });
        if progress.is_running() {
            return button(progress.text(texts), texts.translate("Image search indexing is already running.").into_owned(), true);
        }
        if self.all.len() >= MANY {
            let help = texts.translate("Refresh the image search index for all screenshot history items.").into_owned();
            return button(texts.translate("Refresh index").into_owned(), help, false);
        }
        if unread == 0 {
            return None;
        }
        let count = Arg::Number(unread as i64);
        button(texts.format("Index {0} remaining", &[count]), texts.format("Index {0} screenshots for History search.", &[count]), false)
    }

    // Selection

    pub fn is_selecting(&self) -> bool {
        self.selecting
    }

    pub fn set_selecting(&mut self, on: bool) {
        self.selecting = on;
        self.selected.clear();
    }

    pub fn is_selected(&self, i: usize) -> bool {
        self.item(i).is_some_and(|item| self.selected.contains(&item.key()))
    }

    /// A card was pressed. False when it was not for the selection, so it opens.
    pub fn press(&mut self, i: usize) -> bool {
        if self.selecting {
            if let Some(key) = self.item(i).map(Item::key) {
                if !self.selected.remove(&key) {
                    self.selected.insert(key);
                }
            }
        }
        self.selecting
    }

    pub fn selected(&self) -> Vec<Item> {
        self.items().filter(|item| self.selected.contains(&item.key())).cloned().collect()
    }

    /// Whether all of a long text is shown.
    pub fn is_opened(&self, i: usize) -> bool {
        self.item(i).is_some_and(|item| self.opened.contains(&item.key()))
    }

    pub fn set_opened(&mut self, i: usize, open: bool) {
        if let Some(key) = self.item(i).map(Item::key) {
            if open { self.opened.insert(key) } else { self.opened.remove(&key) };
        }
    }

    // Texts

    pub fn buttons(&self, texts: &Texts) -> Buttons {
        let many = |count| texts.translate(self.tab.many(count));
        let number = |count: usize| Arg::Number(count as i64);
        let (total, selected, works) = (self.all.len(), self.selected().len(), self.state == State::Ready);
        let select = if self.selecting { "Finish selecting {0}" } else { "Select {0}" };
        let several = many(2);
        let named = |text: &str| texts.format(text, &[(&*several).into()]);
        let (delete, delete_name, delete_help, can_delete) = if self.selecting {
            let help = match selected {
                0 => named("Select {0} before deleting selected items"),
                _ => texts.format("Delete {0} selected {1}", &[number(selected), (&*many(selected)).into()]),
            };
            let label = match selected {
                0 => texts.translate("Delete selected").into_owned(),
                _ => texts.format("Delete selected ({0})", &[number(selected)]),
            };
            (label, named("Delete selected {0}"), help, selected > 0)
        } else {
            let what = many(total);
            let all = [number(total), (&*what).into()];
            let (name, help) = match total {
                0 => (named("Clear {0}"), named("No {0} to delete in the current category")),
                _ => (texts.format("Delete all {0} {1}", &all), texts.format("Delete all {0} {1} in the current history category", &all)),
            };
            (texts.translate("Clear all").into_owned(), name, help, total > 0)
        };
        Buttons {
            select: texts.translate(if self.selecting { "Done" } else { "Select" }).into_owned(),
            select_help: named(select),
            can_select: works && (self.selecting || !self.is_empty()),
            delete,
            delete_name,
            delete_help,
            can_delete: works && can_delete,
        }
    }

    /// Below the list.
    pub fn count(&self, texts: &Texts) -> String {
        match self.state {
            State::Loading if self.all.is_empty() => return texts.translate("Loading captures...").into_owned(),
            State::Failed if self.all.is_empty() => return texts.translate("History unavailable").into_owned(),
            _ => {}
        }
        let (shown, total) = (self.len(), self.all.len());
        let number = |count: usize| Arg::Number(count as i64);
        let with = |one: &str, other: &str, is_part: bool| {
            let count = if is_part { other } else { one };
            texts.format(texts.singular_if_one(if is_part { total } else { shown }, count), &[number(shown), number(total)])
        };
        let is_searched = !self.query().trim().is_empty();
        let says = match self.tab {
            Tab::Images => with("{0} captures", "{0} of {1} captures shown by filter", self.is_filtered()),
            Tab::Text => return with("{0} text captures", "{0} of {1} text captures", is_searched),
            Tab::Colors => return with("{0} colors", "{0} of {1} colors", is_searched),
            Tab::Codes => return with("{0} codes", "{0} of {1} codes", is_searched),
            Tab::Videos | Tab::Stickers => {
                let many = |count| texts.translate(self.tab.many(count));
                if self.is_filtered() {
                    texts.format("{0} of {1} {2} shown by filter", &[number(shown), number(total), (&*many(total)).into()])
                } else {
                    format!("{shown} {}", many(shown))
                }
            }
        };
        format!("{says} \u{b7} {}", size(self.bytes, texts.language.decimal))
    }

    /// None when there are cards.
    pub fn empty(&self, texts: &Texts) -> Option<Empty> {
        if !self.is_empty() || self.state == State::Loading {
            return None;
        }
        let is_searched = !self.query().trim().is_empty();
        let (title, detail) = if self.state == State::Failed {
            ("Couldn't load captures", "Retry loading history. If it still fails, check the app log.")
        } else {
            let empty = self.all.is_empty();
            match self.tab {
                Tab::Images if empty => ("No captures yet", "Screenshots will appear here after capture."),
                Tab::Images if is_searched && self.search.bar && !self.is_searching() => ("Search sources are off", "Enable file name or OCR search to use this query."),
                Tab::Images if self.is_searching() && self.is_filtered() => {
                    ("No screenshots match this search and filter", "Search and upload filters matched 0 saved screenshots.")
                }
                Tab::Images if self.is_searching() => ("No screenshots match your search", "Search matched 0 saved screenshots."),
                Tab::Images => ("No screenshots match this filter", "Filter matched 0 saved screenshots."),
                Tab::Videos if empty => ("No videos or GIFs yet", "Recordings and GIF captures will appear here."),
                Tab::Videos => ("No videos or GIFs match the upload filter", "Upload filters matched 0 saved media items."),
                Tab::Stickers if empty => ("No stickers yet", "Sticker captures will appear here."),
                Tab::Stickers => ("No stickers match the upload filter", "Upload filters matched 0 saved stickers."),
                Tab::Text if empty => ("No text captures yet", "OCR results will appear here after text capture."),
                Tab::Text => ("No text captures match your search", "Search matched 0 text captures."),
                Tab::Colors if empty => ("No colors yet", "Picked colors will appear here."),
                Tab::Colors => ("No colors match your search", "Search matched 0 saved colors."),
                Tab::Codes if empty => ("No QR/barcode scans yet", "Scanned codes will appear here."),
                Tab::Codes => ("No QR/barcode scans match your search", "Search matched 0 saved codes."),
            }
        };
        let translate = |text| texts.translate(text).into_owned();
        Some(Empty { title: translate(title), detail: translate(detail), can_retry: self.state == State::Failed })
    }

    // Deleting. Nothing brings it back, so everything is asked for.

    /// Three times for everything in the tab. `recycles` is the setting for files in other folders.
    pub fn ask_clear(&self, recycles: bool, texts: &Texts) -> Vec<Question> {
        let total = self.all.len();
        if total == 0 {
            return vec![];
        }
        let many = texts.translate(self.tab.many(total));
        let about = |step: i64, text: &str| {
            let args = [Arg::Number(total as i64), (&*many).into(), Arg::Number(step)];
            (texts.format("Delete {0} {1} ({2}/3)", &args), texts.format(text, &args))
        };
        let mut steps = [
            about(1, "Delete all {0} {1} in this history tab?"),
            about(2, "Really delete all {0} {1}?"),
            about(3, "This cannot be undone. Delete all {0} {1}?"),
        ];
        if self.elsewhere {
            let note = if recycles {
                "Files you saved in other folders are moved to the Recycle Bin, if their drive has one."
            } else {
                "Files you saved in other folders stay."
            };
            steps[2].1 += &format!("\n{}", texts.translate(note));
        }
        steps.map(|(title, text)| question(title, text.into(), texts)).into()
    }

    pub fn ask_delete_selected(&self, texts: &Texts) -> Vec<Question> {
        let count = self.selected().len();
        if count == 0 {
            return vec![];
        }
        let many = texts.translate(self.tab.many(count));
        let args = [Arg::Number(count as i64), (&*many).into()];
        let text = match self.tab.has_files() {
            true => texts.translate("The files are moved to the Recycle Bin, if their drive has one."),
            false => texts.format("Delete {0} selected {1}? This cannot be undone.", &args).into(),
        };
        vec![question(texts.format("Delete {0} selected {1}", &args), text, texts)]
    }
}

fn question(title: String, text: Cow<str>, texts: &Texts) -> Question {
    [title, text.into_owned(), texts.translate("Delete").into_owned(), texts.translate("Cancel").into_owned()]
}

/// For one capture, from its menu or with the key.
pub(crate) fn ask_delete(entry: &Entry, texts: &Texts) -> Question {
    question(texts.translate("Delete capture?").into_owned(), (&*entry.file_name).into(), texts)
}

impl Page {
    pub fn ask_delete(entry: &Entry, texts: &Texts) -> Question {
        ask_delete(entry, texts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::indexer::Status;
    use crate::testing::{entries, entry, note, texts};
    use oddsnap_history::Kind;

    const SEARCH: Search = Search { bar: true, sources: Sources { name: true, text: true }, exact: false };

    fn files(entries: Vec<Arc<Entry>>) -> Option<Data> {
        Some(Data::Files { entries, elsewhere: false })
    }

    fn page(tab: Tab, data: Data) -> Page {
        let mut page = Page::new(SEARCH);
        page.open(tab);
        page.load(Some(data));
        page
    }

    fn pictures(count: usize) -> Page {
        page(Tab::Images, files(entries(count, Kind::Image)).unwrap())
    }

    fn names(page: &Page) -> Vec<String> {
        page.items().map(|item| if let Item::File(e) = item { e.file_name.clone() } else { String::new() }).collect()
    }

    #[test]
    fn counts_say_how_many_are_shown() {
        let en = texts("en");
        let mut page = Page::new(SEARCH);
        assert_eq!(page.count(&en), "Loading captures...");
        page.load(None);
        assert_eq!((page.count(&en), page.empty(&en).unwrap().can_retry), ("History unavailable".into(), true));
        assert_eq!(pictures(1).count(&en), "1 capture \u{b7} 2.0 KB");
        let mut page = pictures(3);
        assert_eq!(page.count(&en), "3 captures \u{b7} 6.0 KB");
        assert_eq!(page.count(&texts("de")), "3 Aufnahmen \u{b7} 6,0 KB");
        page.set_uploads(Uploads::Failed);
        assert_eq!(page.count(&en), "0 of 3 captures shown by filter \u{b7} 0 B");
        assert_eq!(page.empty(&en).unwrap().title, "No screenshots match this filter");
        // It stays for the next tab with files.
        page.open(Tab::Stickers);
        page.load(files(entries(2, Kind::Sticker)));
        assert_eq!(page.count(&en), "0 of 2 stickers shown by filter \u{b7} 0 B");
    }

    #[test]
    fn a_search_of_screenshots_shows_the_best_first() {
        let mut page = pictures(5);
        assert_eq!(page.wanted(), None);
        page.set_query(" shot ");
        assert_eq!(page.wanted().as_deref(), Some("shot"));
        assert_eq!(page.len(), 5); // until there is an answer
        let all = entries(5, Kind::Image);
        page.found("other", Some(&all[..1]));
        assert_eq!(page.len(), 5);
        page.found("shot", Some(&[all[3].clone(), all[1].clone()]));
        assert_eq!((names(&page), page.wanted(), page.has_days()), (vec!["3.png".into(), "1.png".into()], None, false));
        // A new capture: the old answer stays until the next one.
        page.load(files(entries(6, Kind::Image)));
        assert_eq!((page.len(), page.wanted().as_deref()), (2, Some("shot")));
        page.found("shot", None);
        let ready = Progress::default();
        assert_eq!((page.wanted(), page.search_status(&ready, &texts("en"))), (None, "Search failed. Edit the query or retry from History.".into()));
        page.set_query("");
        assert_eq!((page.len(), page.search_status(&ready, &texts("en"))), (6, String::new()));
    }

    #[test]
    fn without_sources_there_is_no_search() {
        let mut page = pictures(2);
        page.set_search(Search { sources: Sources { name: false, text: false }, ..SEARCH });
        page.set_query("a");
        assert_eq!((page.wanted(), page.len()), (None, 2));
        assert_eq!(page.search_status(&Progress::default(), &texts("en")), "Search off");
        page.set_search(Search { bar: false, ..SEARCH });
        assert!(page.search_words(false).is_none() && page.wanted().is_none());
    }

    #[test]
    fn notes_are_searched_at_once() {
        let en = texts("en");
        let mut page = page(Tab::Colors, Data::Notes(vec![note("FF0000", "", 1), note("0000FF", "", 2)]));
        page.set_query("blue, vibrant");
        assert_eq!((page.len(), page.count(&en)), (1, "1 of 2 colors".into()));
        page.set_query("mauve");
        assert_eq!(page.empty(&en).unwrap().title, "No colors match your search");
        page.open(Tab::Text);
        assert_eq!(page.query(), "");
        page.load(Some(Data::Notes(vec![note("Hello World", "", 1)])));
        page.set_query(" WORLD");
        assert_eq!((page.len(), page.patience_ms()), (1, 180));
    }

    #[test]
    fn a_provider_that_is_gone_shows_everything() {
        let with = |name: &str, provider: &str| Arc::new(Entry { upload_provider: Some(provider.into()), ..entry(name, Kind::Image, 0) });
        let mut page = page(Tab::Images, files(vec![with("a", "imgur"), with("b", " Catbox"), with("c", "Imgur"), with("d", " ")]).unwrap());
        assert_eq!(page.providers(), ["Catbox", "imgur"]);
        page.set_provider("Imgur");
        assert_eq!(names(&page), ["a", "c"]);
        page.load(files(vec![with("b", "Catbox")]));
        assert_eq!((page.provider(), page.len()), ("", 1));
    }

    #[test]
    fn only_what_is_seen_stays_selected() {
        let en = texts("en");
        let mut page = pictures(4);
        assert!(!page.press(0));
        page.set_selecting(true);
        assert!(page.press(0) && page.press(2) && page.press(3) && page.press(3));
        assert_eq!((page.selected().len(), page.is_selected(2), page.is_selected(3)), (2, true, false));
        assert_eq!(page.buttons(&en).delete, "Delete selected (2)");
        assert_eq!(page.ask_delete_selected(&en)[0][0], "Delete 2 selected screenshots");
        // Read again without the first one: the other one is still selected, now in another place.
        page.load(files(entries(4, Kind::Image)[1..].to_vec()));
        assert!(page.is_selected(1) && page.selected().len() == 1);
        page.set_uploads(Uploads::Failed);
        assert!(page.ask_delete_selected(&en).is_empty());
        let buttons = page.buttons(&en);
        assert!((buttons.can_select, buttons.can_delete) == (true, false) && buttons.select == "Done");
        page.set_selecting(false);
        assert!(!page.buttons(&en).can_select);
    }

    #[test]
    fn everything_is_asked_for_three_times() {
        let en = texts("en");
        let mut page = page(Tab::Images, Data::Files { entries: entries(2, Kind::Image), elsewhere: true });
        let asked = page.ask_clear(true, &en);
        assert_eq!(asked.iter().map(|q| &*q[0]).collect::<Vec<_>>(), ["Delete 2 screenshots (1/3)", "Delete 2 screenshots (2/3)", "Delete 2 screenshots (3/3)"]);
        let bin = if cfg!(windows) { "Recycle Bin" } else { "Trash" };
        assert_eq!(asked[2][1], format!("This cannot be undone. Delete all 2 screenshots?\nFiles you saved in other folders are moved to the {bin}, if their drive has one."));
        assert!(page.ask_clear(false, &en)[2][1].ends_with("\nFiles you saved in other folders stay."));
        page.load(files(vec![]));
        assert!(page.ask_clear(true, &en).is_empty() && !page.buttons(&en).can_delete);
    }

    #[test]
    fn the_index_button_is_there_when_it_helps() {
        let en = texts("en");
        let page = pictures(3);
        let ready = Progress::default();
        assert_eq!(page.index_button(&ready, 0, &en), None);
        assert_eq!(page.index_button(&ready, 2, &en).unwrap().label, "Index 2 remaining");
        let busy = Progress { status: Status::Reading { done: 1, total: 3 } };
        let button = page.index_button(&busy, 2, &en).unwrap();
        assert!(button.is_busy && !button.enabled && button.label == "Indexing screenshots 1/3");
        for unread in [0, 2] {
            let button = pictures(120).index_button(&ready, unread, &en).unwrap();
            assert!(button.label == "Refresh index" && button.enabled);
        }
        assert_eq!(page.search_words(true).unwrap().label, "Search screenshots (indexing...)");
    }

    /// Captures come and go while someone types, filters, selects and changes the page.
    #[test]
    fn what_is_selected_is_always_seen_whatever_is_done() {
        for seed in 1..=300_u64 {
            let mut state = seed << 20;
            let mut below = |n: u64| {
                state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
                let mixed = (state ^ state >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                (((mixed ^ mixed >> 27).wrapping_mul(0x94D0_49BB_1331_11EB) >> 33) % n) as usize
            };
            let en = texts("en");
            let (mut page, mut did) = (Page::new(SEARCH), Vec::new());
            for _ in 0..120 {
                let what = below(13);
                did.push(what);
                match what {
                    0 => page.open(Tab::ALL[below(6)]),
                    1..=3 => {
                        let count = below(9);
                        let data = match page.tab().kinds() {
                            [] => {
                                let format = if page.tab() == Tab::Colors { "" } else { "QR_CODE" };
                                Data::Notes((0..count).map(|i| note(["1A2B3C", "hello there", "FFFFFF"][i % 3], format, below(20) as i64)).collect())
                            }
                            kinds => {
                                let mut all: Vec<Arc<Entry>> = Vec::new();
                                for i in 0..count {
                                    let mut one = entry(&format!("{}.png", below(12) * 12 + i), kinds[below(kinds.len() as u64)], i as i64);
                                    one.upload_provider = [None, Some("Imgur".into()), Some("imgur ".into()), Some("S3".into())][below(4)].clone();
                                    one.upload_url = one.upload_provider.as_ref().filter(|_| below(3) > 0).map(|_| "https://example.com/1".into());
                                    all.push(Arc::new(one));
                                }
                                Data::Files { entries: all, elsewhere: below(2) == 0 }
                            }
                        };
                        page.load((below(8) > 0).then_some(data));
                    }
                    4 => page.set_query(["", " ", "1", "fff", "\u{130}", "hello THERE"][below(6)]),
                    5 => page.set_uploads([Uploads::All, Uploads::Failed][below(2)]),
                    6 => {
                        let there = page.providers();
                        page.set_provider(there.get(below(3)).map_or("", String::as_str));
                    }
                    7 => page.set_selecting(below(3) > 0),
                    8 | 9 => {
                        let was = page.selected().len();
                        let i = below(9);
                        let selects = page.press(i);
                        assert_eq!(selects, page.is_selecting(), "{seed} {did:?}");
                        assert!(was.abs_diff(page.selected().len()) <= 1 || page.items().count() > 0, "{seed} {did:?}");
                    }
                    10 => page.set_opened(below(9), below(2) == 0),
                    11 => {
                        if let Some(query) = page.wanted() {
                            let some: Vec<_> = page.entries().into_iter().filter(|_| below(2) == 0).collect();
                            page.found(&query, (below(5) > 0).then_some(&some));
                            assert_eq!(page.wanted(), None, "it does not ask again and again: {seed} {did:?}");
                        }
                    }
                    _ => page.set_search(Search { bar: below(4) > 0, exact: below(2) == 0, sources: Sources { name: below(3) > 0, text: below(3) > 0 } }),
                }
                let selected = page.selected();
                assert_eq!((0..page.len()).filter(|i| page.is_selected(*i)).count(), selected.len(), "{seed} {did:?}");
                assert!(selected.is_empty() || page.is_selecting(), "{seed} {did:?}");
                let buttons = page.buttons(&en);
                if page.is_selecting() {
                    assert_eq!(buttons.can_delete, !selected.is_empty() && page.state() == State::Ready, "{seed} {did:?}");
                    assert!(selected.is_empty() || buttons.delete.contains(&selected.len().to_string()), "{} for {}: {seed} {did:?}", buttons.delete, selected.len());
                }
                for i in 0..page.len() {
                    let key = page.item(i).unwrap().key();
                    assert_eq!(page.item(page.position(&key).unwrap()).unwrap().key(), key, "{seed} {did:?}");
                }
                assert!(page.is_empty() == page.empty(&en).is_some() || page.state() != State::Ready, "an empty page says why: {seed} {did:?}");
                let _ = page.count(&en);
            }
            // Without filters and a search everything is there again.
            page.set_query("");
            page.set_uploads(Uploads::All);
            page.set_provider("");
            assert_eq!(page.len(), page.all().len(), "{seed} {did:?}");
        }
    }
}
