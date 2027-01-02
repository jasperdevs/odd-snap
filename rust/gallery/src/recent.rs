//! The small window with the last captures. This decides what is in it, draws it and says what a click means. The part
//! per system gives it a window with a frame of its own.

use crate::cards::{item, open_in, Action, Menu};
use crate::dates::Dates;
use crate::indexer::is_same;
use crate::page::{ask_delete, Question};
use oddsnap_core::canvas::Canvas;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::icons::IconCache;
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, Look, CONTROL_RADIUS};
use oddsnap_core::message::wrap;
use oddsnap_core::readable::{Readable, Role};
use oddsnap_core::text::{Fonts, Style};
use oddsnap_history::{path_key, Entry, Kind};
use oddsnap_languages::{Arg, Texts};
use oddsnap_pictures::scale;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

const MOST: usize = 24;
const TOP: i32 = 52;
const BOTTOM: i32 = 52;
const BUTTON: i32 = 32;
const EDGE: i32 = 12;
const ROW: i32 = 60;
const STEP: i32 = ROW + 2;
const SMALL: (i32, i32) = (64, 44);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    New,
    /// What else can be captured.
    Options,
    Folder,
    Settings,
    Row(usize),
    Copy(usize),
    More(usize),
    History,
}

/// The keys that do something here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    /// Also the space bar.
    Enter,
    Delete,
    /// Ctrl+C
    Copy,
    Escape,
    /// The next button, or the one before.
    Tab { back: bool },
}

#[derive(Clone, Debug, PartialEq)]
pub enum RecentAction {
    /// The tool with this id: "rect" or "_record".
    Capture(&'static str),
    /// "Screenshot" and "Record" in a menu at this place.
    AskCapture(Rect),
    OpenFolder,
    OpenSettings,
    OpenHistory,
    Do(Action, Arc<Entry>),
    /// The menu of a capture, at this place.
    AskMore(Arc<Entry>, Rect),
    Close,
}

/// Where the window goes: its place on the screen, and how small and wide it may get.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub place: Rect,
    pub least: (i32, i32),
    pub widest: i32,
}

pub struct Recent {
    look: Look,
    texts: Rc<Texts>,
    size: (i32, i32),
    rows: Vec<Arc<Entry>>,
    when: Vec<String>,
    pictures: HashMap<String, Image>,
    selected: Option<usize>,
    /// Where the keyboard is.
    focus: Hit,
    /// The frame around it is only there for those who use the keyboard.
    shows_focus: bool,
    hovered: Option<Hit>,
    pressed: Option<(Hit, Point)>,
    scroll: i32,
    status: String,
    new_width: i32,
    history_width: i32,
}

fn style(look: &Look, size: f32) -> Style {
    Style::plain(size * look.scale)
}

impl Recent {
    /// `size` is that of the inside of the window, in pixels.
    pub fn new(look: Look, texts: Rc<Texts>, size: (i32, i32), fonts: &mut dyn Fonts) -> Self {
        let mut recent = Self {
            look, texts, size, rows: vec![], when: vec![], pictures: HashMap::new(), selected: None, focus: Hit::Row(0), shows_focus: false,
            hovered: None, pressed: None, scroll: 0, status: String::new(), new_width: 0, history_width: 0,
        };
        recent.measure(fonts);
        recent
    }

    /// At the top right of a monitor. `work` is that monitor without its taskbar.
    pub fn place(work: Rect, scale: f32) -> Shown {
        let px = |n: i32| (n as f32 * scale).round() as i32;
        let (w, h) = (px(400).min(work.w - px(24)), px(640).min(work.h - px(24)));
        Shown { place: Rect::new(work.right() - w - px(12), work.y + px(12), w, h), least: (px(340).max(320).min(w), px(320).max(240).min(h)), widest: px(520) }
    }

    /// For another monitor, theme or language.
    pub fn set_look(&mut self, look: Look, texts: Rc<Texts>, fonts: &mut dyn Fonts) {
        if look.scale != self.look.scale {
            self.pictures.clear();
        }
        (self.look, self.texts) = (look, texts);
        self.measure(fonts);
    }

    fn measure(&mut self, fonts: &mut dyn Fonts) {
        let style = style(&self.look, 14.0);
        let mut width = |text: &str| fonts.measure(&self.texts.translate(text), &style).0;
        (self.new_width, self.history_width) = (width("New capture") + self.look.px(12 + 16 + 8 + 12), width("Open full history") + self.look.px(8));
        self.scroll_to(self.scroll);
    }

    pub fn set_size(&mut self, size: (i32, i32)) {
        self.size = size;
        self.scroll_to(self.scroll);
    }

