//! The tools with their shortcuts, and where the buttons of a preview are.

use crate::controls::{set_on, switch};
use crate::look::{announce, say, set_title, Ink, Look};
use crate::cards::Said;
use crate::order::{drop_tool, nearest, PREVIEW};
use crate::places::{grid, Area, SIDE};
use crate::symbols;
use crate::views::{as_view, on_act, on_use, put, size_of, DragButton, List as Table, Room, Rows};
use crate::window::{with, Window};
use objc2::rc::Retained;
use objc2_app_kit::*;
use objc2_foundation::{NSPoint, NSString};
use oddsnap_core::geometry::menu_top;
use oddsnap_core::key_names::{self, HERE};
use oddsnap_core::preview_buttons::{Button, Slot};
use oddsnap_languages::Texts;
use oddsnap_pages::{words, List, ToolRow, BUTTONS, DRAG_HERE, DROP_HERE, SPOTS};
use std::cell::RefCell;
use std::rc::Rc;

struct ToolView {
    id: &'static str,
    title: Retained<NSTextField>,
    room: Retained<Room>,
    keys: Retained<NSButton>,
    on: Option<Retained<NSSwitch>>,
    more: Retained<NSButton>,
}

/// Everything but Select can have another place.
fn can_move(id: &str, list: List) -> bool {
    list != List::OtherShortcuts && id != "select"
}

/// The rows of the tools, for the list that shows them.
struct Tools {
    look: Look,
    list: List,
    views: RefCell<Vec<ToolView>>,
}

impl Rows for Tools {
    fn count(&self) -> usize {
        self.views.borrow().len()
    }

    fn height(&self, _: usize) -> f64 {
        40.0 * self.look.scale
    }

    fn view(&self, n: usize) -> Retained<NSView> {
        as_view(&*self.views.borrow()[n].room)
    }

    fn can_choose(&self, _: usize) -> bool {
        false
    }

    fn fill_menu(&self, menu: &NSMenu, n: usize) {
        let Some(id) = self.views.borrow().get(n).map(|view| view.id) else { return };
        with(|window| window.fill_tool_menu(menu, id, self.list));
    }

    fn dragged(&self, n: usize) -> Option<String> {
        let id = self.views.borrow().get(n)?.id;
        can_move(id, self.list).then(|| id.to_owned())
    }

    fn takes(&self, id: &str, before: usize) -> bool {
        let mut takes = false;
        with(|window| takes = drop_tool(&mut window.values().clone(), id, self.list, before));
        takes
    }

    fn dropped(&self, id: &str, before: usize) {
        with(|window| window.change(|values| drop_tool(values, id, self.list, before)));
    }

    fn moved(&self, n: usize, way: isize) -> bool {
        let id = self.views.borrow().get(n).map(|view| view.id).filter(|id| can_move(id, self.list));
        if let Some(id) = id {
            crate::later::later(move || with(|window| window.move_tool(id, |values| values.move_tool(id, way as _))));
        }
        id.is_some()
    }
}

/// What is on the preview now. The same means that the buttons can stay.
#[derive(Default, PartialEq)]
struct Buttons {
    placed: Vec<(usize, Button)>,
    free: Vec<Button>,
    picked: Option<Button>,
}

enum Inside {
    Tools { tools: Rc<Tools>, table: Retained<Table> },
    Buttons { room: Retained<Room>, back: Option<Retained<NSBox>>, shown: RefCell<Option<Buttons>>, views: RefCell<Vec<Retained<NSView>>> },
}

pub struct ListView {
    look: Look,
    pub list: List,
    inside: Inside,
}

/// A name with what it belongs to, for screen readers.
fn spoken(texts: &Texts, what: &str, of: &str) -> String {
    format!("{}: {of}", texts.translate(what))
}

fn label_of(button: Button) -> &'static str {
    BUTTONS.iter().find(|b| b.button == button).map_or("", |b| b.label)
}

