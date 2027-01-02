//! Drawing on a picture with all tools, and everything that floats over it: colors, the bar for text, fonts, emojis,
//! tips and the lens. It works on a capture that is being made and in the editor. The bar with the tools belongs to
//! whoever has the board.
//!
//! Each call returns what to draw again and what the caller has to do. As in `RegionOverlayForm.Input*.cs`.

use crate::choices::Choices;
use crate::colors::{self, Lines, Shade};
use crate::ink::{body, Icons};
use crate::keys;
use crate::line::{self, Did, Line};
use crate::lists::{self, EmojiPictures};
use crate::menu::{Entry, Menu};
use crate::pictures;
use crate::text_bar::{self, Bar as TextBar, Button, StylePart, StylePopup};
use crate::toolset;
use oddsnap_core::bar::Side;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::labels;
use oddsnap_core::look::{Color, Look};
use oddsnap_core::region::Region;
use oddsnap_core::text::Fonts;
use oddsnap_core::tools::Tool as Item;
use oddsnap_drawing::{shown_scale, Drawing, Drawings, Kind, Modifiers, Painter, Pressed, Sight, Text, Tool, Typed, View};
use serde_json::Value;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

pub type Words = Rc<dyn Fn(&str) -> String>;
pub type SharedFonts = Rc<RefCell<dyn Fonts>>;

/// How long the pointer rests on a button before its tip shows.
const TIP_DELAY: u64 = 80;
const BLINK: u64 = 33;

pub struct Options {
    /// Those that are turned on. Their letters and shortcuts choose them.
    pub tools: Vec<Item>,
    pub shortcuts: Vec<(&'static str, (u32, u32))>,
    pub choices: Choices,
    /// In the editor the right button opens menus and Esc never closes anything.
    pub in_editor: bool,
    /// Only the size the user chose for OddSnap, without that of the monitor.
    pub ui_scale: f32,
    pub fonts: SharedFonts,
    /// Gives the words in the language of the user for the English ones.
    pub words: Words,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

#[derive(Clone, Copy, Debug)]
pub enum What {
    /// The second one is how often it was pressed in a row.
    Press(MouseButton, u32),
    Move,
    Release(MouseButton),
    /// Away from the user is true.
    Wheel(bool),
    Leave,
}

#[derive(Clone, Copy, Debug)]
pub struct Mouse {
    pub what: What,
    /// In the window.
    pub at: Point,
    pub held: Modifiers,
    /// A pen draws exactly where it is.
    pub pen: bool,
    /// Any clock in milliseconds.
    pub now: u64,
}

/// What the pointer should look like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Arrow,
    Hand,
    Cross,
    Text,
    Move,
    Turn,
    Sideways,
    UpAndDown,
    /// From the left top to the right bottom.
    Falling,
    Rising,
}

/// What only the caller can do.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    /// A tool that does not draw was chosen with its key.
    Tool(&'static str),
    /// Give up what is captured.
    Cancel,
    CopyText(String),
    /// Give the text of the clipboard to `text`.
    PasteText,
    /// Show it and call `menu_chosen`.
    Menu(Menu),
    /// The menu for the picture itself, here.
    PictureMenu(Point),
}

#[derive(Clone, Debug, Default, PartialEq)]
#[must_use = "something would not be drawn again"]
pub struct Change {
    /// The part of the window that looks different.
    pub redraw: Rect,
    pub wish: Option<Wish>,
    /// False when it was not for the board, so the caller can use it. After a key that was, its letter is not typed.
    pub taken: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Popup {
    None,
    Colors(Shade),
    Style,
    Fonts { search: Line, first: usize, found: Vec<String> },
    Emojis { search: Line, first: usize, found: Vec<&'static str> },
}

/// What the pointer holds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grab {
    Nothing,
    Color(colors::Part),
    Thickness,
    Letters,
    Drawing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hovered {
    Nothing,
    Text(Button),
    Color(colors::Part),
    /// In a list.
    Item(usize),
}

/// Something that floats over the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// Frames, handles and the text that is typed.
    Over,
    /// The caret and what is selected.
    Caret,
    TextBar,
    Popup,
    Tip,
    Lens,
}

/// `sign` is different when it looks different, so only that is drawn again.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Piece {
    pub part: Part,
    pub area: Rect,
    /// Where something of it is, when that is not all of its area.
    parts: Region,
    sign: String,
}

pub struct Board {
    pub(crate) drawings: Drawings,
    painter: Painter,
    /// For a canvas that shows its picture smaller: that canvas, and the real picture. Undo can bring back older ones.
    pairs: Vec<(Arc<Image>, Arc<Image>)>,
    pub(crate) sight: Sight,
    /// Where the picture looks different since the last time someone asked, in the window.
    stale: Region,
    /// Everything in the window that looks different since then.
    due: Region,
    pub(crate) view: View,
    pub(crate) look: Look,
    window: Rect,
    /// The part of it where popups may be.
    area: Rect,
    bar: Rect,
    side: Side,
    color_button: Rect,
    /// A press beside a popup draws too, unless this is set.
    pub(crate) press_only_closes: bool,
    tool: &'static str,
    pub(crate) options: Options,
    pub(crate) popup: Popup,
    /// The colors are those of the text that is typed.
    popup_at_text: bool,
    typing: Option<Line>,
    grab: Grab,
    grabbed_at: Point,
    pub(crate) hovered: Hovered,
    hovered_since: u64,
    tip_is_shown: bool,
    right_is_down: bool,
    pub(crate) pointer: Option<Point>,
    held: Modifiers,
    pen: bool,
    now: u64,
    pub(crate) pieces: Vec<Piece>,
    pub(crate) icons: Icons,
    pub(crate) emojis: EmojiPictures,
    families: Vec<String>,
}

impl Board {
    /// `window` is where everything may be drawn, and the canvas is shown at its corner until `set_sight` is called.
    pub fn new(picture: Arc<Image>, window: Rect, look: Look, options: Options, seed: i32) -> Self {
        let mut view = View::new(look);
        view.ui_scale = options.ui_scale;
        view.shadow = options.choices.shadow;
        let mut drawings = Drawings::new(picture, seed);
        *drawings.style_mut() = options.choices.style.clone();
        let families = options.fonts.borrow_mut().families();
        let mut board = Self {
            drawings,
            painter: Painter::default(),
            pairs: Vec::new(),
            sight: Sight::PLAIN,
            stale: Region::default(),
            due: Region::default(),
            view,
            look,
            window,
            area: window,
            bar: Rect::EMPTY,
            side: Side::Top,
            color_button: Rect::EMPTY,
            press_only_closes: false,
            tool: "select",
            options,
            popup: Popup::None,
            popup_at_text: false,
            typing: None,
            grab: Grab::Nothing,
            grabbed_at: Point::default(),
            hovered: Hovered::Nothing,
            hovered_since: 0,
            tip_is_shown: false,
            right_is_down: false,
            pointer: None,
            held: Modifiers::default(),
            pen: false,
            now: 0,
            pieces: Vec::new(),
            icons: Icons::default(),
            emojis: EmojiPictures::default(),
            families,
        };
        let _ = board.settle(false, None);
        board
    }