    /// The last ones of history, the newest first. A selected one stays selected while it is there.
    pub fn set_entries(&mut self, entries: &[Arc<Entry>], dates: &dyn Dates) {
        let selected = self.selected.and_then(|i| self.rows.get(i)).cloned();
        let mut seen = HashSet::new();
        let mut all: Vec<_> = entries.iter().filter(|e| !e.path.trim().is_empty()).cloned().collect();
        all.sort_by_key(|e| std::cmp::Reverse(e.captured_at.utc_ticks(0)));
        all.retain(|e| seen.len() < MOST && seen.insert(path_key(&e.path)));
        self.rows = all;
        self.when = self.rows.iter().map(|e| dates.day_and_time(&dates.clock(e.captured_at), self.texts.language.code)).collect();
        self.pictures.retain(|key, _| self.rows.iter().any(|e| picture_key(e) == *key));
        self.selected = selected.and_then(|old| self.rows.iter().position(|e| is_same(e, &old))).or((!self.rows.is_empty()).then_some(0));
        self.status = match self.rows.len() {
            0 => String::new(),
            count => self.texts.format(self.texts.singular_if_one(count, "{0} captures"), &[Arg::Number(count as i64)]),
        };
        (self.hovered, self.pressed) = (None, None);
        self.scroll_to(self.scroll);
    }

    /// History could not be read, or something did not work. `why` comes from the system.
    pub fn set_error(&mut self, text: &str, why: &str) {
        let text = self.texts.translate(text);
        self.status = if why.is_empty() { text.into_owned() } else { format!("{text}: {why}") };
    }

    pub fn copied(&mut self) {
        self.status = self.texts.translate("Copied").into_owned();
    }

    /// Before a file is dragged or opened that is not there any more.
    pub fn missing(&mut self) {
        self.set_error("This capture is no longer on disk.", "");
    }

    pub fn rows(&self) -> &[Arc<Entry>] {
        &self.rows
    }

    pub fn selected(&self) -> Option<&Arc<Entry>> {
        self.rows.get(self.selected?)
    }

    /// Those without a picture so far, from the top. Recordings have a sign instead.
    pub fn wanted(&self) -> Vec<Arc<Entry>> {
        self.rows.iter().filter(|e| e.kind != Kind::Video && !self.pictures.contains_key(&picture_key(e))).cloned().collect()
    }

    /// True when it is seen now.
    pub fn set_picture(&mut self, entry: &Entry, image: &Image) -> bool {
        let is_here = self.rows.iter().any(|e| picture_key(e) == picture_key(entry));
        if is_here && image.width > 0 && image.height > 0 {
            let (w, h) = (self.look.px(SMALL.0), self.look.px(SMALL.1));
            // It fills its place, and what is too much on two sides is cut off.
            let share = (w as f32 / image.width as f32).max(h as f32 / image.height as f32);
            let (across, down) = (image.width as f32 * share, image.height as f32 * share);
            let area = ((w as f32 - across) / 2.0, (h as f32 - down) / 2.0, across, down);
            self.pictures.insert(picture_key(entry), scale::stretched(image, area, w, h));
        }
        is_here
    }

    // Places

    fn turned(&self, r: Rect) -> Rect {
        if self.texts.language.right_to_left { Rect::new(self.size.0 - r.right(), r.y, r.w, r.h) } else { r }
    }

    fn list(&self) -> Rect {
        let px = |n| self.look.px(n);
        Rect::edges(0, px(TOP), self.size.0, (self.size.1 - px(BOTTOM)).max(px(TOP)))
    }

    fn step(&self) -> i32 {
        self.look.px(STEP)
    }

    fn most_scroll(&self) -> i32 {
        (self.rows.len() as i32 * self.step() - self.list().h).max(0)
    }

    pub fn area_of(&self, hit: Hit) -> Rect {
        let px = |n| self.look.px(n);
        let (w, h, size) = (self.size.0, self.size.1, px(BUTTON));
        let row = |i: usize| Rect::new(px(EDGE), self.list().y + i as i32 * self.step() - self.scroll, w - px(EDGE) * 2, px(ROW));
        let of_row = |i: usize, from_end: i32| {
            let row = row(i);
            Rect::new(row.right() - px(8) - size * from_end, row.y + (row.h - size) / 2, size, size)
        };
        self.turned(match hit {
            Hit::New => Rect::new(px(16), px(8), self.new_width, size),
            Hit::Options => Rect::new(px(16) + self.new_width, px(8), size, size),
            Hit::Folder => Rect::new(w - px(EDGE) - size * 2 - px(4), px(8), size, size),
            Hit::Settings => Rect::new(w - px(EDGE) - size, px(8), size, size),
            Hit::Row(i) => row(i),
            Hit::Copy(i) => of_row(i, 2),
            Hit::More(i) => of_row(i, 1),
            Hit::History => Rect::new(w - px(EDGE) - self.history_width, h - px(BOTTOM) + px(10), self.history_width, size),
        })
    }

