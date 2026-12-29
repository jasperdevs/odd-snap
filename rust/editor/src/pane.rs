//! What is inside of a window, so that one native window works for the editor and for everything it asks.

use crate::board::{Cursor, Mouse};
use crate::editor::{Ask, Change, Editor};
use crate::form::{Event, Form, Step};
use crate::menu::Menu;
use oddsnap_core::canvas::Canvas;
use oddsnap_core::geometry::Rect;
use oddsnap_core::look::Look;
use oddsnap_core::readable::{name_and_key, Readable, Role};
use oddsnap_drawing::Modifiers;

/// What only the window can do. `A` is what the one who opened it answers.
#[derive(Clone, Debug, PartialEq)]
pub enum Want<A> {
    CopyText(String),
    /// Give the text of the clipboard to `text`.
    PasteText,
    /// Show it and call `menu_chosen`.
    Menu(Menu),
    Own(A),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reaction<A> {
    /// The part of the window that looks different.
    pub redraw: Rect,
    pub want: Option<Want<A>>,
    /// After a key that was used, its letter is not typed.
    pub taken: bool,
}

impl<A> Default for Reaction<A> {
    fn default() -> Self {
        Self { redraw: Rect::EMPTY, want: None, taken: false }
    }
}

impl<A> Reaction<A> {
    pub fn redraw(area: Rect) -> Self {
        Self { redraw: area, ..Self::default() }
    }

    pub fn own(answer: A) -> Self {
        Self { want: Some(Want::Own(answer)), taken: true, ..Self::default() }
    }
}

/// Everything is in pixels of the inside of the window. Times are in milliseconds.
pub trait Pane {
    type Ask;

    /// In English.
    fn title(&self) -> &'static str;
    /// Also in captures by those who want OddSnap to be left out, because it is a window like that of any other app.
    fn is_always_seen(&self) -> bool {
        false
    }
    /// The smallest that the inside may be. None for a window that always has the same size.
    fn smallest(&self) -> Option<(i32, i32)>;
    /// How large the inside is when it opens.
    fn opening_size(&self) -> (i32, i32);
    fn resize(&mut self, width: i32, height: i32) -> Reaction<Self::Ask>;
    /// The colors of the system changed, or the window is on another monitor.
    fn set_look(&mut self, look: Look, has_contrast: bool) -> Reaction<Self::Ask>;
    /// `to` is the whole window. Only what is in `clip` changes.
    fn draw(&mut self, to: &mut [u32], clip: Rect);
    fn mouse(&mut self, mouse: Mouse) -> Reaction<Self::Ask>;
    fn key(&mut self, code: u32, held: Modifiers, now: u64) -> Reaction<Self::Ask>;
    fn key_up(&mut self, _code: u32) -> Reaction<Self::Ask> {
        Reaction::default()
    }
    /// Whether the user works in this window now.
    fn focused(&mut self, _is_focused: bool) -> Reaction<Self::Ask> {
        Reaction::default()
    }
    /// What is in it, for a screen reader.
    fn readable(&self) -> Vec<Readable>;
    fn text(&mut self, text: &str) -> Reaction<Self::Ask>;
    /// Letters that are still being put together.
    fn compose(&mut self, text: &str, caret: usize) -> Reaction<Self::Ask>;
    fn menu_chosen(&mut self, _id: &str) -> Reaction<Self::Ask> {
        Reaction::default()
    }
    fn tick(&mut self, now: u64) -> Reaction<Self::Ask>;
    fn next_tick(&self) -> Option<u64>;
    /// None hides it, because something is drawn in its place.
    fn cursor(&self) -> Option<Cursor>;
    /// Where the system shows the letters it offers. None when nothing is typed.
    fn caret_area(&self) -> Option<Rect>;
    /// The user wants to close the window.
    fn close(&mut self) -> Reaction<Self::Ask>;
}

impl From<Change> for Reaction<Ask> {
    fn from(change: Change) -> Self {
        let want = change.ask.map(|ask| match ask {
            Ask::CopyText(text) => Want::CopyText(text),
            Ask::PasteText => Want::PasteText,
            Ask::Menu(menu) => Want::Menu(menu),
            own => Want::Own(own),
        });
        Self { redraw: change.redraw, want, taken: change.taken }
    }
}

impl Pane for Editor {
    type Ask = Ask;