    // What the caller asks

    /// The real picture with everything on it, but without frames and popups.
    pub fn picture(&self) -> &Image {
        self.painter.picture()
    }

    pub fn drawings(&self) -> &Drawings {
        &self.drawings
    }

    pub fn view(&self) -> &View {
        &self.view
    }

    pub fn tool(&self) -> &'static str {
        self.tool
    }

    /// For the button on the bar.
    pub fn color(&self) -> Color {
        self.drawings.color()
    }

    pub fn is_typing(&self) -> bool {
        self.typing.is_some()
    }

    pub fn is_busy(&self) -> bool {
        self.grab != Grab::Nothing
    }

    pub(crate) fn is_open(&self) -> bool {
        self.popup != Popup::None
    }

    fn places_emoji(&self) -> bool {
        self.drawings.tool() == Tool::Emoji && self.drawings.style().emoji.is_some()
    }

    /// The settings to write when this is over.
    pub fn settings(&self) -> Vec<(&'static str, Value)> {
        self.options.choices.write(self.drawings.style())
    }

    /// The tip for a tool on the bar.
    pub fn tip_of(&self, tool: &Item, label: &str) -> String {
        toolset::tip(tool, label, &self.options.shortcuts, self.options.in_editor)
    }

    /// In how many milliseconds `tick` should be called, if anything moves on its own.
    pub fn next_tick(&self) -> Option<u64> {
        let tip = self.tip_text().filter(|_| !self.tip_is_shown).map(|_| TIP_DELAY.saturating_sub(self.now.saturating_sub(self.hovered_since)).max(1));
        let caret = self.typing.as_ref().map(|_| BLINK);
        tip.into_iter().chain(caret).min()
    }

    /// The caret blinks, and tips show.
    pub fn tick(&mut self, now: u64) -> Change {
        self.now = now;
        self.settle(false, None)
    }

    /// Where the caret is, so the system can put its window for composing letters there.
    pub fn caret_area(&self) -> Option<Rect> {
        self.caret(&self.typed()?, self.typing.as_ref()?).first().map(|(area, _)| *area)
    }

    // What the caller tells

    /// Where the bar and its button for colors are, and where popups may be.
    pub fn set_bar(&mut self, bar: Rect, side: Side, color_button: Rect, area: Rect) -> Change {
        (self.bar, self.side, self.color_button, self.area) = (bar, side, color_button, area);
        self.settle(false, None)
    }

    pub fn set_window(&mut self, window: Rect) {
        self.window = window;
    }

    /// The colors, or how large everything is.
    pub fn set_look(&mut self, look: Look) -> Change {
        (self.look, self.view.look) = (look, look);
        self.settle(false, None)
    }

    pub(crate) fn set_sight(&mut self, sight: Sight) -> Change {
        self.sight = sight;
        self.settle(false, None)
    }

    /// Goes on with other drawings. `real` is the picture itself when the canvas shows it smaller.
    pub(crate) fn set_drawings(&mut self, mut drawings: Drawings, real: Arc<Image>) {
        *drawings.style_mut() = self.drawings.style().clone();
        drawings.set_tool(self.drawings.tool());
        self.drawings = drawings;
        self.pairs.clear();
        self.pair(real);
    }

    /// Remembers which picture the canvas that is there now shows smaller.
    pub(crate) fn pair(&mut self, real: Arc<Image>) {
        // Pictures that not even undo brings back are let go.
        self.pairs.retain(|(canvas, _)| Arc::strong_count(canvas) > 1);
        let canvas = self.drawings.picture();
        if !Arc::ptr_eq(canvas, &real) && !self.pairs.iter().any(|(small, _)| Arc::ptr_eq(small, canvas)) {
            self.pairs.push((canvas.clone(), real));
        }
        self.update_view();
    }

    pub(crate) fn real(&self) -> Arc<Image> {
        let canvas = self.drawings.picture();
        self.pairs.iter().find(|(small, _)| Arc::ptr_eq(small, canvas)).map_or_else(|| canvas.clone(), |(_, real)| real.clone())
    }

    fn update_view(&mut self) {
        self.view.picture_scale = shown_scale(&self.real(), self.drawings.picture());
    }

    pub(crate) fn take_stale(&mut self) -> Region {
        std::mem::take(&mut self.stale)
    }

    /// What `settle` gave since the last time, without what stayed the same in the middle of it.
    pub(crate) fn take_due(&mut self) -> Region {
        std::mem::take(&mut self.due)
    }

    pub(crate) fn with_fonts<T>(&self, act: impl FnOnce(&mut dyn Fonts) -> T) -> T {
        act(&mut *self.options.fonts.borrow_mut())
    }

    pub(crate) fn word(&self, english: &str) -> String {
        (self.options.words)(english)
    }

    // Tools

    /// From the bar, a menu or a key.
    pub fn choose_tool(&mut self, id: &str) -> Change {
        let Some(item) = oddsnap_core::tools::ALL.iter().find(|item| item.id == id) else { return self.settle(false, None) };
        let had_emojis = matches!(self.popup, Popup::Emojis { .. });
        self.close_popup();
        self.finish_typing();
        let tool = toolset::drawing_tool(id);
        self.drawings.set_tool(tool);
        self.tool = item.id;
        self.grab = Grab::Nothing;
        if tool == Tool::Emoji {
            self.drawings.style_mut().emoji = None;
            if !had_emojis {
                self.open_emojis();
            }
        }
        let wish = (tool == Tool::Capture).then_some(Wish::Tool(item.id));
        self.settle(true, wish)
    }

    fn open_emojis(&mut self) {
        self.drawings.style_mut().emoji = None;
        self.popup_at_text = false;
        self.popup = Popup::Emojis { search: Line::default(), first: 0, found: lists::emojis("") };
    }

    /// Opens or closes the colors under the button on the bar.
    pub fn toggle_colors(&mut self) -> Change {
        let was_open = matches!(self.popup, Popup::Colors(_)) && !self.popup_at_text;
        self.close_popup();
        self.drawings.style_mut().emoji = None;
        if !was_open {
            self.open_colors(false);
        }
        self.settle(true, None)
    }

    fn open_colors(&mut self, at_text: bool) {
        self.popup_at_text = at_text;
        self.popup = Popup::Colors(Shade::of(self.drawings.color()));
    }

    /// For a color that was picked from the screen, or anywhere else.
    pub fn set_color(&mut self, color: Color, now: u64) -> Change {
        self.now = now;
        self.drawings.set_color(color, now);
        if let Popup::Colors(shade) = &mut self.popup {
            *shade = Shade::of(color);
        }
        self.settle(true, None)
    }

    pub fn close_popups(&mut self) -> Change {
        self.close_popup();
        self.settle(true, None)
    }

    fn close_popup(&mut self) {
        self.popup = Popup::None;
        self.hovered = Hovered::Nothing;
        if matches!(self.grab, Grab::Color(_) | Grab::Thickness) {
            self.grab = Grab::Nothing;
        }
    }