    pub fn at(&self, p: Point) -> Option<Hit> {
        let buttons = [Hit::New, Hit::Options, Hit::Folder, Hit::Settings, Hit::History];
        if let Some(button) = buttons.into_iter().find(|hit| self.area_of(*hit).contains(p)) {
            return Some(button);
        }
        if !self.list().contains(p) {
            return None;
        }
        let i = usize::try_from((p.y - self.list().y + self.scroll) / self.step()).ok().filter(|i| *i < self.rows.len())?;
        [Hit::Copy(i), Hit::More(i), Hit::Row(i)].into_iter().find(|hit| self.area_of(*hit).contains(p))
    }

    // The mouse. Each says whether the window has to be drawn again.

    pub fn pointer_moved(&mut self, p: Option<Point>) -> bool {
        let hovered = p.and_then(|p| self.at(p));
        std::mem::replace(&mut self.hovered, hovered) != hovered
    }

    pub fn pointer_pressed(&mut self, p: Point) {
        self.pressed = self.at(p).map(|hit| (hit, p));
        self.shows_focus = false;
        if let Some(Hit::Row(i) | Hit::Copy(i) | Hit::More(i)) = self.at(p) {
            (self.selected, self.focus) = (Some(i), Hit::Row(i));
        }
    }

    /// The capture to drag out of the window, once the pressed mouse went far enough.
    pub fn drag(&mut self, p: Point) -> Option<Arc<Entry>> {
        let Some((Hit::Row(i), from)) = self.pressed else { return None };
        let far = self.look.px(5);
        if (p.x - from.x).abs() < far && (p.y - from.y).abs() < far {
            return None;
        }
        self.pressed = None;
        self.rows.get(i).cloned()
    }

    pub fn pointer_released(&mut self, p: Point) -> Option<RecentAction> {
        let (hit, _) = self.pressed.take()?;
        (self.at(p) == Some(hit) && !matches!(hit, Hit::Row(_))).then(|| self.press(hit))?
    }

    pub fn double_click(&mut self, p: Point) -> Option<RecentAction> {
        match self.at(p)? {
            Hit::Row(i) => Some(RecentAction::Do(Action::Edit, self.rows.get(i)?.clone())),
            // The second of two quick clicks on a button is a click too.
            hit => self.press(hit),
        }
    }

    pub fn right_click(&mut self, p: Point) -> Option<RecentAction> {
        let (Hit::Row(i) | Hit::Copy(i) | Hit::More(i)) = self.at(p)? else { return None };
        (self.selected, self.focus) = (Some(i), Hit::Row(i));
        Some(RecentAction::AskMore(self.rows.get(i)?.clone(), Rect::new(p.x, p.y, 0, 0)))
    }

    fn press(&self, hit: Hit) -> Option<RecentAction> {
        let entry = |i: usize| self.rows.get(i).cloned();
        Some(match hit {
            Hit::New => RecentAction::Capture("rect"),
            Hit::Options => RecentAction::AskCapture(self.area_of(hit)),
            Hit::Folder => RecentAction::OpenFolder,
            Hit::Settings => RecentAction::OpenSettings,
            Hit::History => RecentAction::OpenHistory,
            // An editor opens it, or the usual program when there is none for it.
            Hit::Row(i) => RecentAction::Do(Action::Edit, entry(i)?),
            Hit::Copy(i) => RecentAction::Do(Action::CopyCapture, entry(i)?),
            Hit::More(i) => RecentAction::AskMore(entry(i)?, self.area_of(hit)),
        })
    }

    /// In pixels, down is more. True when something moved.
    pub fn scroll_by(&mut self, pixels: i32) -> bool {
        let before = self.scroll;
        self.scroll_to(before + pixels);
        self.hovered = None;
        self.scroll != before
    }

    fn scroll_to(&mut self, scroll: i32) {
        self.scroll = scroll.clamp(0, self.most_scroll());
    }

    // The keyboard

