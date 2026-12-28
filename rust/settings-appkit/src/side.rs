//! The side of the window: the field to search in, and the pages.

use crate::finder::choose;
use crate::look::{Ink, Look};
use crate::places::Area;
use crate::symbols;
use crate::views::{as_view, on_act, on_typing, put, size_of, List, Room, Rows, Typing};
use crate::window::with;
use objc2::rc::{Retained, Weak};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::{NSObject, NSRect, NSString};
use oddsnap_languages::Texts;
use oddsnap_pages::{pages, words, Found, Icon, NOTHING_FOUND};
use std::cell::RefCell;
use std::rc::Rc;

/// As in the C# app: it stays that wide.
pub const WIDTH: f64 = 232.0;

struct Line {
    title: String,
    /// Where it was found. Pages have none.
    place: String,
    symbol: Option<&'static str>,
}

/// Rows for the pages. `None` is room between two kinds, as a row of its own, so the mark around a page does not cover it.
fn rows(starts_kind: impl Iterator<Item = bool>) -> Vec<Option<usize>> {
    starts_kind.enumerate().flat_map(|(p, starts)| starts.then_some(None).into_iter().chain([Some(p)])).collect()
}

struct Lines {
    look: Look,
    /// `None` is only room.
    lines: RefCell<Vec<Option<Line>>>,
    /// Which page each row is.
    pages: Vec<Option<usize>>,
    /// The lines are what was found, and not the pages.
    is_found: std::cell::Cell<bool>,
}

struct CellParts {
    icon: Option<Retained<NSImageView>>,
}

define_class!(
    /// Its icon has the color of the text, also when it is chosen. A list would give it the accent.
    #[unsafe(super(NSTableCellView, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = CellParts]
    struct Cell;

    impl Cell {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(setBackgroundStyle:))]
        fn set_background_style(&self, style: NSBackgroundStyle) {
            // SAFETY: the same method of the cell.
            let _: () = unsafe { msg_send![super(self), setBackgroundStyle: style] };
            if let Some(icon) = &self.ivars().icon {
                let is_chosen = style == NSBackgroundStyle::Emphasized;
                icon.setContentTintColor(Some(&*if is_chosen { NSColor::alternateSelectedControlTextColor() } else { NSColor::labelColor() }));
            }
        }
    }
);

impl Rows for Lines {
    fn count(&self) -> usize {
        self.lines.borrow().len()
    }

    fn height(&self, n: usize) -> f64 {
        let height = match &self.lines.borrow()[n] {
            None => 13.0,
            Some(line) if line.place.is_empty() => 32.0,
            Some(_) => 44.0,
        };
        height * self.look.scale
    }

    fn can_choose(&self, n: usize) -> bool {
        self.lines.borrow().get(n).is_some_and(Option::is_some)
    }

    fn view(&self, n: usize) -> Retained<NSView> {
        let (look, scale) = (self.look, self.look.scale);
        let lines = self.lines.borrow();
        let Some(line) = &lines[n] else { return as_view(&*Room::new(look.here)) };
        let icon = line.symbol.map(|symbol| look.image(look.symbol(symbol, 15.0).as_deref()));
        let this = Cell::alloc(look.here).set_ivars(CellParts { icon: icon.clone() });
        // SAFETY: the usual start of a view.
        let cell: Retained<Cell> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        let room = Room::new(look.here);
        room.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
        cell.addSubview(&room);
        let title = look.line(&line.title, 13.0, false, Ink::First);
        room.addSubview(&title);
        // The list gives it the color that fits.
        // SAFETY: it stays in the cell.
        unsafe { cell.setTextField(Some(&title)) };
        let place = (!line.place.is_empty()).then(|| look.line(&line.place, 11.0, false, Ink::Second));
        for view in place.iter().map(|place| as_view(&**place)).chain(icon.iter().map(|icon| as_view(&**icon))) {
            room.addSubview(&view);
        }
        room.set_place(move |size| {
            let at = |view: &NSView, x: f64, y: f64, w: f64, h: f64| put(view, Area::new(x, y.round(), w, h).turned(look.turn, size.width));
            let start = if let Some(icon) = &icon {
                at(icon, 2.0, (size.height - 20.0 * scale) / 2.0, 20.0 * scale, 20.0 * scale);
                30.0 * scale
            } else {
                2.0
            };
            let (high, wide) = (size_of(&title).1, size.width - start - 2.0);
            let low = place.as_ref().map_or(0.0, |place| size_of(place).1);
            let top = (size.height - high - low) / 2.0;
            at(&title, start, top, wide, high);
            if let Some(place) = &place {
                at(place, start, top + high, wide, low);
            }
        });
        as_view(&*cell)
    }

    /// The list also chooses one itself when it is filled, so what counts is what is chosen after that.
    fn chosen(&self, _: usize) {
        if !self.is_found.get() {
            crate::later::later(|| with(|window| window.chose_page()));
        }
    }
}

pub struct Side {
    pub room: Retained<Room>,
    pub search: Retained<NSSearchField>,
    pub list: Retained<List>,
    /// What was looked for last. The field tells some changes twice.
    pub query: RefCell<String>,
    lines: Rc<Lines>,
    texts: Rc<Texts>,
}