    /// Before the picture is used for something. What is typed belongs to it.
    pub fn finish(&mut self) -> Change {
        self.finish_typing();
        self.drawings.cancel();
        self.grab = Grab::Nothing;
        self.settle(true, None)
    }

    fn finish_typing(&mut self) {
        self.drawings.finish_text();
        self.follow_typing();
    }

    /// Gives up what is being done, but keeps what was typed.
    pub(crate) fn escape(&mut self) -> Change {
        self.finish_typing();
        self.close_popup();
        self.drawings.cancel();
        self.drawings.deselect();
        self.grab = Grab::Nothing;
        self.settle(true, None)
    }

    /// The line that is typed in follows the text of the drawings, which can begin and end on its own.
    fn follow_typing(&mut self) {
        match (self.drawings.typing(), &self.typing) {
            (Some(text), None) => self.typing = Some(Line::new(&text.text)),
            (None, Some(_)) => {
                self.typing = None;
                if self.popup_at_text {
                    self.close_popup();
                }
                if self.grab == Grab::Letters {
                    self.grab = Grab::Nothing;
                }
            }
            _ => {}
        }
    }

    // Where things are

    pub(crate) fn typed(&self) -> Option<Typed> {
        self.with_fonts(|fonts| self.drawings.typed(self.sight, &self.view, fonts))
    }

    pub(crate) fn text_bar(&self) -> Option<TextBar> {
        let (typed, text) = (self.typed()?, self.drawings.typing()?);
        Some(self.with_fonts(|fonts| TextBar::new(&self.look, fonts, &text.family, typed.frame, self.window)))
    }

    /// Under the button that opened it.
    pub(crate) fn popup_area(&self) -> Rect {
        let look = &self.look;
        let (size, button) = match self.popup {
            Popup::None => return Rect::EMPTY,
            Popup::Colors(_) => (colors::size(look, self.shows_lines()), Button::Color),
            Popup::Style => (StylePopup::size(look), Button::Style),
            Popup::Fonts { .. } => (lists::Layout::size(look, false), Button::Font),
            Popup::Emojis { .. } => (lists::Layout::size(look, true), Button::Font),
        };
        if let Some(bar) = self.text_bar().filter(|_| self.popup_at_text) {
            return lists::beside_text(look, bar.place_of(button), bar.area, size, self.window);
        }
        let is_colors = matches!(self.popup, Popup::Colors(_)) && !self.color_button.is_empty();
        let anchor = if is_colors { self.side.across(self.color_button, self.bar) } else { self.bar };
        lists::beside_bar(look, self.side, anchor, size, self.area)
    }

    /// Text has its own settings for these.
    pub(crate) fn shows_lines(&self) -> bool {
        !self.drawings.takes_text_color()
    }

    pub(crate) fn lines(&self) -> Lines {
        let style = self.drawings.style();
        Lines { weight: style.weight, filled: style.filled, hand_drawn: style.hand_drawn, shadow: self.view.shadow }
    }

    fn color_layout(&self) -> colors::Layout {
        colors::Layout::new(&self.look, self.popup_area())
    }

    /// Whether something that floats is here.
    pub fn is_over_ui(&self, p: Point) -> bool {
        self.popup_area().contains(p) || self.bar.contains(p) || self.text_bar().is_some_and(|bar| bar.area.contains(p))
    }

    // The mouse

    pub fn mouse(&mut self, mouse: Mouse) -> Change {
        self.now = mouse.now;
        (self.held, self.pen) = (mouse.held, mouse.pen);
        self.view.smooth = self.options.choices.smooth && !mouse.pen;
        if !matches!(mouse.what, What::Leave) {
            self.pointer = Some(mouse.at);
        }
        match mouse.what {
            What::Press(MouseButton::Left, clicks) => self.press(mouse.at, clicks),
            What::Press(MouseButton::Right, _) => self.press_right(mouse.at),
            What::Release(MouseButton::Left) => self.release(mouse.at),
            What::Release(MouseButton::Right) if self.right_is_down => {
                self.right_is_down = false;
                self.settle(true, Some(Wish::Cancel))
            }
            What::Move => self.moved(mouse.at),
            What::Wheel(away) => self.wheel(away),
            What::Leave => {
                self.pointer = None;
                self.hover(Hovered::Nothing);
                self.drawings.leave();
                self.settle(false, None)
            }
            _ => self.settle(false, None),
        }
    }

    fn press(&mut self, p: Point, clicks: u32) -> Change {
        self.hover(Hovered::Nothing);
        self.grabbed_at = p;
        if self.is_open() {
            if self.popup_area().contains(p) {
                self.press_popup(p);
                return self.settle(true, None);
            }
            // The button that opened it only closes it.
            let (open, on) = (self.open_button(), self.text_bar().and_then(|bar| bar.area.contains(p).then(|| bar.button_at(p))));
            self.close_popup();
            let on_style = open == Some(Button::Style) && on.is_some();
            if on_style || open.is_some() && on.flatten() == open || on.is_none() && self.press_only_closes {
                return self.settle(true, None);
            }
        }
        if let Some(bar) = self.text_bar().filter(|bar| bar.area.contains(p)) {
            if let Some(button) = bar.button_at(p) {
                self.press_text_button(button);
            }
            return self.settle(true, None);
        }
        self.press_picture(p, clicks)
    }

    fn press_picture(&mut self, p: Point, clicks: u32) -> Change {
        let at = self.sight.to_canvas(p);
        // Twice on a text changes it, with every tool.
        if clicks == 2 && self.typing.is_none() && !self.places_emoji() {
            if let Some(index) = self.text_at(at) {
                self.drawings.set_tool(Tool::Text);
                self.tool = "text";
                self.drawings.edit_text(index);
                self.follow_typing();
                return self.settle(true, None);
            }
        }
        let (held, view) = (self.held, self.view);
        let fonts = self.options.fonts.clone();
        let pressed = self.drawings.press(at, held, 1, &view, &mut *fonts.borrow_mut());
        self.follow_typing();
        match pressed {
            Pressed::Nothing => return self.settle(self.drawings.tool() != Tool::Capture, None),
            Pressed::Started => self.grab = Grab::Drawing,
            // The mouse can move a text that was there before right away.
            Pressed::Typing if self.drawings.is_busy() => self.grab = Grab::Drawing,
            Pressed::Typing | Pressed::Done => {}
            Pressed::InText => {
                let index = self.letter_at(p);
                if let Some(line) = &mut self.typing {
                    if clicks == 2 {
                        line.select_between_spaces(index);
                    } else {
                        line.place(index, held.shift);
                        self.grab = Grab::Letters;
                    }
                }
                self.show_typed();
            }
        }
        self.settle(true, None)
    }

    fn text_at(&self, at: Point) -> Option<usize> {
        let is_there = |drawing: &Arc<Drawing>| matches!(drawing.kind, Kind::Text(_)) && self.with_fonts(|fonts| self.drawings.bounds(drawing, &self.view, fonts)).contains(at);
        self.drawings.list().iter().rposition(is_there)
    }