    pub fn key(&mut self, key: Key) -> Option<RecentAction> {
        let last = self.rows.len().checked_sub(1);
        let page = (self.list().h / self.step()).max(1) as usize;
        let now = self.selected.unwrap_or(0);
        self.shows_focus = true;
        let to = match key {
            Key::Escape => return Some(RecentAction::Close),
            Key::Delete => return self.selected().cloned().map(|e| RecentAction::Do(Action::Delete, e)),
            Key::Copy => return self.selected().cloned().map(|e| RecentAction::Do(Action::CopyCapture, e)),
            Key::Enter => return self.press(self.focus),
            Key::Tab { back } => {
                self.next_focus(back);
                return None;
            }
            Key::Up => now.saturating_sub(1),
            Key::Down => now + 1,
            Key::PageUp => now.saturating_sub(page),
            Key::PageDown => now + page,
            Key::Home => 0,
            Key::End => usize::MAX,
        };
        let to = to.min(last?);
        (self.selected, self.focus) = (Some(to), Hit::Row(to));
        let (top, height) = (to as i32 * self.step(), self.list().h);
        self.scroll_to(self.scroll.min(top).max(top + self.step() - height));
        None
    }

    fn next_focus(&mut self, back: bool) {
        let mut all = vec![Hit::New, Hit::Options, Hit::Folder, Hit::Settings];
        if let Some(i) = self.selected {
            all.extend([Hit::Row(i), Hit::Copy(i), Hit::More(i)]);
        }
        all.push(Hit::History);
        let now = all.iter().position(|hit| *hit == self.focus).unwrap_or(0);
        self.focus = all[(now + if back { all.len() - 1 } else { 1 }) % all.len()];
    }

    // Texts

    /// What a button does, for its tip and for a screen reader. A row says its file and its date.
    pub fn tip(&self, hit: Hit) -> String {
        let text = match hit {
            Hit::New => "New capture",
            Hit::Options => "Capture options",
            Hit::Folder => "Open capture folder",
            Hit::Settings => "Settings",
            Hit::Copy(_) => "Copy capture",
            Hit::More(_) => "More capture actions",
            Hit::History => "Open full history",
            Hit::Row(i) => return self.rows.get(i).map_or(String::new(), |e| format!("{}, {}", e.file_name, self.when[i])),
        };
        self.texts.translate(text).into_owned()
    }

    /// What a screen reader finds: the buttons, the captures that are seen, and what is said at the bottom.
    pub fn readable(&self) -> Vec<Readable> {
        let one = |hit: Hit, place: Rect, is_on: bool| {
            let name = self.tip(hit);
            Readable { is_on, has_focus: self.focus == hit, ..Readable::new(Role::Button, &name, "", place) }
        };
        let mut all: Vec<_> = [Hit::New, Hit::Options, Hit::Folder, Hit::Settings].into_iter().map(|hit| one(hit, self.area_of(hit), false)).collect();
        let list = self.list();
        for i in 0..self.rows.len() {
            for hit in [Hit::Row(i), Hit::Copy(i), Hit::More(i)] {
                let place = self.area_of(hit).intersect(list);
                if !place.is_empty() {
                    all.push(one(hit, place, hit == Hit::Row(i) && self.selected == Some(i)));
                }
            }
        }
        if self.rows.is_empty() {
            all.push(Readable::new(Role::Text, &self.texts.translate("No recent captures"), "", list));
        }
        let history = self.area_of(Hit::History);
        all.push(one(Hit::History, history, false));
        if !self.status.is_empty() {
            let place = self.turned(Rect::new(self.look.px(16), history.y, (self.size.0 - self.history_width - self.look.px(EDGE + 32)).max(1), history.h));
            all.push(Readable::new(Role::Text, &self.status, "", place));
        }
        all
    }

    pub fn hovered(&self) -> Option<Hit> {
        self.hovered
    }

    /// The menu of a capture. Copy and the path are always about the file here, not about its upload.
    pub fn menu(entry: &Entry, texts: &Texts) -> Vec<Menu> {
        let one = |action, label| Menu::Item(item(texts, action, label, ""));
        let is_picture = !matches!(entry.kind, Kind::Video | Kind::Gif);
        let mut all = vec![one(Action::Edit, "Edit")];
        all.extend(is_picture.then(|| one(Action::Pin, "Pin on top")));
        all.extend([one(Action::CopyCapture, "Copy"), one(Action::CopyPath, "Copy file path"), one(Action::ShowInFolder, "Show in folder")]);
        all.push(one(Action::OpenFile, "Open in default app"));
        all.extend(is_picture.then(|| open_in(texts)));
        all.extend([Menu::Line, one(Action::Delete, "Delete")]);
        all
    }

    pub fn ask_delete(entry: &Entry, texts: &Texts) -> Question {
        ask_delete(entry, texts)
    }

    // Drawing