fn number_of(button: Button) -> usize {
    BUTTONS.iter().position(|b| b.button == button).unwrap_or(0)
}

fn button_of(id: &str) -> Option<Button> {
    BUTTONS.get(id.strip_prefix("button ")?.parse::<usize>().ok()?).map(|b| b.button)
}

impl ListView {
    pub fn new(look: Look, list: List, parent: &Room) -> Self {
        if !matches!(list, List::PreviewButtons | List::UnusedButtons) {
            let tools = Rc::new(Tools { look, list, views: RefCell::default() });
            let table = Table::new(look.here, tools.clone(), list != List::OtherShortcuts);
            table.setStyle(NSTableViewStyle::Plain);
            table.setGridStyleMask(NSTableViewGridLineStyle::SolidHorizontalGridLineMask);
            table.setGridColor(&NSColor::separatorColor());
            parent.addSubview(&table);
            return Self { look, list, inside: Inside::Tools { tools, table } };
        }
        let room = Room::new(look.here);
        let is_preview = list == List::PreviewButtons;
        let back = is_preview.then(|| {
            let back = NSBox::new(look.here);
            back.setBoxType(NSBoxType::Custom);
            back.setTitlePosition(NSTitlePosition::NoTitle);
            back.setCornerRadius(8.0);
            back.setBorderWidth(1.0);
            back.setBorderColor(&NSColor::separatorColor());
            back.setFillColor(&NSColor::quaternaryLabelColor());
            room.addSubview(&back);
            back
        });
        let scale = look.scale;
        room.take_drops(move |id, at: NSPoint| {
            if let Some(button) = button_of(id) {
                let slot = is_preview.then(|| nearest(at.x / scale, at.y / scale));
                with(|window| window.put_button(button, slot));
            }
        });
        parent.addSubview(&room);
        Self { look, list, inside: Inside::Buttons { room, back, shown: RefCell::new(None), views: RefCell::default() } }
    }

    pub fn is_tools(&self) -> bool {
        matches!(self.inside, Inside::Tools { .. })
    }

    pub fn height(&self, width: f64) -> f64 {
        let scale = self.look.scale;
        match &self.inside {
            Inside::Tools { tools, .. } => tools.count() as f64 * tools.height(0),
            Inside::Buttons { back: Some(_), .. } => f64::from(PREVIEW.1) * scale,
            Inside::Buttons { views, shown, .. } => {
                let shown = shown.borrow();
                let views = views.borrow();
                let has_first = views.len() > shown.as_ref().map_or(0, |shown| shown.free.len());
                let first = if has_first { size_of(&views[0]).1.max(24.0 * scale) + 8.0 } else { 0.0 };
                let count = views.len() - usize::from(has_first);
                (first + grid(count, width, 150.0 * scale, 28.0 * scale, 6.0 * scale, false).1).max(40.0 * scale)
            }
        }
    }

    pub fn place(&self, area: Area) {
        let scale = self.look.scale;
        match &self.inside {
            Inside::Tools { table, .. } => {
                put(table, area);
                table.sizeLastColumnToFit();
            }
            Inside::Buttons { room, back: Some(back), views, shown } => {
                let (w, h) = (f64::from(PREVIEW.0) * scale, f64::from(PREVIEW.1) * scale);
                put(room, Area::new(area.x + ((area.w - w) / 2.0).round(), area.y, w, h));
                put(back, Area::new(0.0, 0.0, w, h));
                let shown = shown.borrow();
                let Some(shown) = &*shown else { return };
                // First the buttons and then the free places, as they were made.
                let free = (0..SPOTS.len()).filter(|n| shown.placed.iter().all(|(used, _)| used != n));
                for (view, n) in views.borrow().iter().zip(shown.placed.iter().map(|(n, _)| *n).chain(free)) {
                    let (x, y) = SPOTS[n].0.place(PREVIEW.0, PREVIEW.1);
                    put(view, Area::new(f64::from(x) * scale, f64::from(y) * scale, 32.0 * scale, 32.0 * scale));
                }
            }
            Inside::Buttons { room, back: None, views, shown } => {
                put(room, area);
                let views = views.borrow();
                let has_first = views.len() > shown.borrow().as_ref().map_or(0, |shown| shown.free.len());
                let mut top = 0.0;
                if has_first {
                    let high = size_of(&views[0]).1;
                    put(&views[0], Area::new(0.0, 0.0, area.w, high));
                    top = high.max(24.0 * scale) + 8.0;
                }
                let rest = &views[usize::from(has_first)..];
                for (view, place) in rest.iter().zip(grid(rest.len(), area.w, 150.0 * scale, 28.0 * scale, 6.0 * scale, self.look.turn).0) {
                    put(view, Area { y: top + place.y, ..place });
                }
            }
        }
    }