    /// The place between letters that is closest.
    fn letter_at(&self, p: Point) -> usize {
        let (Some(typed), Some(line)) = (self.typed(), &self.typing) else { return 0 };
        line::closest(&self.with_fonts(|fonts| fonts.edges(&line.shown(), &typed.style)), p.x - typed.start.x)
    }

    fn press_right(&mut self, p: Point) -> Change {
        if self.popup_area().contains(p) && matches!(self.popup, Popup::Colors(_)) {
            let colors = &mut self.options.choices.colors;
            let count = colors.len();
            if let Some(colors::Part::Saved(index)) = self.color_layout().part_at(p, count, self.shows_lines()) {
                self.options.choices.colors.remove(index);
            }
            return self.settle(true, None);
        }
        if !self.options.in_editor {
            self.right_is_down = true;
            return self.settle(true, None);
        }
        if let Some(change) = self.press_right_in_text(p) {
            return change;
        }
        let is_free = self.typing.is_none() && !self.places_emoji() && matches!(self.popup, Popup::None | Popup::Style);
        if !is_free {
            return self.escape();
        }
        let at = self.sight.to_canvas(p);
        let Some(index) = self.with_fonts(|fonts| self.drawings.drawing_at(at, &self.view, fonts)) else {
            self.drawings.deselect();
            return self.settle(true, Some(Wish::PictureMenu(p)));
        };
        let before = if self.drawings.tool() == Tool::Capture { self.choose_tool("select").redraw } else { Rect::EMPTY };
        self.drawings.pick(index);
        let menu = Menu { at: p, is_above: false, entries: self.drawing_menu() };
        let change = self.settle(true, Some(Wish::Menu(menu)));
        Change { redraw: change.redraw.union(before), ..change }
    }

    /// Text has the menu of a text box. None beside it.
    fn press_right_in_text(&mut self, p: Point) -> Option<Change> {
        let area = self.popup_area();
        if area.contains(p) {
            let has_emojis = matches!(self.popup, Popup::Emojis { .. });
            let is_search = has_emojis || matches!(self.popup, Popup::Fonts { .. });
            return (is_search && lists::Layout::new(&self.look, area, has_emojis).search().contains(p)).then(|| self.text_menu(p));
        }
        self.typed().filter(|typed| self.typing.is_some() && typed.frame.contains(p))?;
        self.close_popup();
        let index = self.letter_at(p);
        self.typing.as_mut()?.point_at(index);
        self.show_typed();
        Some(self.text_menu(p))
    }

    fn text_menu(&mut self, at: Point) -> Change {
        let words = self.options.words.clone();
        let menu = self.line().map(|line| line.menu(at, &*words));
        self.settle(true, menu.map(Wish::Menu))
    }

    fn drawing_menu(&self) -> Vec<Entry> {
        let Some(selected) = self.drawings.selected() else { return Vec::new() };
        let entry = |id, label, shortcut| Entry::new(id, self.word(label), shortcut);
        let mut entries = Vec::new();
        match selected.kind {
            Kind::Text(_) => entries.push(entry("edit", "Edit text", "")),
            Kind::Step { number, .. } => {
                entries.push(entry("higher", "Higher number", ""));
                if number > 1 {
                    entries.push(entry("lower", "Lower number", ""));
                }
            }
            Kind::Image { .. } => entries.push(entry("see-through", "See-through", "")),
            _ => {}
        }
        if self.drawings.list().len() > 1 {
            entries.push(entry("front", "Bring to front", ""));
            entries.push(entry("back", "Send to back", ""));
        }
        entries.push(entry("duplicate", "Duplicate", "Ctrl+D"));
        entries.push(entry("delete", "Delete", "Del"));
        entries
    }

    /// From the menu of a drawing or of a text.
    pub fn menu_chosen(&mut self, id: &str) -> Change {
        if line::is_of_text(id) {
            let did = self.line().and_then(|line| line.menu_chosen(id)).unwrap_or(Did::Nothing);
            return self.after_line(did);
        }
        let selected = self.drawings.selected().cloned();
        let number = selected.as_ref().and_then(|selected| if let Kind::Step { number, .. } = selected.kind { Some(number) } else { None });
        match (id, number) {
            ("edit", _) => {
                let index = selected.and_then(|selected| self.drawings.list().iter().position(|drawing| Arc::ptr_eq(drawing, &selected)));
                if index.is_some_and(|index| self.drawings.edit_text(index)) {
                    self.follow_typing();
                }
            }
            ("higher", Some(number)) => self.drawings.set_step_number(number.saturating_add(1)),
            ("lower", Some(number)) if number > 1 => self.drawings.set_step_number(number - 1),
            ("see-through", _) => self.drawings.toggle_see_through(),
            ("front", _) => self.drawings.bring_to_front(),
            ("back", _) => self.drawings.send_to_back(),
            ("duplicate", _) => self.drawings.duplicate_selected(),
            ("delete", _) => self.drawings.delete_selected(),
            _ => {}
        }
        self.settle(true, None)
    }

    fn moved(&mut self, p: Point) -> Change {
        match self.grab {
            Grab::Color(part) => {
                self.drag_color(part, p);
                return self.settle(true, None);
            }
            Grab::Thickness => {
                self.drag_thickness(p);
                return self.settle(true, None);
            }
            Grab::Letters => {
                let index = self.letter_at(p);
                if let Some(line) = &mut self.typing {
                    line.place(index, true);
                }
                return self.settle(true, None);
            }
            Grab::Drawing | Grab::Nothing => {}
        }
        let is_free = self.grab == Grab::Nothing;
        let is_over_ui = is_free && self.is_over_ui(p);
        if is_free {
            let hovered = self.hovered_at(p);
            self.hover(hovered);
        }
        if is_over_ui {
            // What the tool would place is not shown below a popup.
            self.drawings.leave();
        } else {
            let (at, held, view, fonts) = (self.sight.to_canvas(p), self.held, self.view, self.options.fonts.clone());
            self.drawings.drag(at, held, &view, &mut *fonts.borrow_mut());
        }
        self.settle(!is_free || is_over_ui, None)
    }

    fn release(&mut self, p: Point) -> Change {
        let grab = std::mem::replace(&mut self.grab, Grab::Nothing);
        if grab == Grab::Drawing {
            let (at, held, view, fonts) = (self.sight.to_canvas(p), self.held, self.view, self.options.fonts.clone());
            let (canvas, real) = (self.drawings.picture().clone(), self.real());
            let band = self.drawings.band(self.sight.to_canvas(self.grabbed_at), at);
            self.drawings.release(at, held, &view, &mut *fonts.borrow_mut());
            // A cut goes through the real picture too.
            if let (false, false, Some((band, level))) = (Arc::ptr_eq(&canvas, self.drawings.picture()), Arc::ptr_eq(&canvas, &real), band) {
                self.pair(Arc::new(pictures::without_band(&real, pictures::scaled_area(band, &canvas, &real), level)));
            }
        }
        self.settle(grab != Grab::Nothing, None)
    }