    /// The inside of the window. `pixels` is as large as `set_size` said.
    pub fn draw(&self, pixels: &mut [u32], icons: &mut IconCache, fonts: &mut dyn Fonts) {
        let (w, h) = self.size;
        let (look, all, list) = (&self.look, Rect::new(0, 0, w, h), self.list());
        pixels.fill(0xFF00_0000 | u32::from(look.surface.r) << 16 | u32::from(look.surface.g) << 8 | u32::from(look.surface.b));
        let mut to = Canvas::new(pixels, w, h, list);
        let first = usize::try_from(self.scroll / self.step()).unwrap_or(0);
        for i in first..self.rows.len() {
            if self.area_of(Hit::Row(i)).y >= list.bottom() {
                break;
            }
            self.draw_row(&mut to, i, icons, fonts);
        }
        self.draw_scroll_bar(&mut to);

        let mut to = Canvas::new(to_whole(pixels), w, h, all);
        if self.rows.is_empty() {
            let text = fonts.draw(&self.texts.translate("No recent captures"), &style(look, 14.0));
            let at = Rect::new((w - text.width) / 2, list.y + (list.h - text.height) / 2, text.width, text.height);
            to.fill_mask(&text.cover, at, look.quiet());
        }
        self.draw_top(&mut to, icons, fonts);
        self.draw_bottom(&mut to, fonts);
        if self.shows_focus {
            self.draw_focus(&mut to, list);
        }
    }

    fn is_down(&self, hit: Hit) -> bool {
        self.pressed.is_some_and(|(pressed, _)| pressed == hit) && self.hovered == Some(hit)
    }

    fn radius(&self) -> f32 {
        CONTROL_RADIUS as f32 * self.look.scale
    }

    fn draw_button(&self, to: &mut Canvas, icons: &mut IconCache, hit: Hit, icon: &str) {
        let (area, size) = (self.area_of(hit), self.look.px(16));
        if self.hovered == Some(hit) {
            to.hover(area, self.radius(), &self.look);
        }
        let ink = if self.is_down(hit) { self.look.quiet() } else { self.look.text };
        to.fill_mask(icons.get(icon, false, size), in_middle(area, size, size), ink);
    }

    fn draw_top(&self, to: &mut Canvas, icons: &mut IconCache, fonts: &mut dyn Fonts) {
        let look = &self.look;
        let px = |n| look.px(n);
        let (new, options) = (self.area_of(Hit::New), self.area_of(Hit::Options));
        // One button of two parts: a part under the pointer is a little weaker.
        to.fill_round(new.union(options), self.radius(), look.accent);
        for hit in [Hit::New, Hit::Options] {
            if self.hovered == Some(hit) {
                let weaker = Color { a: if self.is_down(hit) { 51 } else { 26 }, ..look.surface };
                to.fill_round(self.area_of(hit), self.radius(), weaker);
            }
        }
        let edge = if self.texts.language.right_to_left { new.x } else { options.x };
        to.fill(Rect::new(edge, new.y, px(1), new.h), Color { a: 60, ..look.on_accent });
        let size = px(16);
        let inner = |x: i32, w: i32| if self.texts.language.right_to_left { new.right() - x - w } else { new.x + x };
        let icon = Rect::new(inner(px(12), size), new.y + (new.h - size) / 2, size, size);
        to.fill_mask(icons.get("plus", false, size), icon, look.on_accent);
        let text = fonts.draw(&self.texts.translate("New capture"), &style(look, 14.0));
        let at = Rect::new(inner(px(12) + size + px(8), text.width), new.y + (new.h - text.height) / 2, text.width, text.height);
        to.fill_mask(&text.cover, at, look.on_accent);
        let (x, y) = (options.x + options.w / 2, options.y + options.h / 2);
        let (wide, high) = (px(4), px(2));
        let arrow = [Point { x: x - wide, y: y - high }, Point { x, y: y + high }, Point { x: x + wide, y: y - high }];
        to.line(&arrow, false, look.scale * 1.2, look.on_accent);
        self.draw_button(to, icons, Hit::Folder, "folder");
        self.draw_button(to, icons, Hit::Settings, "gear");
    }

    fn draw_bottom(&self, to: &mut Canvas, fonts: &mut dyn Fonts) {
        let look = &self.look;
        let link = self.area_of(Hit::History);
        let style = style(look, 14.0);
        let text = fonts.draw(&self.texts.translate("Open full history"), &style);
        let ink = Color { a: if self.is_down(Hit::History) { 204 } else if self.hovered == Some(Hit::History) { 230 } else { 255 }, ..look.accent };
        to.fill_mask(&text.cover, in_middle(link, text.width, text.height), ink);
        let left = look.px(16);
        let room = self.size.0 - self.history_width - look.px(EDGE) - left * 2;
        let style = self::style(look, 12.0);
        let status = wrap(fonts, &self.status, &style, room.max(1), 1).remove(0);
        let status = fonts.draw(&status, &style);
        let at = self.turned(Rect::new(left, link.y + (link.h - status.height) / 2, status.width, status.height));
        to.fill_mask(&status.cover, at, look.quiet());
    }

