//! A page of the settings: groups with rows, like those of System Settings.

use crate::cards::Said;
use crate::controls::Piece;
use crate::lists::ListView;
use crate::look::{high, set_text, Ink, Look};
use crate::places::{self, row, Area, Height, SIDE};
use crate::views::{as_view, ns, on_act, put, size_of, Room};
use crate::window::with;
use objc2::rc::Retained;
use objc2_app_kit::*;
use objc2_foundation::{NSPoint, NSSize, NSString};
use oddsnap_languages::Texts;
use oddsnap_pages::{Choice, Control, Group, Kind, List, More, Page, Row, VERSION};
use std::cell::{Cell, RefCell};

/// Where a control is: its group, its row and its own number.
pub type At = (usize, usize, usize);

/// Next to the groups.
const EDGE: f64 = 20.0;
/// Wider rows are hard to read.
const WIDEST: f64 = 760.0;
/// Before the title of a row.
const ICON: f64 = 20.0;
/// Before the title of a group.
const LOGO: f64 = 20.0;

/// A list that `lists.rs` fills.
fn list_of(row: &Row) -> Option<List> {
    row.controls.iter().find_map(|control| if let Kind::List(list) = control.kind { Some(list) } else { None })
}

/// The whole row is one button.
pub fn is_button(row: &Row) -> bool {
    match &row.controls[..] {
        [Control { kind: Kind::Link(_), .. }] => true,
        [Control { kind: Kind::Button { label, .. }, .. }] => label.is_empty(),
        _ => false,
    }
}

/// Text needs all the room it can get, unless the row has an icon and could hold it.
fn is_below(row: &Row, control: &Control) -> bool {
    match control.kind {
        Kind::Text { lines, tags, .. } => lines || !tags.is_empty() || row.icon.is_none(),
        Kind::Secret => row.icon.is_none(),
        _ => false,
    }
}

pub struct ControlView {
    pub at: At,
    pub control: &'static Control,
    pub piece: Piece,
    is_below: bool,
    pub is_shown: Cell<bool>,
    /// Has the value of its setting in it.
    pub is_filled: Cell<bool>,
}

pub struct RowView {
    pub row: &'static Row,
    pub room: Retained<Room>,
    icon: Option<Retained<NSImageView>>,
    title: Option<Retained<NSView>>,
    /// The title where it is a text, to know how high it is.
    title_text: Option<Retained<NSTextField>>,
    pub description: Retained<NSTextField>,
    pub controls: Vec<ControlView>,
    pub list: Option<ListView>,
    /// At the end of a row that is one button.
    sign: Option<Retained<NSImageView>>,
    line: Retained<NSBox>,
    pub is_shown: Cell<bool>,
}

pub struct GroupView {
    pub group: &'static Group,
    /// Of the service that the group is about.
    logo: Option<Retained<NSImageView>>,
    title: Option<Retained<NSTextField>>,
    badges: Vec<Retained<NSTextField>>,
    description: Option<Retained<NSTextField>>,
    back: Retained<NSBox>,
    pub rows: Vec<RowView>,
    pub is_shown: Cell<bool>,
}

pub struct Built {
    look: Look,
    pub scroll: Retained<NSScrollView>,
    pub sheet: Retained<Room>,
    pub groups: Vec<GroupView>,
    /// The parts of the page that can be closed, each with its button.
    folds: Vec<(&'static str, Retained<NSButton>)>,
    opened: RefCell<Vec<&'static str>>,
}

pub struct Maker<'a> {
    pub look: Look,
    pub texts: &'a Texts,
    pub more: &'a dyn Fn(More) -> Vec<Choice>,
    /// The number of the page.
    pub p: usize,
}

pub fn separator(look: Look) -> Retained<NSBox> {
    let line = NSBox::new(look.here);
    line.setBoxType(NSBoxType::Separator);
    line
}

/// The rounded area behind the rows of a group.
pub fn back(look: Look) -> Retained<NSBox> {
    let back = NSBox::new(look.here);
    back.setBoxType(NSBoxType::Primary);
    back.setTitlePosition(NSTitlePosition::NoTitle);
    back
}

/// A scroll view around something that is as wide as it.
pub fn scrolling(look: Look, inside: &NSView) -> Retained<NSScrollView> {
    let scroll = NSScrollView::new(look.here);
    scroll.setHasVerticalScroller(true);
    scroll.setAutohidesScrollers(true);
    scroll.setDrawsBackground(false);
    scroll.setDocumentView(Some(inside));
    scroll
}