    fn wheel(&mut self, away: bool) -> Change {
        let area = self.popup_area();
        let layout = |has_emojis| lists::Layout::new(&self.look, area, has_emojis);
        let next = |first: usize, last: usize| if away { first.saturating_sub(1) } else { (first + 1).min(last) };
        let (fonts, emojis, places_emoji) = (layout(false), layout(true), self.places_emoji());
        match &mut self.popup {
            Popup::Fonts { first, found, .. } => *first = next(*first, fonts.last_first(found.len())),
            Popup::Emojis { first, found, .. } => *first = next(*first, emojis.last_first(found.len())),
            _ if places_emoji => {
                let style = self.drawings.style_mut();
                style.emoji_size = (style.emoji_size + if away { 4.0 } else { -4.0 }).clamp(16.0, 128.0);
            }
            _ => return self.settle(false, None),
        }
        self.settle(true, None)
    }

    // Hovering

    fn hovered_at(&self, p: Point) -> Hovered {
        let area = self.popup_area();
        if area.contains(p) {
            let list = |has_emojis: bool, first: usize, count: usize| match lists::Layout::new(&self.look, area, has_emojis).part_at(p, first, count) {
                Some(lists::Part::Item(index) | lists::Part::Star(index)) => Hovered::Item(index),
                _ => Hovered::Nothing,
            };
            return match &self.popup {
                Popup::Colors(_) => self.color_layout().part_at(p, self.options.choices.colors.len(), self.shows_lines()).map_or(Hovered::Nothing, Hovered::Color),
                Popup::Fonts { first, found, .. } => list(false, *first, found.len()),
                Popup::Emojis { first, found, .. } => list(true, *first, found.len()),
                _ => Hovered::Nothing,
            };
        }
        self.text_bar().and_then(|bar| bar.button_at(p)).map_or(Hovered::Nothing, Hovered::Text)
    }

    fn hover(&mut self, hovered: Hovered) {
        if hovered != self.hovered {
            self.hovered = hovered;
            self.hovered_since = self.now;
            self.tip_is_shown = false;
        }
    }

    /// What it says, the button it is about, and whether it goes above that.
    fn tip_text(&self) -> Option<(String, Rect, bool)> {
        match self.hovered {
            Hovered::Text(button) if !self.is_open() => Some((self.word(button.tip()), self.text_bar()?.place_of(button), true)),
            Hovered::Color(colors::Part::Line(index)) => Some((self.word(colors::line_name(index)), self.color_layout().line_button(index), false)),
            _ => None,
        }
    }

    // Colors

    fn press_popup(&mut self, p: Point) {
        let area = self.popup_area();
        match &self.popup {
            Popup::None => {}
            Popup::Colors(_) => {
                if let Some(part) = self.color_layout().part_at(p, self.options.choices.colors.len(), self.shows_lines()) {
                    self.press_color(part, p);
                }
            }
            Popup::Style => match StylePopup::new(&self.look, area).part_at(p) {
                Some(StylePart::Slider) => {
                    self.grab = Grab::Thickness;
                    self.drag_thickness(p);
                }
                Some(StylePart::Box(index)) => self.change_text(|text| {
                    text.text_box = text_bar::BOXES[index].0;
                    text.background = true;
                }),
                None => {}
            },
            Popup::Fonts { first, found, .. } => {
                let layout = lists::Layout::new(&self.look, area, false);
                let (first, count, part) = (*first, found.len(), layout.part_at(p, *first, found.len()));
                let name = |index: usize| found.get(index).cloned();
                match part {
                    Some(lists::Part::Scroll) => {
                        let to = layout.scroll_bar(first, count).map_or(0, |bar| bar.row_at(p.y));
                        if let Popup::Fonts { first, .. } = &mut self.popup {
                            *first = to;
                        }
                    }
                    Some(lists::Part::Star(index)) => {
                        if let Some(name) = name(index) {
                            self.options.choices.toggle_favorite(&name);
                            self.search_again(false);
                        }
                    }
                    Some(lists::Part::Item(index)) => {
                        if let Some(name) = name(index) {
                            self.change_text(|text| text.family = name);
                            self.close_popup();
                        }
                    }
                    _ => {}
                }
            }
            Popup::Emojis { first, found, .. } => {
                let part = lists::Layout::new(&self.look, area, true).part_at(p, *first, found.len());
                if let Some(lists::Part::Item(index)) = part {
                    self.drawings.style_mut().emoji = Some(found[index].to_owned());
                    self.close_popup();
                }
            }
        }
    }

    fn press_color(&mut self, part: colors::Part, p: Point) {
        match part {
            colors::Part::Shades | colors::Part::Hues => {
                self.grab = Grab::Color(part);
                self.drag_color(part, p);
            }
            colors::Part::Save => {
                let color = self.drawings.color();
                self.options.choices.save_color(color);
            }
            colors::Part::Saved(index) => {
                if let Some(color) = self.options.choices.colors.get(index).copied() {
                    self.drawings.set_color(color, self.now);
                    self.popup = Popup::Colors(Shade::of(color));
                }
            }
            colors::Part::Line(index) => self.press_line_button(index),
        }
    }

    fn drag_color(&mut self, part: colors::Part, p: Point) {
        let layout = self.color_layout();
        if let Popup::Colors(shade) = &mut self.popup {
            *shade = layout.dragged(part, p, *shade);
            let color = shade.color();
            self.drawings.set_color(color, self.now);
        }
    }

    /// Also changes the drawing that is selected.
    fn press_line_button(&mut self, index: usize) {
        let lines = self.lines();
        match index {
            colors::SHADOW => {
                self.options.choices.shadow = !lines.shadow;
                self.view.shadow = !lines.shadow;
            }
            colors::HAND_DRAWN => self.drawings.set_hand_drawn(!lines.hand_drawn),
            colors::FILL => self.drawings.set_filled(!lines.filled),
            _ => self.drawings.set_weight(oddsnap_drawing::drawings::WEIGHTS[index]),
        }
    }

    // The bar for text

    pub(crate) fn open_button(&self) -> Option<Button> {
        match self.popup {
            Popup::Colors(_) if self.popup_at_text => Some(Button::Color),
            Popup::Style => Some(Button::Style),
            Popup::Fonts { .. } => Some(Button::Font),
            _ => None,
        }
    }

    fn change_text(&mut self, change: impl FnOnce(&mut Text)) {
        if let Some(text) = self.drawings.typing_mut() {
            change(text);
        }
    }

    fn press_text_button(&mut self, button: Button) {
        match button {
            Button::Bold => self.change_text(|text| text.bold = !text.bold),
            Button::Italic => self.change_text(|text| text.italic = !text.italic),
            Button::Outline => self.change_text(|text| text.outline = !text.outline),
            Button::Shadow => self.change_text(|text| text.shadow = !text.shadow),
            Button::Background => self.change_text(|text| text.background = !text.background),
            Button::Smaller => self.change_text(|text| text.size = text_bar::step(text.size, false)),
            Button::Larger => self.change_text(|text| text.size = text_bar::step(text.size, true)),
            Button::Color => self.open_colors(true),
            Button::Style => (self.popup, self.popup_at_text) = (Popup::Style, true),
            Button::Font => {
                self.popup_at_text = true;
                self.popup = Popup::Fonts { search: Line::default(), first: 0, found: self.found_fonts("") };
            }
        }
    }