    fn draw_row(&self, to: &mut Canvas, i: usize, icons: &mut IconCache, fonts: &mut dyn Fonts) {
        let (look, entry, row) = (&self.look, &self.rows[i], self.area_of(Hit::Row(i)));
        let px = |n| look.px(n);
        let is_hovered = matches!(self.hovered, Some(Hit::Row(n) | Hit::Copy(n) | Hit::More(n)) if n == i);
        let is_selected = self.selected == Some(i);
        if is_hovered || is_selected {
            to.hover(row, self.radius(), look);
        }
        // From the start of the row, whichever side that is.
        let inside = |x: i32, y: i32, w: i32, h: i32| self.turned(Rect::new(px(EDGE) + x, row.y + y, w, h));
        if is_selected {
            to.fill_round(inside(0, (row.h - px(16)) / 2, px(3), px(16)), look.scale * 1.5, look.accent);
        }
        let place = inside(px(12), px(8), px(SMALL.0), px(SMALL.1));
        to.fill_round(place, self.radius(), look.hover);
        to.edge(place, self.radius(), look);
        match self.pictures.get(&picture_key(entry)) {
            Some(small) => to.fill_round_with(place, self.radius(), |x, y| {
                let pixel = small.pixels[((y - place.y) * small.width + x - place.x) as usize];
                Color::argb((pixel >> 24) as u8, (pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8)
            }),
            None => {
                let size = px(18);
                let icon = if entry.kind == Kind::Video { "play" } else { "addImage" };
                to.fill_mask(icons.get(icon, false, size), in_middle(place, size, size), look.muted);
            }
        }
        let start = px(12 + SMALL.0 + 12);
        let room = (row.w - start - px(8) - px(BUTTON) * 2 - px(8)).max(1);
        let lines = [(&entry.file_name, 14.0, look.text, px(20)), (&self.when[i], 12.0, look.quiet(), px(16))];
        let mut y = (row.h - px(20) - px(16)) / 2;
        for (text, size, ink, height) in lines {
            let style = style(look, size);
            let line = wrap(fonts, text, &style, room, 1).remove(0);
            let mask = fonts.draw(&line, &style);
            to.fill_mask(&mask.cover, inside(start, y + (height - mask.height) / 2, mask.width, mask.height), ink);
            y += height;
        }
        self.draw_button(to, icons, Hit::Copy(i), "copy");
        self.draw_button(to, icons, Hit::More(i), "more");
    }

    fn draw_scroll_bar(&self, to: &mut Canvas) {
        let (list, most, px) = (self.list(), self.most_scroll(), |n| self.look.px(n));
        if most == 0 {
            return;
        }
        let height = (i64::from(list.h) * i64::from(list.h) / i64::from(list.h + most)).max(i64::from(px(24))) as i32;
        let y = list.y + (i64::from(list.h - height) * i64::from(self.scroll) / i64::from(most)) as i32;
        to.fill_round(self.turned(Rect::new(self.size.0 - px(5), y, px(3), height)), self.look.scale * 1.5, self.look.muted);
    }

    fn draw_focus(&self, to: &mut Canvas, list: Rect) {
        let area = self.area_of(self.focus);
        let in_list = matches!(self.focus, Hit::Row(_) | Hit::Copy(_) | Hit::More(_));
        if in_list && (area.y < list.y || area.bottom() > list.bottom() || self.rows.is_empty()) {
            return;
        }
        let points = [(area.x, area.y), (area.right(), area.y), (area.right(), area.bottom()), (area.x, area.bottom())].map(|(x, y)| Point { x, y });
        to.line(&points, true, self.look.scale * 2.0, self.look.text);
    }
}

/// Ends what the first canvas borrowed.
fn to_whole(pixels: &mut [u32]) -> &mut [u32] {
    pixels
}

fn picture_key(entry: &Entry) -> String {
    format!("{} {}", path_key(&entry.path), entry.captured_at.0)
}

fn in_middle(area: Rect, w: i32, h: i32) -> Rect {
    Rect::new(area.x + (area.w - w) / 2, area.y + (area.h - h) / 2, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{dates, entries, entry, texts};
    use oddsnap_core::text::Boxes;

    fn look() -> Look {
        Look::new(true, Color::rgb(76, 194, 255), 1.0)
    }

    fn recent(count: usize) -> Recent {
        let mut recent = Recent::new(look(), Rc::new(texts("en")), (400, 600), &mut Boxes);
        recent.set_entries(&entries(count, Kind::Image), &dates());
        recent
    }

    fn middle(r: Rect) -> Point {
        Point { x: r.x + r.w / 2, y: r.y + r.h / 2 }
    }

    fn click(recent: &mut Recent, hit: Hit) -> Option<RecentAction> {
        let p = middle(recent.area_of(hit));
        assert_eq!(recent.at(p), Some(hit));
        recent.pointer_pressed(p);
        recent.pointer_released(p)
    }

    #[test]
    fn shows_the_newest_once() {
        let mut all = entries(40, Kind::Image);
        all.insert(0, Arc::new(Entry { path: all[3].path.to_uppercase(), ..entry("again", Kind::Image, 9999) }));
        all.push(Arc::new(Entry { path: " ".into(), ..entry("none", Kind::Image, 0) }));
        let mut recent = recent(0);
        assert_eq!((recent.status.as_str(), recent.selected()), ("", None));
        recent.set_entries(&all, &dates());
        assert_eq!((recent.rows().len(), &*recent.rows()[0].file_name, &*recent.rows()[23].file_name), (24, "0.png", "23.png"));
        assert_eq!((recent.status.as_str(), recent.when[0].as_str()), ("24 captures", "7/30/2026 6:45 PM"));
        recent.set_entries(&all[1..2], &dates());
        assert_eq!(recent.status, "1 capture");
    }

    #[test]
    fn a_screen_reader_finds_what_is_seen() {
        let mut recent = recent(24);
        recent.key(Key::Down);
        let all = recent.readable();
        let names: Vec<&str> = all.iter().map(|part| part.name.as_str()).collect();
        assert_eq!(names[..5], ["New capture", "Capture options", "Open capture folder", "Settings", &*recent.tip(Hit::Row(0))]);
        assert_eq!(names[names.len() - 2..], ["Open full history", "24 captures"]);
        // Only the rows that fit, and the keyboard is on the second one.
        assert!(!names.contains(&&*recent.tip(Hit::Row(23))));
        let focused: Vec<_> = all.iter().filter(|part| part.has_focus).collect();
        assert!(matches!(focused[..], [one] if one.is_on && one.name == recent.tip(Hit::Row(1))));
    }

    #[test]
    fn the_selected_one_stays_selected() {
        let mut recent = recent(5);
        recent.key(Key::Down);
        recent.key(Key::Down);
        let mut all = entries(5, Kind::Image);
        all.insert(0, Arc::new(entry("new.png", Kind::Image, -5)));
        recent.set_entries(&all, &dates());
        assert_eq!((recent.selected, &*recent.selected().unwrap().file_name), (Some(3), "2.png"));
        recent.set_entries(&all[..2], &dates());
        assert_eq!(recent.selected, Some(0));
    }

    #[test]
    fn every_button_does_something() {
        let mut recent = recent(3);
        let two = recent.rows()[1].clone();
        assert_eq!(click(&mut recent, Hit::New), Some(RecentAction::Capture("rect")));
        assert!(matches!(click(&mut recent, Hit::Options), Some(RecentAction::AskCapture(_))));
        assert_eq!(click(&mut recent, Hit::Folder), Some(RecentAction::OpenFolder));
        assert_eq!(click(&mut recent, Hit::Settings), Some(RecentAction::OpenSettings));
        assert_eq!(click(&mut recent, Hit::History), Some(RecentAction::OpenHistory));
        assert_eq!(click(&mut recent, Hit::Copy(1)), Some(RecentAction::Do(Action::CopyCapture, two.clone())));
        assert!(matches!(click(&mut recent, Hit::More(1)), Some(RecentAction::AskMore(e, _)) if e == two));
        // One click on a row only selects it.
        let p = Point { x: 150, y: recent.area_of(Hit::Row(1)).y + 5 };
        recent.pointer_pressed(p);
        assert_eq!((recent.pointer_released(p), recent.selected), (None, Some(1)));
        assert_eq!(recent.double_click(p), Some(RecentAction::Do(Action::Edit, two.clone())));
        assert_eq!(recent.right_click(p), Some(RecentAction::AskMore(two, Rect::new(p.x, p.y, 0, 0))));
        // Let go somewhere else.
        recent.pointer_pressed(middle(recent.area_of(Hit::New)));
        assert_eq!(recent.pointer_released(p), None);
    }

    #[test]
    fn a_row_is_dragged_after_a_few_pixels() {
        let mut recent = recent(3);
        let p = Point { x: 150, y: recent.area_of(Hit::Row(2)).y + 5 };
        recent.pointer_pressed(p);
        assert_eq!(recent.drag(Point { x: p.x + 4, ..p }), None);
        assert_eq!(recent.drag(Point { x: p.x + 5, ..p }).unwrap().file_name, "2.png");
        assert_eq!((recent.drag(Point { x: p.x + 50, ..p }), recent.pointer_released(p)), (None, None));
        recent.pointer_pressed(middle(recent.area_of(Hit::Copy(0))));
        assert_eq!(recent.drag(p), None);
    }

    #[test]
    fn keys_go_through_the_list() {
        let mut recent = recent(24);
        let list = recent.list();
        for (key, row) in [(Key::Down, 1), (Key::Up, 0), (Key::Up, 0), (Key::PageDown, 8), (Key::End, 23), (Key::Down, 23), (Key::PageUp, 15), (Key::Home, 0)] {
            assert_eq!(recent.key(key), None);
            assert_eq!(recent.selected, Some(row), "{key:?}");
            let area = recent.area_of(Hit::Row(row));
            assert!(area.y >= list.y && area.bottom() <= list.bottom(), "{key:?} {area:?}");
        }
        let first = recent.rows()[0].clone();
        assert_eq!(recent.key(Key::Enter), Some(RecentAction::Do(Action::Edit, first.clone())));
        assert_eq!(recent.key(Key::Delete), Some(RecentAction::Do(Action::Delete, first)));
        assert_eq!(recent.key(Key::Escape), Some(RecentAction::Close));
        recent.key(Key::Tab { back: true });
        assert_eq!(recent.key(Key::Enter), Some(RecentAction::OpenSettings));
        for _ in 0..8 {
            recent.key(Key::Tab { back: false });
        }
        assert_eq!(recent.focus, Hit::Settings);
        let mut empty = self::recent(0);
        assert!([Key::Down, Key::Enter, Key::Delete, Key::Copy].into_iter().all(|key| empty.key(key).is_none()));
    }

    #[test]
    fn menus_fit_the_kind() {
        let labels = |kind| {
            let menu = Recent::menu(&entry("a", kind, 0), &texts("en"));
            menu.iter().map(|m| match m { Menu::Item(item) => item.label.clone(), Menu::Under(label, _) => label.clone(), Menu::Line => "-".into() }).collect::<Vec<_>>().join(", ")
        };
        assert_eq!(labels(Kind::Image), "Edit, Pin on top, Copy, Copy file path, Show in folder, Open in default app, Open in, -, Delete");
        assert_eq!(labels(Kind::Gif), "Edit, Copy, Copy file path, Show in folder, Open in default app, -, Delete");
        assert_eq!(Recent::ask_delete(&entry("a.png", Kind::Image, 0), &texts("en")), ["Delete capture?", "a.png", "Delete", "Cancel"]);
    }

    #[test]
    fn it_is_at_the_top_right_and_fits() {
        let shown = Recent::place(Rect::new(1920, 0, 1920, 1040), 1.0);
        assert_eq!((shown.place, shown.least), (Rect::new(3840 - 412, 12, 400, 640), (340, 320)));
        let small = Recent::place(Rect::new(0, 0, 800, 560), 2.0);
        assert_eq!(small.place, Rect::new(0, 24, 776, 512).intersect(small.place));
        assert!(small.least.1 <= small.place.h);
    }

    #[test]
    fn nothing_is_drawn_over_the_edges() {
        for (size, scale) in [((400, 600), 1.0), ((340, 200), 1.0), ((900, 700), 2.0), ((60, 40), 1.0)] {
            let mut recent = recent(24);
            recent.set_look(Look::new(false, Color::rgb(0, 90, 200), scale), Rc::new(texts("ar")), &mut Boxes);
            recent.set_size(size);
            recent.key(Key::End);
            recent.set_picture(&entries(24, Kind::Image)[23], &Image { pixels: vec![0xFF10_2030; 5000], width: 100, height: 50 });
            recent.draw(&mut vec![0; (size.0 * size.1) as usize], &mut IconCache::default(), &mut Boxes);
        }
    }

    #[test]
    fn pictures_are_asked_for_from_the_top() {
        let mut recent = recent(2);
        let mut all = entries(2, Kind::Image);
        all.push(Arc::new(entry("a.mp4", Kind::Video, 500)));
        recent.set_entries(&all, &dates());
        assert_eq!(recent.wanted().iter().map(|e| &*e.file_name).collect::<Vec<_>>(), ["0.png", "1.png"]);
        let picture = Image { pixels: vec![0xFF10_2030; 5000], width: 100, height: 50 };
        assert!(recent.set_picture(&all[0], &picture) && !recent.set_picture(&entry("other", Kind::Image, 0), &picture));
        assert_eq!(recent.wanted().len(), 1);
        assert_eq!(recent.pictures.values().next().map(|p| (p.width, p.height)), Some((64, 44)));
    }
}