impl Maker<'_> {
    fn text(&self, text: &str) -> String {
        self.texts.translate(text).into_owned()
    }

    pub fn page(&self, page: &'static Page) -> Built {
        let sheet = Room::new(self.look.here);
        let mut folds: Vec<(&'static str, Retained<NSButton>)> = Vec::new();
        for title in page.groups.iter().filter_map(|group| group.fold) {
            if folds.iter().all(|(other, _)| *other != title) {
                let button = self.look.button(&self.text(title));
                button.setBordered(false);
                button.setFont(Some(&self.look.font(13.0, true)));
                button.setImagePosition(NSCellImagePosition::ImageLeading);
                let p = self.p;
                on_act(&button, move || with(|window| window.unfold(p, title)));
                sheet.addSubview(&button);
                folds.push((title, button));
            }
        }
        let groups = page.groups.iter().enumerate().map(|(g, group)| self.group(g, group, &sheet)).collect();
        let built = Built { look: self.look, scroll: scrolling(self.look, &sheet), sheet, groups, folds, opened: RefCell::default() };
        built.show_folds();
        built
    }

    fn group(&self, g: usize, group: &'static Group, sheet: &Room) -> GroupView {
        let look = self.look;
        let title = (!group.title.is_empty()).then(|| look.label(&self.text(group.title), 13.0, true, Ink::First));
        let badges: Vec<_> = group.badges.iter().map(|badge| look.line(&self.text(badge), 11.0, false, Ink::Second)).collect();
        let description = (!group.description.is_empty()).then(|| look.label(&self.text(group.description), 11.0, false, Ink::Second));
        if let Some(title) = &title {
            // A screen reader can go from one to the next.
            title.setAccessibilityRole(Some(&NSString::from_str("AXHeading")));
        }
        for text in title.iter().chain(&badges).chain(&description) {
            sheet.addSubview(text);
        }
        let logo = group.logo().and_then(|name| look.service(name, LOGO * look.scale)).map(|logo| look.image(Some(&logo)));
        if let Some(logo) = &logo {
            sheet.addSubview(logo);
        }
        let back = back(look);
        sheet.addSubview(&back);
        let rows: Vec<_> = group.rows.iter().enumerate().map(|(r, row)| self.row(g, r, row)).collect();
        for row in &rows {
            sheet.addSubview(&row.room);
            sheet.addSubview(&row.line);
        }
        GroupView { group, logo, title, badges, description, back, rows, is_shown: Cell::new(true) }
    }

    fn row(&self, g: usize, r: usize, row: &'static Row) -> RowView {
        let look = self.look;
        let room = Room::new(look.here);
        let icon = if row.live == Some(VERSION) { Some(look.logo(ICON * look.scale)) } else { row.icon.map(|icon| look.picture(icon)) };
        let mut title_text = None;
        let title = (!row.title.is_empty()).then(|| {
            let title = self.text(row.title);
            if let Some(address) = row.web {
                let link = look.button(&title);
                link.setBordered(false);
                link.setContentTintColor(Some(&NSColor::linkColor()));
                link.setAlignment(if look.turn { NSTextAlignment::Right } else { NSTextAlignment::Left });
                link.setAccessibilityRole(Some(&NSString::from_str("AXLink")));
                on_act(&link, move || with(|window| window.start.app.open_web(address)));
                return as_view(&*link);
            }
            let label = look.label(&title, 13.0, false, Ink::First);
            title_text = Some(label.clone());
            as_view(&*label)
        });
        let description = look.label("", 11.0, false, Ink::Second);
        for view in icon.iter().map(|icon| as_view(&**icon)).chain(title.clone()).chain([as_view(&*description)]) {
            room.addSubview(&view);
        }

        let list = list_of(row).map(|list| ListView::new(look, list, &room));
        let mut controls = Vec::new();
        let mut sign = None;
        for (c, control) in row.controls.iter().enumerate() {
            let at = (g, r, c);
            let piece = if is_button(row) {
                let symbol = if matches!(control.kind, Kind::Link(_)) { "arrow.up.right.square" } else { "play" };
                let picture = look.image(look.symbol(symbol, 13.0).as_deref());
                picture.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
                room.addSubview(&picture);
                sign = Some(picture);
                Piece::whole_row(look)
            } else {
                Piece::new(self, control)
            };
            piece.say(&self.spoken(row, control));
            piece.listen(self.p, at);
            for view in piece.views() {
                room.addSubview(view);
            }
            controls.push(ControlView { at, control, piece, is_below: is_below(row, control), is_shown: Cell::new(true), is_filled: Cell::new(false) });
        }
        RowView { row, room, icon, title, title_text, description, controls, list, sign, line: separator(look), is_shown: Cell::new(true) }
    }

    /// What a screen reader says, and what appears when the pointer is on it.
    fn spoken(&self, row: &Row, control: &Control) -> Said {
        let title = if control.name.is_empty() { row.title } else { control.name };
        let help = if control.hint.is_empty() { row.description } else { control.hint };
        Said { tip: self.text(control.hint), name: self.text(title), help: self.text(help) }
    }
}