    fn drag_thickness(&mut self, p: Point) {
        let width = StylePopup::new(&self.look, self.popup_area()).thickness_at(p);
        // Moving it also turns the outline on.
        self.change_text(|text| (text.outline_width, text.outline) = (width, true));
    }

    fn found_fonts(&self, search: &str) -> Vec<String> {
        lists::fonts(&self.families, search, |name| self.options.choices.is_favorite(name))
    }

    /// After something was typed, from the top.
    fn search_again(&mut self, from_top: bool) {
        let search = match &self.popup {
            Popup::Fonts { search, .. } | Popup::Emojis { search, .. } => search.shown(),
            _ => return,
        };
        let fonts = self.found_fonts(&search);
        match &mut self.popup {
            Popup::Fonts { first, found, .. } => {
                *found = fonts;
                *first = if from_top { 0 } else { *first };
            }
            Popup::Emojis { first, found, .. } => (*first, *found) = (0, lists::emojis(&search)),
            _ => {}
        }
    }

    // Typing

    fn line(&mut self) -> Option<&mut Line> {
        match &mut self.popup {
            Popup::Fonts { search, .. } | Popup::Emojis { search, .. } => Some(search),
            _ => self.typing.as_mut(),
        }
    }

    /// Whether letters go somewhere now, so the keyboard of a touch screen can open.
    pub fn wants_text(&self) -> bool {
        matches!(self.popup, Popup::Fonts { .. } | Popup::Emojis { .. }) || self.typing.is_some()
    }

    fn show_typed(&mut self) {
        if matches!(self.popup, Popup::Fonts { .. } | Popup::Emojis { .. }) {
            self.search_again(true);
        } else if let (Some(line), Some(text)) = (&self.typing, self.drawings.typing_mut()) {
            text.text = line.shown();
        }
    }

    /// Letters that were typed, or the text of the clipboard.
    pub fn text(&mut self, text: &str) -> Change {
        let Some(line) = self.line() else { return self.settle(false, None) };
        line.insert(text);
        self.show_typed();
        self.settle(true, None)
    }

    /// Letters that are still being put together. Empty when that ends without any.
    pub fn compose(&mut self, text: &str, caret: usize) -> Change {
        let Some(line) = self.line() else { return self.settle(false, None) };
        line.compose(text, caret);
        self.show_typed();
        self.settle(true, None)
    }

    // Keys

    pub fn key(&mut self, code: u32, held: Modifiers, now: u64) -> Change {
        let is_shifted = held.shift != self.held.shift;
        (self.now, self.held) = (now, held);
        // Shift makes what is being drawn straight or square, also when the mouse stands still.
        if let Some(p) = self.pointer.filter(|_| is_shifted && self.grab == Grab::Drawing) {
            let (at, view, fonts) = (self.sight.to_canvas(p), self.view, self.options.fonts.clone());
            self.drawings.drag(at, held, &view, &mut *fonts.borrow_mut());
        }
        let undoes = code == keys::Z && held.ctrl && !held.shift && !held.alt;
        let redoes = held.ctrl && !held.alt && (code == keys::Y || code == keys::Z && held.shift);
        if code == keys::ESCAPE {
            return if self.options.in_editor { self.escape() } else { self.settle(true, Some(Wish::Cancel)) };
        }
        // What is typed comes first, then what was drawn before it.
        let is_for_text = keys::travels(code, held).is_some_and(|forward| self.line().is_some_and(|line| line.can_travel(forward)));
        if !is_for_text && (undoes && self.drawings.can_undo() || redoes && self.drawings.can_redo()) {
            return self.undo(redoes);
        }
        let searches = matches!(self.popup, Popup::Fonts { .. } | Popup::Emojis { .. });
        if searches {
            return self.line_key(code, held);
        }
        if self.places_emoji() {
            if code == keys::TAB {
                self.open_emojis();
            }
            return self.settle(code == keys::TAB, None);
        }
        if self.typing.is_some() {
            if code == keys::ENTER {
                self.finish_typing();
                return self.settle(true, None);
            }
            return self.line_key(code, held);
        }
        if self.selected_key(code, held) {
            return self.settle(true, None);
        }
        if let Some(tool) = toolset::find(&self.options.tools, &self.options.shortcuts, code, held, self.options.in_editor) {
            return self.choose_tool(tool.id);
        }
        // Done drawing: back to choosing what to capture.
        if code == keys::ENTER && !self.options.in_editor && self.drawings.tool() != Tool::Capture {
            return self.choose_tool("rect");
        }
        self.settle(false, None)
    }

    pub fn undo(&mut self, again: bool) -> Change {
        self.grab = Grab::Nothing;
        if again { self.drawings.redo() } else { self.drawings.undo() };
        self.follow_typing();
        self.settle(true, None)
    }

    fn line_key(&mut self, code: u32, held: Modifiers) -> Change {
        if self.options.in_editor && keys::opens_menu(code, held) {
            return self.text_menu(self.menu_place());
        }
        let edges = self.line_edges();
        let Some(line) = self.line() else { return self.settle(false, None) };
        let row = line.row(&edges, false);
        let did = line.key(code, held, row);
        self.after_line(did)
    }

    /// Where a menu opens with the keyboard.
    fn menu_place(&self) -> Point {
        let area = match self.popup {
            Popup::Fonts { .. } | Popup::Emojis { .. } => lists::Layout::new(&self.look, self.popup_area(), matches!(self.popup, Popup::Emojis { .. })).search(),
            _ => self.caret_area().unwrap_or(Rect::EMPTY),
        };
        Point { x: area.x, y: area.bottom() }
    }

    /// Where the letters are of what is typed in now.
    fn line_edges(&self) -> Vec<(i32, i32)> {
        let (line, style) = match (&self.popup, &self.typing) {
            (Popup::Fonts { search, .. } | Popup::Emojis { search, .. }, _) => (search, body(&self.look)),
            (_, Some(line)) => match self.typed() {
                Some(typed) => (line, typed.style),
                None => return Vec::new(),
            },
            _ => return Vec::new(),
        };
        self.with_fonts(|fonts| fonts.edges(&line.shown(), &style))
    }

    fn after_line(&mut self, did: Did) -> Change {
        if matches!(did, Did::Changed | Did::Cut(_)) {
            self.show_typed();
        }
        let wish = match did.clone() {
            Did::Copied(text) | Did::Cut(text) => Some(Wish::CopyText(text)),
            Did::Paste => Some(Wish::PasteText),
            _ => None,
        };
        self.settle(did != Did::Nothing, wish)
    }

