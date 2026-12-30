//! The tools with their shortcuts. Where the buttons of a preview are is in `buttons.rs`.

use crate::look::{describe, empty, glyph, label, own_icon, show_dragged, soon, stop_with_escape, tip, to_middle, turn};
use crate::menus::{self, Line};
use crate::page::At;
use crate::window::{mark, with, Window};
use crate::{buttons, glyphs};
use gtk4::prelude::*;
use gtk4::{gdk, glib};
use oddsnap_core::tools::icon_of;
use oddsnap_languages::Texts;
use oddsnap_pages::{drag_scroll, drop_place, words, List, ToolRow, Values};
use std::cell::Cell;
use std::rc::Rc;

/// What a list shows, and the widgets for it.
pub struct Shown {
    /// The same text makes the same widgets, so the old ones can stay.
    key: String,
    tools: Vec<Tool>,
    pub buttons: Vec<(usize, gtk4::Button)>,
}

struct Tool {
    id: &'static str,
    row: gtk4::ListBoxRow,
    title: gtk4::Label,
    keys: gtk4::Button,
    switch: Option<gtk4::Switch>,
    more: gtk4::Button,
}

/// What is dragged between the lists. Other programs cannot take it.
#[derive(Clone, Copy, glib::Boxed)]
#[boxed_type(name = "OddSnapDraggedTool")]
struct Dragged(&'static str);

fn spoken(texts: &Texts, what: &str, of: &str) -> String {
    format!("{}: {of}", texts.translate(what))
}

/// Scrolls a page while a tool is dragged close to its edge.
pub fn scroll_while_dragging(page: &gtk4::ScrolledWindow) {
    let pointer = gtk4::DropControllerMotion::new();
    pointer.connect_motion(|_, _, y| with(|window| window.dragged_at.set(Some(y))));
    pointer.connect_leave(|_| with(|window| window.dragged_at.set(None)));
    page.add_controller(pointer);
}

impl Window {
    /// Makes the list again only when something is in another place, so the keyboard stays where it is.
    pub fn fill_list(&self, at: At, place: &gtk4::Box, list: List) {
        let texts = self.texts();
        let rows = self.values().tool_rows(list);
        let is_tools = !matches!(list, List::PreviewButtons | List::UnusedButtons);
        let key = if is_tools {
            rows.iter().map(|row| row.tool.id).collect::<Vec<_>>().join(" ")
        } else {
            buttons::key(&self.values(), self.picked.get())
        };
        let old = self.lists.borrow().get(&at).cloned().filter(|shown| shown.key == key);
        let shown = old.unwrap_or_else(|| {
            empty(place);
            let made = Rc::new(match list {
                List::PreviewButtons => Shown { key, tools: Vec::new(), buttons: self.make_preview(place, &texts) },
                List::UnusedButtons => Shown { key, tools: Vec::new(), buttons: self.make_unused(place, &texts) },
                _ => Shown { key, tools: self.make_tools(place, &rows, list, &texts), buttons: Vec::new() },
            });
            self.lists.borrow_mut().insert(at, made.clone());
            made
        });
        for (row, tool) in rows.iter().zip(&shown.tools) {
            if let (Some(on), Some(switch)) = (row.on, &tool.switch) {
                turn(switch, on);
                if on {
                    tool.title.remove_css_class("dim-label");
                } else {
                    tool.title.add_css_class("dim-label");
                }
            }
            self.show_shortcut(&tool.keys, tool.id, &texts);
        }
    }

    fn make_tools(&self, place: &gtk4::Box, rows: &[ToolRow], list: List, texts: &Texts) -> Vec<Tool> {
        let all = gtk4::ListBox::builder().selection_mode(gtk4::SelectionMode::None).build();
        all.add_css_class("boxed-list");
        let tools: Vec<_> = rows.iter().map(|row| self.make_tool(row, list, texts)).collect();
        for tool in &tools {
            all.append(&tool.row);
        }
        if list != List::OtherShortcuts {
            take_tools(&all, list == List::ToolbarTools);
        }
        place.append(&all);
        tools
    }

    fn make_tool(&self, of: &ToolRow, list: List, texts: &Texts) -> Tool {
        let (id, name, scale) = (of.tool.id, texts.translate(of.tool.label), self.scale());
        let line = gtk4::Box::builder().spacing(scale.of(12)).height_request(scale.of(44)).build();
        for set in [gtk4::Box::set_margin_start, gtk4::Box::set_margin_end] {
            set(&line, scale.of(12));
        }
        for set in [gtk4::Box::set_margin_top, gtk4::Box::set_margin_bottom] {
            set(&line, scale.of(4));
        }
        let row = gtk4::ListBoxRow::builder().activatable(false).focusable(false).child(&line).build();
        // Select always is the first on the toolbar.
        let can_move = list != List::OtherShortcuts && id != "select";
        if list != List::OtherShortcuts {
            let grip = glyph(glyphs::GRIP, scale.of(16));
            grip.set_opacity(if can_move { 0.5 } else { 0.0 });
            if can_move {
                tip(&grip, &texts.translate(words::DRAG));
            }
            line.append(&grip);
        }
        line.append(&own_icon(icon_of(id), scale.of(20)));
        let title = label(&name, &[]);
        title.set_hexpand(true);
        line.append(&title);

        let keys = gtk4::Button::builder().valign(gtk4::Align::Center).width_request(scale.of(120)).build();
        keys.set_direction(gtk4::TextDirection::Ltr);
        describe(&keys, &spoken(texts, words::SHORTCUTS, &name), "");
        self.listen_for_shortcut(&keys, id);
        line.append(&keys);

        let switch = of.on.map(|_| {
            let switch = gtk4::Switch::builder().valign(gtk4::Align::Center).build();
            tip(&switch, &texts.translate(words::ENABLE_TOOL));
            describe(&switch, &spoken(texts, words::ENABLE_TOOL, &name), "");
            switch.connect_active_notify(move |switch| {
                let on = switch.is_active();
                with(|window| window.turn_tool(id, on));
            });
            line.append(&switch);
            switch
        });

        let more = gtk4::Button::builder().valign(gtk4::Align::Center).child(&glyph(glyphs::MORE, scale.of(16))).build();
        more.add_css_class("flat");
        tip(&more, &texts.translate(words::MORE_OPTIONS));
        describe(&more, &spoken(texts, words::MORE_OPTIONS, &name), "");
        more.connect_clicked(move |more| with(|window| menus::show(window.tool_menu(id, list), &window.window, more, None)));
        line.append(&more);
        let asked = row.downgrade();
        menus::when_asked(&row, move |at| {
            if let Some(row) = asked.upgrade() {
                with(|window| menus::show(window.tool_menu(id, list), &window.window, &row, at));
            }
        });
        if list != List::OtherShortcuts {
            move_with_keys(&row, id);
        }
        if can_move {
            drag_from(&row, id);
        }
        Tool { id, row, title, keys, switch, more }
    }

    fn tool_menu(&self, id: &'static str, list: List) -> Vec<Line> {
        let texts = self.texts();
        let text = |text: &str| texts.translate(text).into_owned();
        let mut lines = Vec::new();
        if list != List::OtherShortcuts {
            let (toolbar, more) = self.values().toolbar();
            let all = if list == List::ToolbarTools { toolbar } else { more };
            let n = all.iter().position(|other| *other == id).unwrap_or(0);
            let (first, is_free) = (usize::from(list == List::ToolbarTools), id != "select");
            lines.push(Line::new(text(words::MOVE_UP), is_free && n > first, move || with(|window| window.move_tool(id, -1))).with_keys("<Alt>Up"));
            lines.push(Line::new(text(words::MOVE_DOWN), is_free && n + 1 < all.len(), move || with(|window| window.move_tool(id, 1))).with_keys("<Alt>Down"));
            let (label, pin) = if list == List::ToolbarTools { (words::MOVE_TO_MORE, false) } else { (words::PIN, true) };
            lines.push(Line::new(text(label), is_free, move || {
                with(|window| {
                    window.move_with(id, |values| {
                        values.pin_tool(id, pin);
                        true
                    });
                });
            }));
            lines.push(Line::Gap);
        }
        let has_keys = self.values().shortcut(id).1 != 0;
        let change = if has_keys { words::CHANGE_SHORTCUT } else { words::ADD_SHORTCUT };
        lines.push(Line::new(text(change), true, move || {
            // The menu gives the keyboard back when it is gone, and that would stop it again.
            soon(move || {
                with(|window| {
                    if let Some(keys) = window.tool(id, |tool| tool.keys.clone()) {
                        keys.grab_focus();
                        window.hear(id, &keys);
                    }
                });
            });
        }));
        lines.push(Line::new(text(words::CLEAR_SHORTCUT), has_keys, move || {
            with(|window| window.clear_shortcut(id));
        }));
        lines
    }

    fn turn_tool(&self, id: &str, on: bool) {
        if self.is_filling() || self.values().tool_is_on(id) == on {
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

    /// Up is -1. Select stays the first, and so nothing comes before it.
    fn move_tool(&self, id: &'static str, by: isize) {
        let is_blocked = id == "select" || by < 0 && self.values().toolbar().0.get(1) == Some(&id);
        if !is_blocked {
            self.move_with(id, |values| values.move_tool(id, by));
        }
    }

    /// The keyboard stays on the tool that moved.
    fn move_with(&self, id: &'static str, edit: impl FnOnce(&mut Values) -> bool) {
        self.change(edit);
        // At once, or the next key would go nowhere: the row that had the keyboard is gone.
        self.tool(id, |tool| tool.more.grab_focus());
        // And once more after a menu, which gives the keyboard back to its own row when it is gone.
        soon(move || {
            with(|window| {
                window.tool(id, |tool| tool.more.grab_focus());
            });
        });
    }

    /// A tool in one of the lists of the page that is open.
    fn tool<T>(&self, id: &str, run: impl FnOnce(&Tool) -> T) -> Option<T> {
        let lists: Vec<_> = self.lists.borrow().iter().filter(|((p, ..), _)| *p == self.page.get()).map(|(_, list)| list.clone()).collect();
        lists.iter().flat_map(|list| &list.tools).find(|tool| tool.id == id).map(run)
    }

    pub fn show_tool(&self, id: &str) {
        let Some(page) = self.page(self.page.get()) else { return };
        self.tool(id, |tool| {
            tool.keys.grab_focus();
            to_middle(&page.whole, &tool.row);
            mark(tool.row.upcast_ref());
        });
    }
}

fn move_with_keys(row: &gtk4::ListBoxRow, id: &'static str) {
    let keys = gtk4::EventControllerKey::new();
    // Before the list itself, for which these keys go to another row.
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    keys.connect_key_pressed(move |_, key, _, state| {
        let by = match key {
            gdk::Key::Up => -1,
            gdk::Key::Down => 1,
            _ => return glib::Propagation::Proceed,
        };
        let mut is_mine = state.contains(gdk::ModifierType::ALT_MASK);
        with(|window| {
            // These keys can be the new shortcut.
            is_mine &= window.hearing.borrow().is_none();
            if is_mine {
                window.move_tool(id, by);
            }
        });
        if is_mine { glib::Propagation::Stop } else { glib::Propagation::Proceed }
    });
    row.add_controller(keys);
}

fn drag_from(row: &gtk4::ListBoxRow, id: &'static str) {
    let drag = gtk4::DragSource::builder().actions(gdk::DragAction::MOVE).build();
    let (from, is_over) = (Rc::new(Cell::new((0.0, 0.0))), Rc::new(Cell::new(true)));
    let pressed = from.clone();
    drag.connect_prepare(move |_, x, y| {
        pressed.set((x, y));
        Some(gdk::ContentProvider::for_value(&Dragged(id).to_value()))
    });
    let ends = is_over.clone();
    drag.connect_drag_begin(move |source, drag| {
        let (x, y) = from.get();
        show_dragged(source, drag, (x as i32, y as i32));
        if let Some(row) = source.widget() {
            row.set_opacity(0.4);
        }
        // Until it is let go.
        is_over.set(false);
        let (last, is_over) = (Cell::new(std::time::Instant::now()), is_over.clone());
        glib::timeout_add_local(std::time::Duration::from_millis(16), move || {
            let seconds = last.replace(std::time::Instant::now()).elapsed().as_secs_f64();
            with(|window| {
                if let (Some(y), Some(page)) = (window.dragged_at.get(), window.page(window.page.get())) {
                    let way = page.whole.vadjustment();
                    way.set_value(way.value() + drag_scroll(y, way.page_size()) * seconds);
                }
            });
            if is_over.get() { glib::ControlFlow::Break } else { glib::ControlFlow::Continue }
        });
    });
    drag.connect_drag_end(move |drag, _, _| {
        ends.set(true);
        with(|window| window.dragged_at.set(None));
        if let Some(row) = drag.widget() {
            row.set_opacity(1.0);
        }
    });
    stop_with_escape(&drag);
    row.add_controller(drag);
}

fn rows_of(list: &gtk4::ListBox) -> Vec<gtk4::ListBoxRow> {
    (0..).map_while(|n| list.row_at_index(n)).collect()
}

/// Shows where a tool would go, or nothing.
fn show_place(list: &gtk4::ListBox, y: Option<f64>) {
    let rows = rows_of(list);
    let place = y.map(|y| place_of(&rows, None, y));
    for (n, row) in rows.iter().enumerate() {
        let is_last = place == Some(rows.len()) && n + 1 == rows.len();
        for (class, is_here) in [("oddsnap-tool-above", place == Some(n)), ("oddsnap-tool-below", is_last)] {
            if is_here {
                row.add_css_class(class);
            } else {
                row.remove_css_class(class);
            }
        }
    }
}

/// Its place among the others: `skipped` is the one that is dragged.
fn place_of(rows: &[gtk4::ListBoxRow], skipped: Option<usize>, y: f64) -> usize {
    let others = rows.iter().enumerate().filter(|(n, _)| Some(*n) != skipped);
    drop_place(others.map(|(_, row)| (row.allocation().y().into(), row.height().into())), y)
}

fn take_tools(list: &gtk4::ListBox, on_toolbar: bool) {
    let drop = gtk4::DropTarget::new(Dragged::static_type(), gdk::DragAction::MOVE);
    let of = |drop: &gtk4::DropTarget| drop.widget().and_downcast::<gtk4::ListBox>();
    drop.connect_motion(move |drop, _, y| {
        if let Some(list) = of(drop) {
            show_place(&list, Some(y));
        }
        gdk::DragAction::MOVE
    });
    drop.connect_leave(move |drop| {
        if let Some(list) = of(drop) {
            show_place(&list, None);
        }
    });
    drop.connect_drop(move |drop, what, _, y| {
        let (Some(list), Ok(Dragged(id))) = (of(drop), what.get::<Dragged>()) else { return false };
        show_place(&list, None);
        let rows = rows_of(&list);
        with(|window| {
            let (toolbar, more) = window.values().toolbar();
            let all = if on_toolbar { toolbar } else { more };
            let at = place_of(&rows, all.iter().position(|other| *other == id), y);
            // The row has to stay until GTK is done with the drag.
            soon(move || {
                with(|window| {
                    window.move_with(id, |values| {
                        values.place_tool(id, on_toolbar, at);
                        true
                    });
                });
            });
        });
        true
    });
    list.add_controller(drop);
}