    /// The button with the shortcut of a tool.
    pub fn keys_of(&self, id: &str) -> Option<Retained<NSButton>> {
        let Inside::Tools { tools, .. } = &self.inside else { return None };
        let views = tools.views.borrow();
        views.iter().find(|view| view.id == id).map(|view| view.keys.clone())
    }

    fn more_of(&self, id: &str) -> Option<Retained<NSButton>> {
        let Inside::Tools { tools, .. } = &self.inside else { return None };
        let views = tools.views.borrow();
        views.iter().find(|view| view.id == id).map(|view| view.more.clone())
    }

    /// Shows how it is now. True when it can have another height.
    pub fn fill(&self, window: &Window) -> bool {
        let texts = window.texts();
        match &self.inside {
            Inside::Tools { tools, table } => {
                let rows = window.values().tool_rows(self.list);
                let is_same = tools.views.borrow().iter().map(|view| view.id).eq(rows.iter().map(|row| row.tool.id));
                if !is_same {
                    let views = rows.iter().map(|row| tool_view(self.look, row, self.list, &texts)).collect();
                    tools.views.replace(views);
                    table.reloadData();
                }
                for (view, row) in tools.views.borrow().iter().zip(&rows) {
                    if let (Some(control), Some(on)) = (&view.on, row.on) {
                        set_on(control, on);
                        view.title.setTextColor(Some(&if on { Ink::First } else { Ink::Second }.color()));
                    }
                    window.show_shortcut(&view.keys, view.id);
                    let label = spoken(&texts, words::SHORTCUTS, &texts.translate(row.tool.label));
                    view.keys.setAccessibilityLabel(Some(&NSString::from_str(&format!("{label}, {}", view.keys.title()))));
                }
                !is_same
            }
            Inside::Buttons { room, back, shown, views } => {
                let new = {
                    let values = window.values();
                    let all = || BUTTONS.iter().map(|b| b.button);
                    let at = |slot: Slot| all().find(|button| values.button_place(*button) == Some(slot));
                    Buttons {
                        placed: SPOTS.iter().enumerate().filter_map(|(n, (slot, _))| Some((n, at(*slot)?))).collect(),
                        free: all().filter(|button| values.button_place(*button).is_none()).collect(),
                        picked: window.picked.get(),
                    }
                };
                if shown.borrow().as_ref() == Some(&new) {
                    return false;
                }
                for view in views.take() {
                    view.removeFromSuperview();
                }
                let made = if back.is_some() { preview(self.look, &new, &texts) } else { unused(self.look, &new, &texts) };
                for view in &made {
                    room.addSubview(view);
                }
                views.replace(made);
                shown.replace(Some(new));
                true
            }
        }
    }
}