impl RowView {
    fn is_tools(&self) -> bool {
        self.list.as_ref().is_some_and(ListView::is_tools)
    }

    /// Gives everything in it its place, and tells how high it is.
    fn place(&self, look: Look, width: f64) -> f64 {
        if let (true, Some(list)) = (self.is_tools(), &self.list) {
            let height = list.height(width);
            list.place(Area::new(0.0, 0.0, width, height));
            return height;
        }
        let shown = || self.controls.iter().filter(|view| view.is_shown.get() && !matches!(view.piece, Piece::Whole(_) | Piece::Nothing));
        let mut asked = places::Row { icon: self.icon.as_ref().map(|_| ICON * look.scale), ..places::Row::default() };
        if let Some(title) = &self.title {
            asked.title = Some(match &self.title_text {
                Some(text) => Box::new(|width| high(text, width)),
                None => Box::new(|_| size_of(title).1),
            });
        }
        if !self.description.isHidden() {
            asked.description = Some(Box::new(|width| high(&self.description, width)));
        }
        let beside: Vec<_> = shown().filter(|view| !view.is_below).collect();
        let below: Vec<_> = shown().filter(|view| view.is_below).collect();
        asked.right = beside.iter().map(|view| view.piece.size(look)).chain(self.sign.iter().map(|sign| size_of(sign))).collect();
        asked.below = below.iter().map(|view| Box::new(|width| view.piece.height(look, width)) as Height).collect();
        if let Some(list) = &self.list {
            asked.below.push(Box::new(|width| list.height(width)));
        }

        let placed = row(&asked, width, look.scale, look.turn);
        if let Some(icon) = &self.icon {
            put(icon, placed.icon);
        }
        if let Some(title) = &self.title {
            // Only the words of a link can be pressed.
            let area = if self.title_text.is_some() { placed.title } else {
                let wide = size_of(title).0.min(placed.title.w);
                Area { x: if look.turn { placed.title.x + placed.title.w - wide } else { placed.title.x }, w: wide, ..placed.title }
            };
            put(title, area);
        }
        put(&self.description, placed.description);
        for (view, area) in beside.iter().zip(&placed.right) {
            view.piece.place(look, *area);
        }
        if let (Some(sign), Some(area)) = (&self.sign, placed.right.last()) {
            put(sign, *area);
        }
        for (view, area) in below.iter().zip(&placed.below) {
            view.piece.place(look, *area);
        }
        if let (Some(list), Some(area)) = (&self.list, placed.below.last()) {
            list.place(*area);
        }
        for view in &self.controls {
            if let Piece::Whole(button) = &view.piece {
                put(button, Area::new(0.0, 0.0, width, placed.height));
            }
        }
        placed.height
    }
}

impl Built {
    fn is_open(&self, group: &Group) -> bool {
        group.fold.is_none_or(|fold| self.opened.borrow().contains(&fold))
    }

    pub fn unfold(&self, fold: &'static str, open: Option<bool>) {
        let is_open = self.opened.borrow().contains(&fold);
        if open == Some(is_open) {
            return;
        }
        if is_open { self.opened.borrow_mut().retain(|other| *other != fold) } else { self.opened.borrow_mut().push(fold) }
        self.show_folds();
        self.changed();
    }

    fn show_folds(&self) {
        for (fold, button) in &self.folds {
            let is_open = self.opened.borrow().contains(fold);
            let symbol = if is_open { "chevron.down" } else { "chevron.forward" };
            button.setImage(self.look.symbol(symbol, 11.0).as_deref());
            button.setAccessibilityExpanded(is_open);
        }
    }

    pub fn control(&self, (g, r, c): At) -> Option<&ControlView> {
        self.groups.get(g)?.rows.get(r)?.controls.get(c)
    }

    pub fn controls(&self) -> impl Iterator<Item = &ControlView> {
        self.groups.iter().flat_map(|group| &group.rows).flat_map(|row| &row.controls)
    }

    pub fn lists(&self) -> impl Iterator<Item = &ListView> {
        self.groups.iter().flat_map(|group| &group.rows).filter_map(|row| row.list.as_ref())
    }

    /// `text` is the description. An empty one takes no room.
    pub fn describe(&self, row: &RowView, text: &str) {
        row.description.setHidden(text.is_empty());
        set_text(&row.description, text);
        for view in &row.controls {
            if view.control.hint.is_empty() {
                view.piece.set_help(text);
            }
        }
    }

    /// Something has another size, or is shown or hidden now.
    pub fn changed(&self) {
        self.sheet.setNeedsLayout(true);
    }