    fn selected_key(&mut self, code: u32, held: Modifiers) -> bool {
        if self.drawings.selected().is_none() {
            return false;
        }
        let step = if held.shift { 10 } else { 1 };
        match code {
            keys::LEFT if !held.ctrl => self.drawings.nudge(-step, 0, self.now),
            keys::RIGHT if !held.ctrl => self.drawings.nudge(step, 0, self.now),
            keys::UP if !held.ctrl => self.drawings.nudge(0, -step, self.now),
            keys::DOWN if !held.ctrl => self.drawings.nudge(0, step, self.now),
            keys::D if held.ctrl => self.drawings.duplicate_selected(),
            keys::DELETE | keys::BACKSPACE => self.drawings.delete_selected(),
            _ => return false,
        }
        true
    }

    // The pointer

    /// None when that is for the caller: over its bar, or with a tool that does not draw.
    pub fn cursor(&self) -> Option<Cursor> {
        let p = self.pointer?;
        if self.grab == Grab::Nothing {
            if self.popup_area().contains(p) {
                return Some(self.popup_cursor(p));
            }
            if self.bar.contains(p) {
                return None;
            }
            if let Some(bar) = self.text_bar().filter(|bar| bar.area.contains(p)) {
                return Some(if bar.button_at(p).is_some() { Cursor::Hand } else { Cursor::Arrow });
            }
        }
        if let (Some(typed), Some(_)) = (self.typed(), &self.typing) {
            return Some(self.typing_cursor(p, typed.frame));
        }
        let tool = self.drawings.tool();
        if tool == Tool::Draw && !self.view.smooth {
            return Some(Cursor::Arrow);
        }
        let at = self.sight.to_canvas(p);
        if let Some(cursor) = self.with_fonts(|fonts| self.drawing_cursor(at, fonts)) {
            return Some(cursor);
        }
        match tool {
            Tool::Capture => None,
            Tool::Text => Some(Cursor::Text),
            _ => Some(Cursor::Cross),
        }
    }

    fn popup_cursor(&self, p: Point) -> Cursor {
        let area = self.popup_area();
        let list = |has_emojis: bool, first: usize, count: usize| match lists::Layout::new(&self.look, area, has_emojis).part_at(p, first, count) {
            Some(lists::Part::Search) => Cursor::Text,
            Some(_) => Cursor::Hand,
            None => Cursor::Arrow,
        };
        let hand = |is_on: bool| if is_on { Cursor::Hand } else { Cursor::Arrow };
        match &self.popup {
            Popup::None => Cursor::Arrow,
            Popup::Colors(_) => hand(self.color_layout().part_at(p, self.options.choices.colors.len(), self.shows_lines()).is_some()),
            Popup::Style => hand(StylePopup::new(&self.look, area).part_at(p).is_some()),
            Popup::Fonts { first, found, .. } => list(false, *first, found.len()),
            Popup::Emojis { first, found, .. } => list(true, *first, found.len()),
        }
    }

    fn typing_cursor(&self, p: Point, frame: Rect) -> Cursor {
        let reach = (self.look.px(22) as f32 * self.sight.zoom / 2.0) as i32;
        let near = |x: i32, y: i32| (p.x - x).abs() <= reach && (p.y - y).abs() <= reach;
        let (left, top, right, bottom) = (frame.x, frame.y, frame.right(), frame.bottom());
        if near(left, top) || near(right, bottom) {
            Cursor::Falling
        } else if near(right, top) || near(left, bottom) {
            Cursor::Rising
        } else if frame.contains(p) {
            Cursor::Text
        } else if frame.grow((10.0 * self.sight.zoom) as i32).contains(p) {
            Cursor::Move
        } else {
            Cursor::Arrow
        }
    }

    fn drawing_cursor(&self, at: Point, fonts: &mut dyn Fonts) -> Option<Cursor> {
        let (drawings, view) = (&self.drawings, &self.view);
        if let (Some(handle), Some(selected)) = (drawings.handle_at(at, view, fonts), drawings.selected()) {
            if selected.has_ends() {
                return Some(Cursor::Move);
            }
            let handles = drawings.handles(view, fonts);
            let (first, last) = (*handles.first()?, *handles.get(3)?);
            return Some(if handle > 3 { Cursor::Turn } else { corner_cursor(((first.0 + last.0) / 2.0, (first.1 + last.1) / 2.0), handles[handle]) });
        }
        let picked = drawings.would_pick(at, self.held, view, fonts).and_then(|index| drawings.list().get(index));
        if let (Some(picked), Some(selected)) = (picked, drawings.selected()) {
            if Arc::ptr_eq(picked, selected) {
                return Some(Cursor::Move);
            }
        }
        match (drawings.tool(), picked) {
            (Tool::Select, None) => Some(Cursor::Arrow),
            (_, Some(_)) if self.grab == Grab::Nothing => Some(Cursor::Hand),
            _ => None,
        }
    }

    // The lens

    /// Where the pixels that matter are, in the window. None when they are not shown. In the editor they never
    /// are: there is a zoom for that.
    pub(crate) fn lens_at(&self) -> Option<Point> {
        let p = self.pointer.filter(|_| self.options.choices.lens && !self.options.in_editor)?;
        let is_drawing = self.grab == Grab::Drawing;
        let tool = self.drawings.tool();
        let drags_end = is_drawing && self.drags_end();
        if self.typing.is_some() || !(drags_end || toolset::shows_lens(tool)) || !is_drawing && self.is_over_ui(p) {
            return None;
        }
        if !is_drawing || drags_end {
            return Some(p);
        }
        // With Shift a line does not end at the pointer.
        Some(match tool {
            Tool::Arrow | Tool::Line => oddsnap_drawing::drawing::straighten(self.grabbed_at, p, self.held.shift),
            Tool::Ruler => oddsnap_drawing::drawing::level(self.grabbed_at, p, self.held.shift),
            _ => p,
        })
    }

    fn drags_end(&self) -> bool {
        self.drawings.is_busy() && self.drawings.selected().is_some_and(|selected| selected.has_ends())
    }

    pub(crate) fn lens_area(&self, at: Point, selection: Rect) -> Rect {
        labels::place(&self.look, at, selection, labels::lens(&self.look, false), self.window, 12, Rect::EMPTY)
    }

    /// The pixel of the real picture here.
    pub(crate) fn real_point(&self, p: Point) -> Point {
        let scale = self.view.picture_scale / self.sight.zoom;
        let part = |v: i32, start: f32| ((v as f32 + 0.5 - start) * scale).floor() as i32;
        Point { x: part(p.x, self.sight.at.0), y: part(p.y, self.sight.at.1) }
    }

    // What changed

    pub(crate) fn settle(&mut self, taken: bool, wish: Option<Wish>) -> Change {
        self.update_view();
        if self.tip_text().is_some() && self.now.saturating_sub(self.hovered_since) >= TIP_DELAY {
            self.tip_is_shown = true;
        }
        let (real, view, fonts) = (self.real(), self.view, self.options.fonts.clone());
        self.painter.paint_real(&self.drawings, &real, &view, &mut *fonts.borrow_mut());
        let mut changed = self.painter.changed().map(|part| self.in_window(part));
        self.stale.add_all(&changed);

        let pieces = self.floating();
        let gone = self.pieces.iter().filter(|piece| !pieces.contains(piece));
        let new = pieces.iter().filter(|piece| !self.pieces.contains(piece));
        gone.chain(new).for_each(|piece| changed.add_all(&piece.parts));
        let changed = changed.within(self.window);
        self.due.add_all(&changed);
        self.pieces = pieces;
        Change { redraw: changed.bounds(), wish, taken }
    }