fn tool_view(look: Look, row: &ToolRow, list: List, texts: &Texts) -> ToolView {
    let (id, label) = (row.tool.id, texts.translate(row.tool.label));
    let room = Room::new(look.here);
    let icon = look.image(look.symbol(symbols::of_id(id), 15.0).as_deref());
    let title = look.line(&label, 13.0, false, Ink::First);
    if can_move(id, list) {
        let hint = NSString::from_str(&texts.translate(words::DRAG));
        icon.setToolTip(Some(&hint));
        title.setToolTip(Some(&hint));
    }
    let keys = look.button("");
    on_act(&keys, move || with(|window| window.hear(id)));
    let on = row.on.map(|_| {
        let on = switch(look);
        on.setAccessibilityLabel(Some(&NSString::from_str(&spoken(texts, words::ENABLE_TOOL, &label))));
        on_use(&on, move |on| with(|window| window.turn_tool(id, on.state() == NSControlStateValueOn)));
        on
    });
    let more = look.icon_button("ellipsis.circle", 14.0, &texts.translate(words::MORE_OPTIONS));
    more.setAccessibilityLabel(Some(&NSString::from_str(&spoken(texts, words::MORE_OPTIONS, &label))));
    more.setAccessibilityRole(Some(&NSString::from_str("AXMenuButton")));
    on_use(&more, move |more| {
        let menu = look.menu();
        with(|window| window.fill_tool_menu(&menu, id, list));
        open_below(&menu, more);
    });
    for view in [&**icon as &NSView, &title, &keys, &more].into_iter().chain(on.iter().map(|on| &***on as &NSView)) {
        room.addSubview(view);
    }
    {
        let (title, keys, on, more) = (title.clone(), keys.clone(), on.clone(), more.clone());
        room.set_place(move |size| {
            let (scale, side) = (look.scale, SIDE * look.scale);
            let at = |view: &NSView, x: f64, w: f64, h: f64| put(view, Area::new(x, ((size.height - h) / 2.0).round(), w, h).turned(look.turn, size.width));
            at(&icon, side, 20.0 * scale, 20.0 * scale);
            let (w, h) = size_of(&more);
            let mut end = size.width - side - w;
            at(&more, end, w, h);
            // The switches are under each other, also where one has none.
            end -= 40.0 * scale;
            if let Some(on) = &on {
                let (w, h) = size_of(on);
                at(on, end + 32.0 * scale - w, w, h);
            }
            let (w, h) = size_of(&keys);
            let w = w.max(110.0 * scale);
            end -= w + 4.0 * scale;
            at(&keys, end, w, h);
            let start = side + 30.0 * scale;
            at(&title, start, (end - start - 8.0 * scale).max(1.0), size_of(&title).1);
        });
    }
    ToolView { id, title, room, keys, on, more }
}

/// Right under a button, and higher where the screen ends.
pub fn open_below(menu: &NSMenu, button: &NSView) {
    let bounds = button.bounds();
    let below = if button.isFlipped() { bounds.size.height + 4.0 } else { -4.0 };
    let mut place = NSPoint::new(0.0, below);
    if let Some(window) = button.window() {
        if let Some(screen) = window.screen().map(|screen| screen.frame()) {
            let top = window.convertPointToScreen(button.convertPoint_toView(place, None)).y;
            let higher = menu_top(top, menu.size().height, (screen.origin.y, screen.origin.y + screen.size.height)) - top;
            place.y += if button.isFlipped() { -higher } else { higher };
        }
    }
    menu.popUpMenuPositioningItem_atLocation_inView(None, place, Some(button));
}

fn drag_button(look: Look, button: Button, is_picked: bool, said: &Said) -> Retained<NSButton> {
    let made: Retained<NSButton> = Retained::into_super(DragButton::new(look.here, &format!("button {}", number_of(button))));
    look.fit(&made);
    made.setButtonType(NSButtonType::MomentaryPushIn);
    made.setBezelStyle(NSBezelStyle::FlexiblePush);
    made.setImage(look.symbol(symbols::of_id(button.icon()), 13.0).as_deref());
    made.setTitle(&NSString::new());
    made.setImagePosition(NSCellImagePosition::ImageOnly);
    if is_picked {
        made.setBezelColor(Some(&NSColor::controlAccentColor()));
    }
    say(&made, said);
    on_act(&made, move || with(|window| window.pick(button)));
    made
}