    pub fn place(&self) {
        let look = self.look;
        let all = self.scroll.contentSize().width;
        if all < 1.0 {
            return;
        }
        let edge = EDGE * look.scale;
        let width = (all - 2.0 * edge).clamp(1.0, WIDEST * look.scale);
        let left = ((all - width) / 2.0).floor();
        let inset = SIDE * look.scale;
        let at = |x: f64, y: f64, w: f64, h: f64| Area::new(x, y, w, h).turned(look.turn, width);
        let moved = |area: Area| Area { x: area.x + left, ..area };
        let mut y = 8.0 * look.scale;
        let mut last_fold = None;
        for group in &self.groups {
            let is_there = group.is_shown.get() && group.rows.iter().any(|row| row.is_shown.get());
            if let Some((fold, button)) = self.folds.iter().find(|(fold, _)| group.group.fold == Some(fold)) {
                if last_fold != Some(*fold) {
                    // Of all its parts, at least one has to be there.
                    let any = self.groups.iter().any(|other| other.group.fold == Some(fold) && other.is_shown.get());
                    button.setHidden(!any);
                    if any {
                        let (w, h) = size_of(button);
                        put(button, moved(at(inset, y, w.min(width), h)));
                        y += h + 12.0 * look.scale;
                    }
                    last_fold = Some(*fold);
                }
            }
            let shown = is_there && self.is_open(group.group);
            for text in group.title.iter().chain(&group.badges).chain(&group.description) {
                text.setHidden(!shown);
            }
            if let Some(logo) = &group.logo {
                logo.setHidden(!shown);
            }
            group.back.setHidden(!shown);
            for row in &group.rows {
                row.room.setHidden(!(shown && row.is_shown.get()));
                row.line.setHidden(true);
            }
            if !shown {
                continue;
            }
            if let Some(title) = &group.title {
                let start = inset + if group.logo.is_some() { (LOGO + 8.0) * look.scale } else { 0.0 };
                let room = width - start - inset;
                let wide = if group.badges.is_empty() { room } else { size_of(title).0.min(room) };
                let text = high(title, wide);
                let height = if group.logo.is_some() { text.max(LOGO * look.scale) } else { text };
                if let Some(logo) = &group.logo {
                    put(logo, moved(at(inset, y + (height - LOGO * look.scale) / 2.0, LOGO * look.scale, LOGO * look.scale)));
                }
                put(title, moved(at(start, y + ((height - text) / 2.0).round(), wide, text)));
                let mut x = start + wide + 8.0 * look.scale;
                for badge in &group.badges {
                    let (w, h) = size_of(badge);
                    put(badge, moved(at(x, y + (height - h), w, h)));
                    x += w + 8.0 * look.scale;
                }
                y += height + 2.0;
            }
            if let Some(description) = &group.description {
                let height = high(description, width - 2.0 * inset);
                put(description, moved(at(inset, y, width - 2.0 * inset, height)));
                y += height + 2.0;
            }
            if group.title.is_some() || group.description.is_some() {
                y += 6.0 * look.scale;
            }
            let top = y;
            let shown_rows: Vec<_> = group.rows.iter().filter(|row| row.is_shown.get()).collect();
            for (n, row) in shown_rows.iter().enumerate() {
                let height = row.place(look, width);
                row.room.setFrame(ns(Area::new(left, y, width, height)));
                y += height;
                if n + 1 < shown_rows.len() {
                    row.line.setHidden(false);
                    row.line.setFrame(ns(Area::new(left + inset, y - 0.5, width - 2.0 * inset, 1.0)));
                }
            }
            put(&group.back, Area::new(left, top, width, y - top));
            y += 20.0 * look.scale;
        }
        let size = NSSize::new(all, y);
        if self.sheet.frame().size != size {
            self.sheet.setFrameSize(size);
        }
    }

    pub fn to_top(&self) {
        let seen = self.scroll.contentView();
        seen.scrollToPoint(NSPoint::new(0.0, -self.scroll.contentInsets().top));
        self.scroll.reflectScrolledClipView(&seen);
    }

    /// Into the middle of what can be seen.
    pub fn show(&self, view: &NSView) {
        self.sheet.layoutSubtreeIfNeeded();
        let area = view.convertRect_toView(view.bounds(), Some(&self.sheet));
        let seen = self.scroll.contentSize().height;
        let around = ((seen - area.size.height) / 2.0 - 1.0).max(0.0);
        let (top, all) = (area.origin.y - around, self.sheet.frame().size.height);
        let from = top.max(0.0);
        self.sheet.scrollRectToVisible(ns(Area::new(0.0, from, 1.0, (area.size.height + 2.0 * around).min(all - from))));
    }

}