    /// A part of the real picture, with the pixels next to it that are mixed with it when it is shown in another size.
    pub(crate) fn in_window(&self, part: Rect) -> Rect {
        if part.is_empty() {
            return Rect::EMPTY;
        }
        let scale = self.sight.zoom / self.view.picture_scale;
        if scale == 1.0 && self.sight.at == (self.sight.at.0.round(), self.sight.at.1.round()) {
            return Rect { x: part.x + self.sight.at.0 as i32, y: part.y + self.sight.at.1 as i32, ..part };
        }
        let (left, top) = (part.x as f32 * scale + self.sight.at.0, part.y as f32 * scale + self.sight.at.1);
        let (right, bottom) = (left + part.w as f32 * scale, top + part.h as f32 * scale);
        let reach = scale.max(1.0).ceil() as i32 + 1;
        Rect::edges(left.floor() as i32, top.floor() as i32, right.ceil() as i32, bottom.ceil() as i32).grow(reach)
    }

    fn floating(&self) -> Vec<Piece> {
        let mut pieces: Vec<Piece> = Vec::new();
        let mut add = |part, parts: Region, sign: String| {
            if !parts.is_empty() {
                pieces.push(Piece { part, area: parts.bounds(), parts, sign });
            }
        };
        if let Some(at) = self.lens_at() {
            let from = if self.grab == Grab::Drawing && !self.drags_end() { Rect::between(self.grabbed_at, at) } else { Rect::EMPTY };
            add(Part::Lens, self.lens_area(at, from).into(), format!("{at:?} {} {:p}", self.held.shift, Arc::as_ptr(&self.real())));
        }
        for (area, what) in self.with_fonts(|fonts| self.drawings.over(self.sight, &self.view, fonts)) {
            add(Part::Over, area, what);
        }
        if let (Some(typed), Some(line)) = (self.typed(), &self.typing) {
            let area = self.caret(&typed, line).iter().fold(Rect::EMPTY, |all, (part, _)| all.union(*part));
            // In as many steps as can be told apart.
            add(Part::Caret, area.into(), format!("{line:?} {}", self.caret_alpha() / 8));
            if let Some(bar) = self.text_bar() {
                add(Part::TextBar, bar.area.into(), format!("{:?} {:?} {:?}", self.drawings.typing().map(|text| Text { text: String::new(), ..text.clone() }), self.hovered, self.open_button()));
            }
        }
        let choices = &self.options.choices;
        let sign = match &self.popup {
            Popup::Colors(shade) => format!("{shade:?} {:?} {:?} {:?}", self.drawings.color(), self.lines(), choices.colors),
            Popup::Style => format!("{:?}", self.drawings.typing().map(|text| (text.outline, text.outline_width.to_bits(), text.text_box))),
            Popup::Fonts { search, first, found } => format!("{search:?} {first} {} {:?}", found.len(), choices.favorites),
            Popup::Emojis { search, first, .. } => format!("{search:?} {first}"),
            Popup::None => String::new(),
        };
        add(Part::Popup, self.popup_area().into(), format!("{sign} {:?}", self.hovered));
        if let Some((text, button, above)) = self.tip_text().filter(|_| self.tip_is_shown) {
            let size = self.with_fonts(|fonts| labels::tip(&self.look, fonts, &text));
            add(Part::Tip, tip_area(&self.look, size, button, above, self.window).into(), text);
        }
        pieces
    }

    /// The caret, then what is selected, then a line below letters that are still being put together. Each with how much
    /// of it is seen.
    pub(crate) fn caret(&self, typed: &Typed, line: &Line) -> Vec<(Rect, u8)> {
        let edges = self.with_fonts(|fonts| fonts.edges(&line.shown(), &typed.style));
        let (top, bottom) = (typed.frame.y + 3, typed.frame.bottom() - 3);
        let place = |(left, right): (i32, i32), top: i32, bottom: i32| Rect::edges(typed.start.x + left, top, typed.start.x + right, bottom);
        let at = typed.start.x + line::carets(&edges).get(line.caret()).copied().unwrap_or(0) - 1;
        let caret = (Rect::new(at, top, 2, (bottom - top).max(1)), self.caret_alpha());
        let selected = line::parts(&edges, line.selection()).into_iter().map(|part| (place(part, top, top + (bottom - top).max(16)), 90));
        let composed = line::parts(&edges, line.composed()).into_iter().map(|part| (place(part, bottom - 2, bottom), 255));
        std::iter::once(caret).chain(selected).chain(composed).collect()
    }

    /// It fades in and out.
    fn caret_alpha(&self) -> u8 {
        let wave = (self.now as f64 / 400.0 * std::f64::consts::PI).sin();
        ((wave * 0.5 + 0.5) * 220.0) as u8
    }

    /// The words of a tip that is shown, for drawing it.
    pub(crate) fn shown_tip(&self) -> Option<String> {
        self.tip_text().filter(|_| self.tip_is_shown).map(|(text, _, _)| text)
    }

    pub(crate) fn typing_line(&self) -> Option<&Line> {
        self.typing.as_ref()
    }

    /// The buttons that float, for people who cannot see them: name, place, and whether it is on.
    pub fn readable(&self) -> Vec<(String, Rect, bool)> {
        let (Some(bar), Some(text)) = (self.text_bar(), self.drawings.typing()) else { return Vec::new() };
        let is_on = |button: Button| match button {
            Button::Bold => text.bold,
            Button::Italic => text.italic,
            Button::Outline => text.outline,
            Button::Shadow => text.shadow,
            Button::Background => text.background,
            _ => false,
        };
        bar.buttons.iter().map(|(button, place)| (self.word(button.tip()), *place, is_on(*button))).collect()
    }
}

/// Above or below a button, in its middle.
pub(crate) fn tip_area(look: &Look, (w, h): (i32, i32), button: Rect, above: bool, window: Rect) -> Rect {
    let gap = look.px(8);
    let keep = |v: i32, from: i32, to: i32| v.clamp(from + 4, (from + 4).max(to - 4));
    let y = if above { button.y - h - gap } else { button.bottom() + gap };
    Rect::new(keep(button.x + (button.w - w) / 2, window.x, window.right() - w), keep(y, window.y, window.bottom() - h), w, h)
}

/// The arrows point away from the middle, also when it is turned.
fn corner_cursor(middle: (f32, f32), handle: (f32, f32)) -> Cursor {
    let angle = (handle.1 - middle.1).atan2(handle.0 - middle.0).to_degrees().rem_euclid(180.0);
    match angle {
        a if a < 22.5 => Cursor::Sideways,
        a if a < 67.5 => Cursor::Falling,
        a if a < 112.5 => Cursor::UpAndDown,
        a if a < 157.5 => Cursor::Rising,
        _ => Cursor::Sideways,
    }
}