    fn is_always_seen(&self) -> bool {
        true
    }

    fn title(&self) -> &'static str {
        Editor::title()
    }

    fn smallest(&self) -> Option<(i32, i32)> {
        Some(Editor::smallest(self))
    }

    fn opening_size(&self) -> (i32, i32) {
        self.size()
    }

    fn resize(&mut self, width: i32, height: i32) -> Reaction<Ask> {
        Editor::resize(self, width, height).into()
    }

    fn set_look(&mut self, look: Look, has_contrast: bool) -> Reaction<Ask> {
        Editor::set_look(self, look, has_contrast).into()
    }

    fn draw(&mut self, to: &mut [u32], clip: Rect) {
        Editor::draw(self, to, clip);
    }

    fn mouse(&mut self, mouse: Mouse) -> Reaction<Ask> {
        Editor::mouse(self, mouse).into()
    }

    fn key(&mut self, code: u32, held: Modifiers, now: u64) -> Reaction<Ask> {
        Editor::key(self, code, held, now).into()
    }

    fn key_up(&mut self, code: u32) -> Reaction<Ask> {
        Editor::key_up(self, code);
        Reaction::default()
    }

    fn focused(&mut self, is_focused: bool) -> Reaction<Ask> {
        Editor::set_focused(self, is_focused).into()
    }

    fn readable(&self) -> Vec<Readable> {
        let focused = self.focused_place();
        let one = |(name, place, is_on, is_enabled): (String, Rect, bool, bool)| {
            let (name, shortcut) = name_and_key(&name);
            Readable { shortcut: shortcut.to_owned(), is_on, has_focus: focused == Some(place), is_off: !is_enabled, ..Readable::new(Role::Button, name, "", place) }
        };
        Editor::readable(self).into_iter().map(one).collect()
    }

    fn text(&mut self, text: &str) -> Reaction<Ask> {
        Editor::text(self, text).into()
    }

    fn compose(&mut self, text: &str, caret: usize) -> Reaction<Ask> {
        Editor::compose(self, text, caret).into()
    }

    fn menu_chosen(&mut self, id: &str) -> Reaction<Ask> {
        Editor::menu_chosen(self, id).into()
    }

    fn tick(&mut self, now: u64) -> Reaction<Ask> {
        Editor::tick(self, now).into()
    }

    fn next_tick(&self) -> Option<u64> {
        Editor::next_tick(self)
    }

    fn cursor(&self) -> Option<Cursor> {
        Some(Editor::cursor(self))
    }

    fn caret_area(&self) -> Option<Rect> {
        self.board().caret_area()
    }

    fn close(&mut self) -> Reaction<Ask> {
        Editor::close(self).into()
    }
}

/// A window that is made of a [`Form`], maybe with something of its own beside it.
pub trait Dialog {
    type Ask;

    fn form(&self) -> &Form;
    fn form_mut(&mut self) -> &mut Form;
    fn title(&self) -> &'static str;
    fn smallest(&self) -> Option<(i32, i32)> {
        None
    }
    fn opening_size(&self) -> (i32, i32);
    /// Places everything again.
    fn layout(&mut self, size: (i32, i32));
    /// The look changed. What is made for one size has to be made again.
    fn look_changed(&mut self) {}
    fn happened(&mut self, event: Event) -> Reaction<Self::Ask>;
    /// What is under the form.
    fn paint(&mut self, to: &mut [u32], clip: Rect) {
        let (form, back) = (self.form(), self.form().skin.back());
        Canvas::new(to, form.all().w, form.all().h, clip).fill(clip, back);
    }
    /// Before the form gets it.
    fn mouse_first(&mut self, _mouse: Mouse) -> Option<Reaction<Self::Ask>> {
        None
    }
    fn key_first(&mut self, _code: u32, _held: Modifiers) -> Option<Reaction<Self::Ask>> {
        None
    }
    fn own_key_up(&mut self, _code: u32) -> Reaction<Self::Ask> {
        Reaction::default()
    }
    fn own_menu_chosen(&mut self, _id: &str) -> Reaction<Self::Ask> {
        Reaction::default()
    }
    fn own_tick(&mut self, _now: u64) -> Rect {
        Rect::EMPTY
    }
    fn own_next_tick(&self) -> Option<u64> {
        None
    }
    fn own_cursor(&self) -> Option<Option<Cursor>> {
        None
    }
    fn closed(&mut self) -> Reaction<Self::Ask>;
}