/// What a screen reader says about a button.
fn help(button: Button, picked: Option<Button>, texts: &Texts) -> String {
    if picked == Some(button) { selected(button, texts) } else { texts.translate(words::CHOOSE_SPOT).into_owned() }
}

fn selected(button: Button, texts: &Texts) -> String {
    texts.format(words::SELECTED, &[(&*texts.translate(label_of(button))).into()])
}

fn preview(look: Look, shown: &Buttons, texts: &Texts) -> Vec<Retained<NSView>> {
    let mut views: Vec<Retained<NSView>> = Vec::new();
    for (_, button) in &shown.placed {
        let label = texts.format(words::BUTTON, &[(&*texts.translate(label_of(*button))).into()]);
        let said = Said { tip: label.clone(), name: label, help: help(*button, shown.picked, texts) };
        views.push(as_view(&*drag_button(look, *button, shown.picked == Some(*button), &said)));
    }
    if shown.picked.is_some() {
        for (n, (slot, place)) in SPOTS.iter().enumerate() {
            if shown.placed.iter().any(|(used, _)| *used == n) {
                continue;
            }
            let label = texts.format(words::SPOT, &[(&*texts.translate(place)).into()]);
            let spot = look.icon_button("plus", 11.0, &label);
            spot.setBordered(true);
            spot.setBezelStyle(NSBezelStyle::FlexiblePush);
            on_act(&spot, || with(|window| window.put_picked(Some(*slot))));
            views.push(as_view(&*spot));
        }
    }
    views
}

fn unused(look: Look, shown: &Buttons, texts: &Texts) -> Vec<Retained<NSView>> {
    let mut views: Vec<Retained<NSView>> = Vec::new();
    if shown.picked.is_some_and(|picked| !shown.free.contains(&picked)) {
        let off = look.button(&texts.translate(DROP_HERE));
        on_act(&off, || with(|window| window.put_picked(None)));
        views.push(as_view(&*off));
    } else if shown.free.is_empty() {
        views.push(as_view(&*look.label(&texts.translate(DRAG_HERE), 11.0, false, Ink::Second)));
    }
    for button in &shown.free {
        let label = texts.translate(label_of(*button));
        let name = texts.format(words::NOT_SHOWN, &[(&*label).into()]);
        let said = Said { tip: String::new(), name, help: help(*button, shown.picked, texts) };
        let made = drag_button(look, *button, shown.picked == Some(*button), &said);
        set_title(&made, &label);
        made.setImagePosition(NSCellImagePosition::ImageLeading);
        views.push(as_view(&*made));
    }
    views
}

impl Window {
    pub fn show_shortcut(&self, button: &NSButton, tool: &str) {
        if crate::keys::is_hearing(button) {
            return;
        }
        let (modifiers, key) = self.values().shortcut(tool);
        let text = key_names::shortcut(modifiers, key, HERE).unwrap_or_else(|| self.texts().translate(words::ADD_SHORTCUT).into_owned());
        set_title(button, &text);
    }