impl Side {
    pub fn new(look: Look, texts: &Rc<Texts>, version: &str) -> Self {
        let room = Room::new(look.here);
        let search = NSSearchField::new(look.here);
        look.fit(&search);
        search.setControlSize(NSControlSize::Large);
        look.align(&search);
        search.setPlaceholderString(Some(&NSString::from_str(&texts.translate(words::SEARCH))));
        search.setAccessibilityLabel(Some(&NSString::from_str(&texts.translate(words::FIND))));
        let logo = look.logo(32.0 * look.scale);
        let name = look.line("OddSnap", 13.0, true, Ink::First);
        let about = look.line(version, 11.0, false, Ink::Second);
        let lines = Rc::new(Lines { look, lines: RefCell::default(), pages: rows(pages().iter().map(|page| page.line_before)), is_found: std::cell::Cell::new(false) });
        let list = List::new(look.here, lines.clone(), false);
        list.setStyle(NSTableViewStyle::SourceList);
        list.setAllowsEmptySelection(false);
        list.setAccessibilityLabel(Some(&NSString::from_str(&texts.translate(words::SETTINGS))));
        look.direct(&list);
        on_act(&list, || with(|window| window.go_to_found()));
        let scroll = crate::page::scrolling(look, &list);
        // The room above it is counted already.
        scroll.setAutomaticallyAdjustsContentInsets(false);
        for view in [&**search as &NSView, &logo, &name, &about, &scroll] {
            room.addSubview(view);
        }
        {
            let (search, room_of) = (search.clone(), Weak::from(&*room));
            room.set_place(move |size| {
                // Under the buttons of the window.
                let top = room_of.load().map_or(0.0, |room| room.safeAreaInsets().top);
                let (edge, scale) = (10.0, look.scale);
                let at = |view: &NSView, x: f64, y: f64, w: f64, h: f64| put(view, Area::new(x, y.round(), w, h).turned(look.turn, size.width));
                let high = size_of(&search).1;
                at(&search, edge, top, size.width - 2.0 * edge, high);
                let y = top + high + 12.0 * scale;
                let picture = 36.0 * scale;
                at(&logo, edge + 6.0, y, picture, picture);
                let (first, second) = (size_of(&name).1, size_of(&about).1);
                let (x, start) = (edge + 6.0 + picture + 10.0 * scale, y + (picture - first - second) / 2.0);
                at(&name, x, start, size.width - x - edge, first);
                at(&about, x, start + first, size.width - x - edge, second);
                let below = y + picture + 8.0 * scale;
                at(&scroll, 0.0, below, size.width, size.height - below);
            });
        }
        let side = Self { room, search, list, query: RefCell::default(), lines, texts: texts.clone() };
        side.listen();
        side.show_pages();
        side
    }

    fn listen(&self) {
        // The button that empties it does not count as typing.
        on_act(&self.search, || with(|window| window.look_for()));
        let (list, of) = (Weak::from(&*self.list), Weak::from(&*self.search));
        on_typing(
            &self.search,
            Typing {
                changed: Some(Rc::new(|| with(|window| window.look_for()))),
                command: Some(Box::new(move |command| {
                    let Some(list) = list.load() else { return false };
                    if command == sel!(moveDown:) {
                        choose(&list, list.selectedRow() + 1);
                    } else if command == sel!(moveUp:) {
                        choose(&list, (list.selectedRow() - 1).max(0));
                    } else if command == sel!(insertNewline:) {
                        crate::later::later(|| with(|window| window.go_to_found()));
                    } else if command == sel!(cancelOperation:) {
                        let Some(search) = of.load().filter(|search| search.stringValue().length() > 0) else { return false };
                        search.setStringValue(&NSString::new());
                        crate::later::later(|| with(|window| window.look_for()));
                    } else {
                        return false;
                    }
                    true
                })),
                ..Typing::default()
            },
        );
    }

    pub fn show_pages(&self) {
        let line = |page: &oddsnap_pages::Page| Line {
            title: self.texts.translate(page.title).into_owned(),
            place: String::new(),
            symbol: match page.mac_icon.unwrap_or(page.icon) {
                Icon::Glyph(glyph) => Some(symbols::of_glyph(glyph)),
                Icon::Drawing(_) => None,
            },
        };
        self.lines.lines.replace(self.lines.pages.iter().map(|p| p.map(|p| line(&pages()[p]))).collect());
        self.lines.is_found.set(false);
        self.list.setAllowsEmptySelection(false);
        self.list.reloadData();
    }

    pub fn show_found(&self, found: &[Found]) {
        let lines = found.iter().map(|one| {
            let mut place = self.texts.translate(one.page.title).into_owned();
            if !one.group.is_empty() {
                place += &format!(" \u{203a} {}", self.texts.translate(one.group));
            }
            Line { title: self.texts.translate(one.title).into_owned(), place, symbol: None }
        });
        let mut lines: Vec<_> = lines.map(Some).collect();
        if lines.is_empty() {
            lines.push(Some(Line { title: self.texts.translate(NOTHING_FOUND).into_owned(), place: String::new(), symbol: None }));
        }
        self.lines.lines.replace(lines);
        self.lines.is_found.set(true);
        self.list.setAllowsEmptySelection(true);
        self.list.reloadData();
        if !found.is_empty() {
            choose(&self.list, 0);
        }
    }

    pub fn is_found(&self) -> bool {
        self.lines.is_found.get()
    }

    /// The page that is marked, unless the list has what was found.
    pub fn marked(&self) -> Option<usize> {
        let row = usize::try_from(self.list.selectedRow()).ok().filter(|_| !self.is_found())?;
        self.lines.pages.get(row).copied().flatten()
    }

    /// Marks the page that is open.
    pub fn mark(&self, p: usize) {
        if self.is_found() || self.marked() == Some(p) {
            return;
        }
        if let Some(row) = self.lines.pages.iter().position(|page| *page == Some(p)) {
            choose(&self.list, row as isize);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_between_two_kinds_is_a_row_of_its_own() {
        assert_eq!(rows([false, false, true, false, true].into_iter()), [Some(0), Some(1), None, Some(2), Some(3), None, Some(4)]);
    }
}