fn after<D: Dialog>(dialog: &mut D, step: Step) -> Reaction<D::Ask> {
    let mut reaction = match step.event {
        Some(Event::Copy(text)) => {
            // It may have been cut.
            let reaction = dialog.happened(Event::Changed(("", 0)));
            Reaction { want: Some(Want::CopyText(text)), ..reaction }
        }
        Some(Event::TextMenu(menu)) => Reaction { want: Some(Want::Menu(menu)), ..Reaction::default() },
        Some(Event::Paste) => Reaction { want: Some(Want::PasteText), ..Reaction::default() },
        Some(event) => dialog.happened(event),
        None => Reaction::default(),
    };
    reaction.redraw = reaction.redraw.union(step.redraw).intersect(dialog.form().all());
    reaction.taken |= step.taken;
    reaction
}

impl<D: Dialog> Pane for D {
    type Ask = D::Ask;

    fn title(&self) -> &'static str {
        Dialog::title(self)
    }

    fn smallest(&self) -> Option<(i32, i32)> {
        Dialog::smallest(self)
    }

    fn opening_size(&self) -> (i32, i32) {
        Dialog::opening_size(self)
    }

    fn resize(&mut self, width: i32, height: i32) -> Reaction<D::Ask> {
        self.layout((width.max(1), height.max(1)));
        Reaction::redraw(self.form().all())
    }

    fn set_look(&mut self, look: Look, has_contrast: bool) -> Reaction<D::Ask> {
        let form = self.form_mut();
        (form.skin.look, form.skin.has_contrast) = (look, has_contrast);
        self.look_changed();
        let size = self.form().all();
        self.layout((size.w, size.h));
        Reaction::redraw(size)
    }

    fn draw(&mut self, to: &mut [u32], clip: Rect) {
        let clip = clip.intersect(self.form().all());
        if clip.is_empty() {
            return;
        }
        self.paint(to, clip);
        self.form_mut().draw(to, clip);
        self.form().draw_tip(to, clip);
    }

    fn mouse(&mut self, mouse: Mouse) -> Reaction<D::Ask> {
        if let Some(reaction) = self.mouse_first(mouse) {
            return reaction;
        }
        let step = self.form_mut().mouse(mouse).unwrap_or_default();
        after(self, step)
    }

    fn key(&mut self, code: u32, held: Modifiers, now: u64) -> Reaction<D::Ask> {
        if let Some(reaction) = self.key_first(code, held) {
            return reaction;
        }
        let step = self.form_mut().key(code, held, now);
        after(self, step)
    }

    fn key_up(&mut self, code: u32) -> Reaction<D::Ask> {
        self.own_key_up(code)
    }

    fn readable(&self) -> Vec<Readable> {
        self.form().readable()
    }

    fn text(&mut self, text: &str) -> Reaction<D::Ask> {
        let step = self.form_mut().text(text);
        after(self, step)
    }

    fn compose(&mut self, text: &str, caret: usize) -> Reaction<D::Ask> {
        let step = self.form_mut().compose(text, caret);
        after(self, step)
    }

    fn menu_chosen(&mut self, id: &str) -> Reaction<D::Ask> {
        match self.form_mut().menu_chosen(id) {
            Some(step) => after(self, step),
            None => self.own_menu_chosen(id),
        }
    }

    fn tick(&mut self, now: u64) -> Reaction<D::Ask> {
        let own = self.own_tick(now);
        Reaction::redraw(self.form_mut().tick(now).union(own))
    }

    fn next_tick(&self) -> Option<u64> {
        self.form().next_tick().into_iter().chain(self.own_next_tick()).min()
    }

    fn cursor(&self) -> Option<Cursor> {
        self.own_cursor().unwrap_or_else(|| Some(self.form().cursor()))
    }

    fn caret_area(&self) -> Option<Rect> {
        self.form().caret_area()
    }

    fn close(&mut self) -> Reaction<D::Ask> {
        self.closed()
    }
}