    fn fill_tool_menu(&self, menu: &NSMenu, id: &'static str, list: List) {
        let (texts, look) = (self.texts(), self.look.get());
        let rows = self.values().tool_rows(list);
        let Some(n) = rows.iter().position(|row| row.tool.id == id) else { return };
        let add = |title: &str, enabled: bool, run: fn(&Window, &'static str, List)| {
            let item = look.menu_item(&texts.translate(title), None, enabled, move || with(|window| run(window, id, list)));
            menu.addItem(&item);
            item
        };
        // Only says it: the menu is not open when these keys are pressed.
        let with_key = |item: &NSMenuItem, key: &str| {
            item.setKeyEquivalent(&NSString::from_str(key));
            item.setKeyEquivalentModifierMask(NSEventModifierFlags::Option);
        };
        if list != List::OtherShortcuts {
            // Select is always the first on the toolbar.
            let first = usize::from(list == List::ToolbarTools);
            let is_free = can_move(id, list);
            let up = add(words::MOVE_UP, is_free && n > first, |window, id, _| window.move_tool(id, |values| values.move_tool(id, -1)));
            with_key(&up, "\u{f700}");
            let down = add(words::MOVE_DOWN, is_free && n + 1 < rows.len(), |window, id, _| window.move_tool(id, |values| values.move_tool(id, 1)));
            with_key(&down, "\u{f701}");
            add(if list == List::ToolbarTools { words::MOVE_TO_MORE } else { words::PIN }, is_free, |window, id, list| {
                window.move_tool(id, |values| {
                    values.pin_tool(id, list == List::MoreTools);
                    true
                });
            });
            menu.addItem(&NSMenuItem::separatorItem(look.here));
        }
        let has_keys = rows[n].shortcut.1 != 0;
        add(if has_keys { words::CHANGE_SHORTCUT } else { words::ADD_SHORTCUT }, true, |window, id, _| window.hear(id));
        add(words::CLEAR_SHORTCUT, has_keys, |window, id, _| window.clear_shortcut(id));
    }

    pub fn clear_shortcut(&self, tool: &str) {
        self.change(|values| {
            values.set_shortcut(tool, 0, 0);
            true
        });
    }

    fn turn_tool(&self, id: &str, on: bool) {
        if self.values().tool_is_on(id) == on {
            return;
        }
        let mut done = false;
        self.change(|values| {
            done = values.turn_tool(id, on);
            done
        });
        if !done {
            self.start.app.tell(words::TOOL_REQUIRED, words::KEEP_ONE_TOOL);
        }
    }

    /// The keyboard stays on the tool that moved.
    fn move_tool(&self, id: &str, edit: impl FnOnce(&mut oddsnap_pages::Values) -> bool) {
        self.change(edit);
        self.focus_in_lists(|list| list.more_of(id));
    }

    fn focus_in_lists(&self, find: impl Fn(&ListView) -> Option<Retained<NSButton>>) {
        let Some(built) = self.shown_page() else { return };
        let found = built.lists().find_map(find);
        if let Some(button) = found {
            built.sheet.layoutSubtreeIfNeeded();
            self.focus(&button);
        }
    }

    pub fn show_tool(&self, id: &str) {
        let Some(built) = self.shown_page() else { return };
        let found = built.lists().find_map(|list| list.keys_of(id));
        if let Some(keys) = found {
            built.show(&keys);
            self.focus(&keys);
            // SAFETY: this is the main thread.
            if let Some(row) = unsafe { keys.superview() } {
                self.put_mark(&row);
            }
        }
    }

    /// A click on a button picks it, and the next click says where it goes.
    fn pick(&self, button: Button) {
        match self.picked.take() {
            Some(picked) if picked == button => {}
            Some(picked) => {
                let slot = self.values().button_place(button);
                match slot {
                    Some(slot) => return self.put_button(picked, Some(slot)),
                    None => self.picked.set(Some(button)),
                }
            }
            None => self.picked.set(Some(button)),
        }
        self.refresh();
        if let Some(picked) = self.picked.get() {
            announce(&self.window, &selected(picked, &self.texts()));
        }
    }

    /// `None` takes it off the preview.
    fn put_button(&self, button: Button, slot: Option<Slot>) {
        self.picked.set(None);
        self.change(|values| {
            match slot {
                Some(slot) => values.place_button(button, slot),
                None => values.show_button(button, false),
            }
            true
        });
    }

    fn put_picked(&self, slot: Option<Slot>) {
        if let Some(button) = self.picked.get() {
            self.put_button(button, slot);
        }
    }
}
