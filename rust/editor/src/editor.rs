//! Everything in the window of the editor: the picture with a [`Board`] on it, the tools above and the buttons below.
//! The window itself, other windows and the clipboard belong to the caller. As in `RegionOverlayForm.Editor*.cs`.

use crate::bars::{self, button_at, Below, Button, State, Tools};
use crate::board::{self, tip_area, Board, Cursor, Mouse, MouseButton, Options, SharedFonts, What, Words};
use crate::crop::{Crop, Ratio};
use crate::ink::Ink;
use crate::keys;
use crate::menu::{Entry, Menu};
use crate::pictures::{self, fit, Turn};
use crate::show::{renew, Colors, Shares};
use crate::toolset;
use oddsnap_core::area::{BOTTOM, INSIDE, LEFT, RIGHT, TOP};
use oddsnap_core::canvas::Canvas;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::labels;
use oddsnap_core::look::{Color, Look, DIM, FRAME_EDGE, FRAME_LINE};
use oddsnap_core::region::Region;
use oddsnap_core::tools::{Kind as ItemKind, Tool as Item, ALL};
use oddsnap_drawing::{shown_scale, Backdrop, Document, Drawing, Drawings, Kind, Modifiers, Picture, Sight, Tool, View};
use serde_json::Value;
use std::sync::Arc;

type P = (f32, f32);

const STEP: f32 = 1.25;
const CLOSEST: f32 = 16.0;
const PADDING: i32 = 24;
const TIP_DELAY: u64 = 80;
/// How large a handle around a crop is for the mouse.
const HANDLE_REACH: i32 = 22;

/// The picture as it is saved.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub picture: Image,
    /// The same with the drawings apart. It has the original file it was opened with, unless something was blacked out or
    /// this is a new file.
    pub document: Document,
    pub blacked_out: bool,
    pub as_new: bool,
}

/// What a window for choosing a background needs.
#[derive(Clone, Debug, PartialEq)]
pub struct BackgroundQuestion {
    /// With all drawings, to show what it will look like.
    pub preview: Image,
    /// The background has to be made around this one. What was blacked out cannot be seen in it.
    pub plain: Image,
    /// The one it has now.
    pub look: Option<Value>,
}

/// A background around `BackgroundQuestion::plain`.
#[derive(Clone, Debug, PartialEq)]
pub struct Background {
    pub picture: Image,
    pub look: Value,
    /// Where the plain picture is on it.
    pub placement: Rect,
}

/// What only the caller can do.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    CopyText(String),
    /// Give the text of the clipboard to `text`.
    PasteText,
    /// Show it and call `menu_chosen`.
    Menu(Menu),
    Copy(Image),
    Print(Image),
    Pdf(Image),
    Pin(Image),
    /// The editor waits for `saved`.
    Save(Box<Saved>),
    /// The size in pixels it has. The editor waits for `size_chosen`.
    Size(i32, i32),
    /// The editor waits for `background_chosen`.
    Background(Box<BackgroundQuestion>),
    /// Give the picture of the clipboard to `add_on_top` or `add_beside`.
    PasteOnTop,
    PasteBeside,
    /// The same with a file that the user picks.
    FileOnTop,
    FileBeside,
    /// Whether changes may be lost. The editor waits for `discard_chosen`.
    Discard,
    Close,
    /// Close, and put the original file back.
    Restore,
}

#[derive(Clone, Debug, Default, PartialEq)]
#[must_use = "something would not be drawn again"]
pub struct Change {
    /// The part of the window that looks different.
    pub redraw: Rect,
    pub ask: Option<Ask>,
    /// False when a key was not for the editor. After one that was, its letter is not typed.
    pub taken: bool,
}

pub struct Settings {
    pub options: Options,
    pub look: Look,
    /// The system has a theme with high contrast.
    pub has_contrast: bool,
    /// It is a file already, so saving can replace it or make a new one.
    pub can_save_as_new: bool,
    /// The file as it was before its first change is still there.
    pub can_restore: bool,
}

/// What is under everything else that floats.
#[derive(Clone, Debug, PartialEq)]
struct Piece {
    area: Region,
    sign: String,
}

pub struct Editor {
    pub(crate) board: Board,
    look: Look,
    has_contrast: bool,
    can_save_as_new: bool,
    can_restore: bool,
    /// The file it was opened from. What is not shown is saved again.
    opened: Document,
    size: (i32, i32),
    /// The window without the buttons below.
    pub(crate) room: Rect,
    tools: Tools,
    below: Below,
    /// How much larger the canvas is shown to show all of it.
    fit: f32,
    /// The picture, tools and buttons are not part of it.
    shown: Image,
    canvas: Arc<Image>,
    crop: Crop,
    /// Where the hand took the picture, and where that was.
    pan: Option<(Point, P)>,
    space_is_down: bool,
    pointer: Option<Point>,
    hovered: Option<Button>,
    hovered_since: u64,
    tip_is_shown: bool,
    /// It was clicked, so its name is known.
    tip_is_done: bool,
    pressed: Option<Button>,
    focused: Option<Button>,
    waits: bool,
    now: u64,
    pieces: Vec<Piece>,
    /// Where the light part was when the pieces were made.
    was_cropped: Option<Rect>,
    /// What changed since the last `draw`, and what that drew. The window is known by where its pixels are.
    due: Region,
    drawn: Region,
    window: (usize, usize),
    shares: Option<Shares>,
    /// What `finish` changed and nobody has drawn yet.
    owed: Rect,
}

/// How large the inside of the window should be when it opens, in a screen without its taskbar.
pub fn opening_size(picture: (i32, i32), screen: (i32, i32), title: i32, look: &Look, fonts: &SharedFonts, words: &Words) -> (i32, i32) {
    let below = look.px(bars::BOTTOM_HEIGHT);
    let (padding, above) = (look.px(PADDING), space_above(look));
    let buttons = Below::new(look, &mut *fonts.borrow_mut(), &**words, true, (screen.0, 0)).needed;
    let largest = ((f64::from(screen.0) * 0.92) as i32, (f64::from(screen.1) * 0.94) as i32 - below - title);
    let shown = fit(picture, ((largest.0 - padding * 2).max(1), (largest.1 - above - padding).max(1)));
    // On a small screen, long words on the buttons can need more than the usual part of it.
    let widest = largest.0.max(buttons.min(screen.0));
    let width = (shown.0 + padding * 2).max(buttons).max(look.px(940)).min(widest);
    let height = (shown.1.max(look.px(260)) + padding + above).min(largest.1);
    (width, height + below)
}

fn space_above(look: &Look) -> i32 {
    look.px(bars::TOP_MARGIN) + look.px(bars::TOOLS_HEIGHT) + look.px(PADDING)
}

/// Shows the whole picture, but never larger than it is. `shown` is the size of the canvas, and `scale` how
/// many pixels of the picture one of it is.
pub fn fit_zoom(shown: (i32, i32), scale: f32, room: (f32, f32)) -> f32 {
    let (w, h) = (shown.0 as f32, shown.1 as f32);
    let zoom = (room.0 / w).min(room.1 / h).min(scale);
    // The size on the canvas is in whole pixels, so it can be just off.
    if (zoom - 1.0).abs() * w.max(h) < 1.5 { 1.0 } else { zoom.clamp(0.02, CLOSEST) }
}

impl Editor {
    /// `size` is the inside of the window. A picture without drawings is `Document::new(picture, Vec::new())`.
    pub fn new(document: Document, size: (i32, i32), settings: Settings, seed: i32) -> Self {
        let Settings { mut options, look, has_contrast, can_save_as_new, can_restore } = settings;
        options.in_editor = true;
        // The letters are for cropping too, and for nothing else that captures.
        let is_on = |item: &Item| options.tools.iter().any(|tool| tool.id == item.id);
        options.tools = ALL.iter().filter(|item| item.id == "rect" || item.kind == ItemKind::Drawing && is_on(item)).copied().collect();
        // For opening the drawings the board needs to know the fonts, and for the board there has to be a picture.
        let real = Arc::new(document.picture.image.clone());
        let mut board = Board::new(real.clone(), Rect::new(0, 0, size.0, size.1), look, options, seed);
        board.view.cuts_shrink = true;
        let mut editor = Self {
            canvas: real.clone(),
            board,
            look,
            has_contrast,
            can_save_as_new,
            can_restore,
            opened: Document { drawings: Vec::new(), ..document.clone() },
            size,
            room: Rect::EMPTY,
            tools: Tools::default(),
            below: Below::default(),
            fit: 1.0,
            shown: Image { pixels: Vec::new(), width: 0, height: 0 },
            crop: Crop::default(),
            pan: None,
            space_is_down: false,
            pointer: None,
            hovered: None,
            hovered_since: 0,
            tip_is_shown: false,
            tip_is_done: false,
            pressed: None,
            focused: None,
            waits: false,
            now: 0,
            pieces: Vec::new(), owed: Rect::EMPTY, was_cropped: None, due: Region::default(), drawn: Region::default(), window: (0, 0), shares: None,
        };
        editor.place_bars();
        let canvas = editor.canvas_for(&real);
        let area = Rect::new(0, 0, canvas.width, canvas.height);
        let view = View { picture_scale: shown_scale(&real, &canvas), ..editor.board.view };
        let drawings = editor.board.with_fonts(|fonts| Drawings::open(&document, Some((canvas, area)), seed, &view, fonts));
        editor.board.set_drawings(drawings, real);
        let _ = editor.board.choose_tool(if document.drawings.is_empty() { "arrow" } else { "select" });
        let _ = editor.fit_window();
        editor
    }

    // What the caller asks

    pub fn board(&self) -> &Board {
        &self.board
    }

    /// The inside of the window.
    pub fn size(&self) -> (i32, i32) {
        self.size
    }

    /// The English title of the window.
    pub fn title() -> &'static str {
        "Edit picture"
    }

    /// The smallest the inside of the window may be.
    pub fn smallest(&self) -> (i32, i32) {
        let look = &self.look;
        (self.below.needed, space_above(look) + look.px(PADDING) + look.px(bars::BOTTOM_HEIGHT) + look.px(240))
    }

    /// Whether closing would lose something.
    pub fn has_changes(&self) -> bool {
        self.board.drawings.can_undo()
    }

    /// It takes no input until its question is answered.
    pub fn waits(&self) -> bool {
        self.waits
    }

    /// Compared to the real pixels of the picture.
    pub fn percent(&self) -> i32 {
        (100.0 * f64::from(self.board.sight.zoom) / f64::from(self.board.view.picture_scale)).round_ties_even() as i32
    }

    pub fn settings(&self) -> Vec<(&'static str, Value)> {
        self.board.settings()
    }

    /// The finished picture.
    pub fn rendered(&self) -> Image {
        self.rendered_on(self.board.real(), Point::default())
    }

    fn rendered_on(&self, picture: Arc<Image>, placement: Point) -> Image {
        self.board.with_fonts(|fonts| self.board.drawings.rendered_on(picture, placement, &self.board.view, fonts))
    }

    /// In how many milliseconds `tick` should be called, if anything moves on its own.
    pub fn next_tick(&self) -> Option<u64> {
        let tip = self.hovered.filter(|_| !self.tip_is_shown && !self.tip_is_done && !self.waits).map(|_| TIP_DELAY.saturating_sub(self.now.saturating_sub(self.hovered_since)).max(1));
        tip.into_iter().chain(self.board.next_tick()).min()
    }

    /// All buttons for people who cannot see them: name, place, whether it is on, and whether it can be used.
    pub fn readable(&self) -> Vec<(String, Rect, bool, bool)> {
        let state = self.state();
        let own = self.tools.buttons.iter().chain(&self.below.buttons).map(|(button, place)| {
            let is_on = matches!(button, Button::Tool(tool) if tool.id == self.board.tool());
            (self.board.word(button.name().0), *place, is_on, state.is_enabled(*button))
        });
        own.chain(self.board.readable().into_iter().map(|(name, place, is_on)| (name, place, is_on, true))).collect()
    }

    /// The button that the keyboard is on.
    pub fn focused_place(&self) -> Option<Rect> {
        self.below.buttons.iter().find(|(button, _)| self.focused == Some(*button)).map(|(_, place)| *place)
    }

    // Where everything is

    fn place_bars(&mut self) {
        let (look, size) = (self.look, self.size);
        self.room = Rect::new(0, 0, size.0, (size.1 - look.px(bars::BOTTOM_HEIGHT)).max(1));
        self.tools = Tools::new(&look, &self.board.options.tools, self.room);
        let words = self.board.options.words.clone();
        self.below = self.board.with_fonts(|fonts| Below::new(&look, fonts, &*words, self.can_save_as_new, size));
        self.board.set_window(self.room);
        // All of the window is drawn again after this.
        let _ = self.board.set_bar(self.tools.area, oddsnap_core::bar::Side::Top, self.tools.place_of(Button::Color), self.room);
        self.shown = Image { pixels: vec![0; self.room.w.max(0) as usize * self.room.h as usize], width: self.room.w.max(0), height: self.room.h };
    }

    /// Between the tools and the buttons.
    fn picture_room(&self) -> (f32, f32, f32, f32) {
        let (padding, above) = (self.look.px(PADDING), space_above(&self.look));
        (padding as f32, above as f32, (self.room.w - padding * 2).max(1) as f32, (self.room.h - above - padding).max(1) as f32)
    }

    fn middle(&self) -> P {
        let (x, y, w, h) = self.picture_room();
        (x + w / 2.0, y + h / 2.0)
    }

    /// Drawings are made on this one: as large as there is room for.
    fn canvas_for(&self, real: &Arc<Image>) -> Arc<Image> {
        let (_, _, w, h) = self.picture_room();
        let size = fit((real.width, real.height), (w as i32, h as i32));
        if size == (real.width, real.height) { real.clone() } else { Arc::new(pictures::resized(real, size.0, size.1)) }
    }

    /// Where the picture is in the window.
    fn place(&self) -> Rect {
        let (sight, (w, h)) = (self.board.sight, self.size_at(self.board.sight.zoom));
        let round = |v: f32| v.round_ties_even() as i32;
        Rect::new(round(sight.at.0), round(sight.at.1), round(w).max(1), round(h).max(1))
    }

    /// How large the picture is in the window. The canvas is in whole pixels, so its size is not exact enough for this.
    fn size_at(&self, zoom: f32) -> P {
        let (real, scale) = (self.board.real(), zoom / self.board.view.picture_scale);
        (real.width as f32 * scale, real.height as f32 * scale)
    }

    // Zooming and moving around

    fn fit_now(&self) -> f32 {
        let (canvas, (_, _, w, h)) = (self.board.drawings.picture(), self.picture_room());
        fit_zoom((canvas.width, canvas.height), self.board.view.picture_scale, (w, h))
    }

    /// Shows the whole picture.
    pub fn fit_window(&mut self) -> Change {
        self.fit = self.fit_now();
        self.look_at(self.fit, (0.0, 0.0));
        self.everything(None)
    }

    /// Larger or smaller around a point of the window, or around the middle.
    pub fn zoom(&mut self, larger: bool, around: Option<Point>) -> Change {
        let around = around.map_or(self.middle(), |p| (p.x as f32, p.y as f32));
        let before = self.board.sight;
        let mut zoom = (before.zoom * if larger { STEP } else { 1.0 / STEP }).clamp(self.fit.min(CLOSEST), CLOSEST);
        if (zoom / self.fit - 1.0).abs() < 0.02 {
            zoom = self.fit;
        }
        if zoom == before.zoom {
            return self.settle(board::Change { taken: true, ..Default::default() }, None);
        }
        // The point under the pointer stays there.
        let change = zoom / before.zoom;
        self.look_at(zoom, (around.0 - (around.0 - before.at.0) * change, around.1 - (around.1 - before.at.1) * change));
        self.everything(None)
    }

    fn look_at(&mut self, zoom: f32, at: P) {
        let (middle, (w, h)) = (self.middle(), self.size_at(zoom));
        let at = if zoom <= self.fit {
            ((middle.0 - w / 2.0).round_ties_even(), (middle.1 - h / 2.0).round_ties_even())
        } else {
            // Always keep part of the picture in the middle of the window.
            (at.0.clamp(middle.0 - w, middle.0), at.1.clamp(middle.1 - h, middle.1))
        };
        self.board.press_only_closes = zoom != 1.0;
        // Whoever looks somewhere else draws everything again.
        let _ = self.board.set_sight(Sight { zoom, at });
    }

    fn is_zoomed_in(&self) -> bool {
        self.board.sight.zoom > self.fit
    }

    // What the caller tells

    /// The inside of the window has another size: the picture follows, unless it was zoomed in on.
    pub fn resize(&mut self, width: i32, height: i32) -> Change {
        let showed_all = !self.is_zoomed_in();
        self.size = (width.max(1), height.max(1));
        self.place_bars();
        self.fit = self.fit_now();
        let sight = self.board.sight;
        let zoom = if showed_all { self.fit } else { sight.zoom.max(self.fit) };
        self.look_at(zoom, sight.at);
        self.everything(None)
    }

    /// The colors of the system changed, or the window is on another monitor.
    pub fn set_look(&mut self, look: Look, has_contrast: bool) -> Change {
        (self.look, self.has_contrast) = (look, has_contrast);
        let _ = self.board.set_look(look);
        self.resize(self.size.0, self.size.1)
    }

    /// A shape for crops, like (16, 9). None is any.
    pub fn set_crop_ratio(&mut self, ratio: Option<Ratio>) {
        self.crop.ratio = ratio;
    }

    /// Crops get handles and wait for Enter or a double click. Otherwise letting go of the button crops.
    pub fn set_crop_stays(&mut self, stays: bool) {
        self.crop.stays = stays;
    }

    pub fn tick(&mut self, now: u64) -> Change {
        self.now = now;
        let change = self.board.tick(now);
        self.settle(change, None)
    }

    /// Letters that were typed, or the text of the clipboard.
    pub fn text(&mut self, text: &str) -> Change {
        if self.waits {
            return Change::default();
        }
        let change = self.board.text(text);
        self.settle(change, None)
    }

    /// Letters that are still being put together.
    pub fn compose(&mut self, text: &str, caret: usize) -> Change {
        if self.waits {
            return Change::default();
        }
        let change = self.board.compose(text, caret);
        self.settle(change, None)
    }

    /// For a color that was picked from the screen.
    pub fn set_color(&mut self, color: Color, now: u64) -> Change {
        self.now = now;
        let change = self.board.set_color(color, now);
        self.settle(change, None)
    }

    // Answers

    /// Closes the window, or gives it back to try again.
    pub fn saved(&mut self, is_saved: bool) -> Change {
        self.waits = false;
        self.ask(is_saved.then_some(Ask::Close))
    }

    /// None when it stays as large as it is.
    pub fn size_chosen(&mut self, size: Option<(i32, i32)>) -> Change {
        self.waits = false;
        let real = self.board.real();
        let Some(size) = size.map(|(w, h)| (w.clamp(1, pictures::LARGEST), h.clamp(1, pictures::LARGEST))).filter(|size| *size != (real.width, real.height)) else {
            return self.ask(None);
        };
        self.finish();
        let (x, y) = (size.0 as f32 / real.width as f32, size.1 as f32 / real.height as f32);
        self.set_picture(pictures::resized(&real, size.0, size.1), &|p| (p.0 * x, p.1 * y), x, None, None);
        self.everything(None)
    }

    /// None to leave it as it is.
    pub fn background_chosen(&mut self, background: Option<Background>) -> Change {
        self.waits = false;
        let Some(new) = background else { return self.ask(None) };
        let (from, (plain, rest)) = (self.backdrop_start(), self.baked());
        let to = new.placement;
        let backdrop = Backdrop {
            picture: Arc::new(Picture { image: plain, per_meter: self.opened.picture.per_meter }),
            look: new.look,
            placement: to,
            whole: (new.picture.width, new.picture.height),
        };
        let map = |p: P| (p.0 - from.0 + to.x as f32, p.1 - from.1 + to.y as f32);
        self.set_picture(new.picture, &map, 1.0, Some(rest), Some(backdrop));
        self.everything(None)
    }

    /// The other answer: without any.
    pub fn background_removed(&mut self) -> Change {
        self.waits = false;
        let Some(before) = self.board.drawings.backdrop().map(|backdrop| backdrop.picture.image.clone()) else { return self.ask(None) };
        let from = self.backdrop_start();
        self.set_picture(before, &|p| (p.0 - from.0, p.1 - from.1), 1.0, None, None);
        self.everything(None)
    }

    pub fn discard_chosen(&mut self, discards: bool) -> Change {
        self.waits = false;
        self.ask(discards.then_some(Ask::Close))
    }

    /// The user wants to close the window.
    pub fn close(&mut self) -> Change {
        if self.waits {
            return Change::default();
        }
        self.finish();
        self.waits = self.has_changes();
        self.ask(Some(if self.waits { Ask::Discard } else { Ask::Close }))
    }

    // Changing the whole picture

    fn backdrop_start(&self) -> P {
        self.board.drawings.backdrop().map_or((0.0, 0.0), |backdrop| (backdrop.placement.x as f32, backdrop.placement.y as f32))
    }

    /// The picture without its background, with what was blacked out as a part of it, and the other drawings.
    fn baked(&self) -> (Image, Vec<Arc<Drawing>>) {
        let (drawings, view, real) = (&self.board.drawings, &self.board.view, self.board.real());
        let picture = drawings.backdrop().map_or(&*real, |backdrop| &backdrop.picture.image);
        self.board.with_fonts(|fonts| drawings.baked(picture, view, fonts))
    }

    /// `map` says where a pixel of the picture ends up on the next one, and `scale` how much larger things get.
    fn set_picture(&mut self, next: Image, map: &dyn Fn(P) -> P, scale: f32, list: Option<Vec<Arc<Drawing>>>, backdrop: Option<Backdrop>) {
        let next = Arc::new(next);
        let canvas = self.canvas_for(&next);
        let (from, to) = (self.board.view.picture_scale, 1.0 / shown_scale(&next, &canvas));
        let on_canvas = |p: P| {
            let p = map((p.0 * from, p.1 * from));
            (p.0 * to, p.1 * to)
        };
        let (area, view, fonts) = (Rect::new(0, 0, canvas.width, canvas.height), self.board.view, self.board.options.fonts.clone());
        self.board.drawings.change_picture(canvas, area, &on_canvas, from * scale * to, list, backdrop, &view, &mut *fonts.borrow_mut());
        self.board.pair(next);
    }

    /// Everything on the picture turns too.
    pub fn turn(&mut self, turn: Turn) -> Change {
        self.finish();
        let real = self.board.real();
        let size = (real.width as f32, real.height as f32);
        let turned = |drawing: &Arc<Drawing>| match &drawing.kind {
            Kind::Image { rect, picture, opacity } => {
                let image = turn.picture(&picture.image);
                let kind = Kind::Image { rect: *rect, picture: Arc::new(Picture { image, ..Picture::clone(picture) }), opacity: *opacity };
                Arc::new(Drawing { kind, ..Drawing::clone(drawing) })
            }
            _ => drawing.clone(),
        };
        let list = self.board.drawings.list().iter().map(turned).collect();
        self.set_picture(turn.picture(&real), &|p| turn.point(p, size), 1.0, Some(list), None);
        self.keep_texts_inside();
        self.everything(None)
    }

    /// Text stays upright, so next to an edge it may not fit where it was.
    fn keep_texts_inside(&mut self) {
        let (drawings, view, area) = (&self.board.drawings, &self.board.view, self.board.drawings.area());
        let inside = |at: i32, size: i32, from: i32, to: i32| at.clamp(from, from.max(to - size)) - at;
        let moved: Vec<_> = self.board.with_fonts(|fonts| {
            let list = drawings.list().iter().map(|drawing| match drawing.kind {
                Kind::Text(_) => {
                    let bounds = drawings.bounds(drawing, view, fonts);
                    Arc::new(drawing.moved(inside(bounds.x, bounds.w, area.x, area.right()), inside(bounds.y, bounds.h, area.y, area.bottom())))
                }
                _ => drawing.clone(),
            });
            list.collect()
        });
        self.board.drawings.amend(|list| *list = moved);
    }

    fn crop_to(&mut self, area: Rect) {
        let real = self.board.real();
        let scale = self.board.view.picture_scale;
        let small = |v: i32| v as f32 / scale;
        let part = Rect::edges(small(area.x).floor() as i32, small(area.y).floor() as i32, small(area.right()).ceil() as i32, small(area.bottom()).ceil() as i32);
        let list = self.board.with_fonts(|fonts| self.board.drawings.within(part, &self.board.view, fonts));
        self.set_picture(pictures::part(&real, area), &|p| (p.0 - area.x as f32, p.1 - area.y as f32), 1.0, Some(list), None);
    }

    /// A picture from the clipboard or a file, where it can be moved and resized.
    pub fn add_on_top(&mut self, picture: Image) -> Change {
        if self.waits || picture.width < 1 || picture.height < 1 {
            return Change::default();
        }
        self.finish();
        let view = self.board.view;
        let change = self.board.choose_tool("select");
        self.owed = self.owed.union(change.redraw);
        self.board.drawings.add_picture(Picture { image: picture, per_meter: None }, &view);
        self.ask(None)
    }

    /// At the same height on the right.
    pub fn add_beside(&mut self, picture: Image) -> Change {
        if self.waits || picture.width < 1 || picture.height < 1 {
            return Change::default();
        }
        self.finish();
        self.set_picture(pictures::beside(&self.board.real(), &picture), &|p| p, 1.0, None, None);
        self.everything(None)
    }

    // Buttons and menus

    fn state(&self) -> State {
        let (drawings, zoom) = (&self.board.drawings, self.board.sight.zoom);
        State { can_undo: drawings.can_undo(), can_redo: drawings.can_redo(), can_zoom_out: zoom > self.fit, can_zoom_in: zoom < CLOSEST, percent: self.percent() }
    }

    /// As if it was clicked. Also for programs that read the screen.
    pub fn press_button(&mut self, button: Button) -> Change {
        if self.waits || !self.state().is_enabled(button) {
            return Change::default();
        }
        match button {
            Button::Tool(tool) => self.choose_tool(tool.id),
            Button::More => self.ask(Some(Ask::Menu(self.more_menu()))),
            Button::Color => {
                self.crop.forget();
                let change = self.board.toggle_colors();
                self.settle(change, None)
            }
            Button::Undo | Button::Redo => {
                self.crop.forget();
                let change = self.board.undo(button == Button::Redo);
                self.settle(change, None)
            }
            Button::Turn => self.ask(Some(self.button_menu(button, &TURNS))),
            Button::AddPicture => self.ask(Some(self.button_menu(button, &ADDS))),
            Button::Resize => {
                self.finish();
                self.waits = true;
                let real = self.board.real();
                self.ask(Some(Ask::Size(real.width, real.height)))
            }
            Button::Background => self.ask_background(),
            Button::ZoomOut | Button::ZoomIn => self.zoom(button == Button::ZoomIn, None),
            Button::Fit => self.fit_window(),
            Button::Copy => self.hand_over(Ask::Copy),
            Button::Print => self.hand_over(Ask::Print),
            Button::Pdf => self.hand_over(Ask::Pdf),
            Button::Pin => self.hand_over(Ask::Pin),
            Button::SaveAsNew => self.save(true),
            Button::Save => self.save(false),
        }
    }

    pub fn choose_tool(&mut self, id: &str) -> Change {
        self.crop.forget();
        let change = self.board.choose_tool(id);
        self.settle(change, None)
    }

    fn hand_over(&mut self, how: fn(Image) -> Ask) -> Change {
        self.finish();
        let picture = self.rendered();
        self.ask(Some(how(picture)))
    }

    fn ask_background(&mut self) -> Change {
        self.finish();
        let backdrop = self.board.drawings.backdrop();
        let look = backdrop.map(|backdrop| backdrop.look.clone());
        let preview = match backdrop {
            Some(backdrop) => {
                let at = Point { x: backdrop.placement.x, y: backdrop.placement.y };
                self.rendered_on(Arc::new(backdrop.picture.image.clone()), at)
            }
            None => self.rendered(),
        };
        self.waits = true;
        let question = BackgroundQuestion { preview, plain: self.baked().0, look };
        self.ask(Some(Ask::Background(Box::new(question))))
    }

    pub fn save(&mut self, as_new: bool) -> Change {
        if self.waits {
            return Change::default();
        }
        self.finish();
        let as_new = as_new && self.can_save_as_new;
        let blacked_out = self.board.drawings.has_blackout();
        let made = self.board.with_fonts(|fonts| self.board.drawings.document(Some(&self.board.real()), &self.board.view, fonts));
        let document = Document {
            picture: Picture { per_meter: self.opened.picture.per_meter, ..made.picture },
            original: self.opened.original.clone().filter(|_| !as_new && !blacked_out),
            saved_as: self.opened.saved_as.clone().filter(|_| !as_new),
            other: self.opened.other.clone(),
            ..made
        };
        self.waits = true;
        self.ask(Some(Ask::Save(Box::new(Saved { picture: self.rendered(), document, blacked_out, as_new }))))
    }

    fn entry(&self, (id, label, shortcut): (&'static str, &str, &str)) -> Entry {
        let is_enabled = id != "see-through" || self.board.drawings.selected().is_some_and(|selected| matches!(selected.kind, Kind::Image { .. }));
        Entry { is_enabled, ..Entry::new(id, self.board.word(label), shortcut) }
    }

    fn button_menu(&self, button: Button, entries: &[(&'static str, &str, &str)]) -> Ask {
        let place = self.below.place_of(button);
        Ask::Menu(Menu { at: Point { x: place.x, y: place.y }, is_above: true, entries: entries.iter().map(|entry| self.entry(*entry)).collect() })
    }

    /// The tools that did not fit. The menu ends where the button does.
    fn more_menu(&self) -> Menu {
        let place = self.tools.place_of(Button::More);
        let entry = |tool: &Item| {
            let letter = toolset::letter(tool.id).map(String::from);
            let keys = letter.into_iter().chain(toolset::shortcut_of(tool, &self.board.options.shortcuts)).collect::<Vec<_>>().join(", ");
            let label = self.board.word(Button::Tool(*tool).name().0);
            let is_chosen = tool.id == self.board.tool();
            Entry { id: tool.id, label, shortcut: keys, icon: Some(oddsnap_core::tools::icon_of(tool.id)), is_chosen, is_enabled: true, starts_group: false }
        };
        Menu { at: Point { x: place.x, y: self.tools.area.bottom() + self.look.px(8) }, is_above: false, entries: self.tools.rest.iter().map(entry).collect() }
    }

    fn picture_menu(&self, at: Point) -> Menu {
        let entries = PICTURE.iter().filter(|(id, _, _)| *id != "restore" || self.can_restore);
        Menu { at, is_above: false, entries: entries.map(|entry| self.entry(*entry)).collect() }
    }

    /// From any menu the editor asked for.
    pub fn menu_chosen(&mut self, id: &str) -> Change {
        if self.waits {
            return Change::default();
        }
        match id {
            "turn-right" => self.turn(Turn::Right),
            "turn-left" => self.turn(Turn::Left),
            "flip-sideways" => self.turn(Turn::Sideways),
            "flip-upside-down" => self.turn(Turn::UpsideDown),
            "paste-on-top" => self.ask(Some(Ask::PasteOnTop)),
            "file-on-top" => self.ask(Some(Ask::FileOnTop)),
            "paste-beside" => self.ask(Some(Ask::PasteBeside)),
            "file-beside" => self.ask(Some(Ask::FileBeside)),
            "copy" => self.press_button(Button::Copy),
            "print" => self.press_button(Button::Print),
            "restore" => self.ask(Some(Ask::Restore)),
            _ if self.board.options.tools.iter().any(|tool| tool.id == id) => self.choose_tool(id),
            _ => {
                let change = self.board.menu_chosen(id);
                self.settle(change, None)
            }
        }
    }

    // The mouse

    pub fn mouse(&mut self, mouse: Mouse) -> Change {
        self.now = mouse.now;
        if self.waits {
            return Change::default();
        }
        let p = mouse.at;
        self.pointer = if matches!(mouse.what, What::Leave) { None } else { Some(p) };
        if let Some(change) = self.panned(&mouse) {
            return change;
        }
        let is_held = self.board.is_busy() || self.crop.is_dragging();
        let button = if is_held || self.pointer.is_none() { None } else { self.button_under(p) };
        if !matches!(mouse.what, What::Wheel(_)) {
            self.hover(button);
        }
        match mouse.what {
            What::Press(which, _) if button.is_some() || !is_held && self.is_on_bars(p) => {
                self.focused = None;
                (self.tip_is_shown, self.tip_is_done) = (false, true);
                self.pressed = button.filter(|_| which == MouseButton::Left);
                // The tools act right away, the buttons below when the mouse goes up.
                match self.pressed {
                    Some(tool @ (Button::Tool(_) | Button::More | Button::Color)) => {
                        self.pressed = None;
                        self.press_button(tool)
                    }
                    _ => self.ask(None),
                }
            }
            What::Release(MouseButton::Left) if self.pressed.is_some() => {
                let pressed = self.pressed.take();
                match button.filter(|button| pressed == Some(*button)) {
                    Some(button) => self.press_button(button),
                    None => self.ask(None),
                }
            }
            What::Press(MouseButton::Left, clicks) => self.press_picture(mouse, clicks),
            What::Move if self.crop.is_dragging() => self.drag_crop(mouse),
            What::Release(MouseButton::Left) if self.crop.is_dragging() => {
                let change = self.drag_crop(mouse);
                self.owed = self.owed.union(change.redraw);
                if let Some(area) = self.crop.release(self.whole(), self.crop_reach()) {
                    self.crop_to(area);
                }
                self.ask(None)
            }
            What::Wheel(away) => {
                let change = self.board.mouse(mouse);
                if change.taken || self.board.is_typing() || is_held {
                    return self.settle(change, None);
                }
                self.zoom(away, Some(p))
            }
            What::Move if self.below.area.contains(p) => {
                let change = self.board.mouse(Mouse { what: What::Leave, ..mouse });
                self.settle(change, None)
            }
            _ => {
                self.focused = None;
                let change = self.board.mouse(mouse);
                self.settle(change, None)
            }
        }
    }

    fn is_on_bars(&self, p: Point) -> bool {
        self.below.area.contains(p) || self.tools.area.contains(p) && !self.board.popup_area().contains(p) && !self.board.text_bar().is_some_and(|bar| bar.area.contains(p))
    }

    fn button_under(&self, p: Point) -> Option<Button> {
        if !self.is_on_bars(p) {
            return None;
        }
        button_at(&self.tools.buttons, p).or_else(|| button_at(&self.below.buttons, p)).filter(|button| self.state().is_enabled(*button))
    }

    fn hover(&mut self, button: Option<Button>) {
        if button != self.hovered {
            self.hovered = button;
            self.hovered_since = self.now;
            (self.tip_is_shown, self.tip_is_done) = (false, false);
        }
    }

    /// Moving the picture around in the window, with the middle button or with Space.
    fn panned(&mut self, mouse: &Mouse) -> Option<Change> {
        match (mouse.what, self.pan) {
            (What::Press(button, _), None) => {
                let is_pan = button == MouseButton::Middle || button == MouseButton::Left && self.space_is_down;
                if !is_pan || !self.is_zoomed_in() || self.board.is_busy() || self.crop.is_dragging() || self.is_on_bars(mouse.at) {
                    return None;
                }
                self.pan = Some((mouse.at, self.board.sight.at));
                Some(self.ask(None))
            }
            (What::Move, Some((from, at))) => {
                self.look_at(self.board.sight.zoom, (at.0 + (mouse.at.x - from.x) as f32, at.1 + (mouse.at.y - from.y) as f32));
                Some(self.everything(None))
            }
            (What::Release(_), Some(_)) => {
                self.pan = None;
                Some(self.ask(None))
            }
            (_, Some(_)) => Some(self.ask(None)),
            _ => None,
        }
    }

    fn press_picture(&mut self, mouse: Mouse, clicks: u32) -> Change {
        self.focused = None;
        let had_popup = self.board.is_open();
        let is_over_popup = self.board.is_over_ui(mouse.at);
        let change = self.board.mouse(mouse);
        let only_closed = had_popup && self.board.press_only_closes;
        if self.board.tool() == "rect" && !is_over_popup && !only_closed && !self.board.is_typing() {
            let (p, limits, reach) = (self.on_picture(mouse.at), self.whole(), self.crop_reach());
            if clicks == 2 && self.crop.is_adjusted() && self.crop.grip_at(p, limits, reach) == INSIDE {
                return self.finish_crop();
            }
            self.crop.press(p, limits, reach);
        }
        self.settle(change, None)
    }

    // Cropping

    fn whole(&self) -> Rect {
        let real = self.board.real();
        Rect::new(0, 0, real.width, real.height)
    }

    /// The closest edge between pixels of the picture.
    fn on_picture(&self, p: Point) -> Point {
        let (sight, scale) = (self.board.sight, self.board.view.picture_scale / self.board.sight.zoom);
        let on = |v: i32, start: f32| ((v as f32 - start) * scale).round_ties_even() as i32;
        Point { x: on(p.x, sight.at.0), y: on(p.y, sight.at.1) }
    }

    fn in_window(&self, area: Rect) -> Rect {
        let (sight, scale) = (self.board.sight, self.board.sight.zoom / self.board.view.picture_scale);
        let on = |v: i32, start: f32| (v as f32 * scale + start).round_ties_even() as i32;
        Rect::edges(on(area.x, sight.at.0), on(area.y, sight.at.1), on(area.right(), sight.at.0), on(area.bottom(), sight.at.1))
    }

    fn crop_reach(&self) -> i32 {
        (self.look.px(HANDLE_REACH) as f32 * self.board.view.picture_scale / self.board.sight.zoom).ceil() as i32
    }

    fn drag_crop(&mut self, mouse: Mouse) -> Change {
        let (p, limits) = (self.on_picture(mouse.at), self.whole());
        self.crop.drag(p, mouse.held.shift, limits);
        let change = self.board.mouse(Mouse { what: What::Move, ..mouse });
        self.settle(change, None)
    }

    fn finish_crop(&mut self) -> Change {
        if let Some(area) = self.crop.take() {
            self.crop_to(area);
        }
        self.ask(None)
    }

    /// The area that would stay, in the window, if it is large enough to see.
    fn cropped(&self) -> Option<Rect> {
        let area = self.crop.area;
        (area.w > 2 && area.h > 2).then(|| self.in_window(area))
    }

    /// Where its size is written, and the second line of that.
    fn crop_label(&self) -> Option<(Rect, String)> {
        let chosen = self.cropped()?;
        let corner = Point { x: chosen.right(), y: chosen.bottom() };
        let at = self.pointer.filter(|_| self.crop.is_dragging()).unwrap_or(corner);
        let on = self.on_picture(at);
        let detail = format!("X {}  Y {}", on.x, on.y);
        let size = self.board.with_fonts(|fonts| labels::size_label(&self.look, fonts, self.crop.area, Some(&detail)));
        Some((labels::place(&self.look, at, chosen, size, self.room, 3, Rect::EMPTY), detail))
    }

    // Keys

    pub fn key_up(&mut self, code: u32) {
        if code == keys::SPACE {
            self.space_is_down = false;
        }
    }

    pub fn key(&mut self, code: u32, held: Modifiers, now: u64) -> Change {
        self.now = now;
        if self.waits {
            return Change { taken: true, ..Change::default() };
        }
        let is_free = !self.board.is_typing();
        let searches = self.board.wants_text() && self.board.is_open();
        if let Some(change) = self.focus_key(code, held, is_free && !searches) {
            return change;
        }
        match code {
            keys::ESCAPE => {
                self.crop.forget();
                let change = self.board.escape();
                return self.settle(change, None);
            }
            keys::ENTER if self.crop.is_adjusted() => return self.finish_crop(),
            keys::LEFT | keys::RIGHT | keys::UP | keys::DOWN if self.crop.is_adjusted() => {
                let step = if held.ctrl { 10 } else { 1 };
                let (x, y) = match code {
                    keys::LEFT => (-step, 0),
                    keys::RIGHT => (step, 0),
                    keys::UP => (0, -step),
                    _ => (0, step),
                };
                self.crop.nudge(x, y, held.shift, self.whole());
                return self.ask(None);
            }
            keys::SPACE if is_free && !held.ctrl && !searches => {
                self.space_is_down = true;
                return self.ask(None);
            }
            _ => {}
        }
        if held.ctrl && is_free {
            match code {
                keys::PLUS | keys::PAD_PLUS => return self.zoom(true, None),
                keys::MINUS | keys::PAD_MINUS => return self.zoom(false, None),
                keys::ZERO | keys::PAD_ZERO => return self.fit_window(),
                keys::V if !searches => return self.ask(Some(Ask::PasteOnTop)),
                keys::R if !searches => return self.turn(if held.shift { Turn::Left } else { Turn::Right }),
                keys::B if !searches => return self.press_button(Button::Background),
                keys::C if !searches => return self.press_button(Button::Copy),
                keys::P if !searches => return self.press_button(Button::Print),
                _ => {}
            }
        }
        // Both together write a letter on many keyboards.
        if held.ctrl && !held.alt && code == keys::S {
            return self.save(held.shift);
        }
        let tool = self.board.tool();
        let change = self.board.key(code, held, now);
        if self.board.tool() != tool || held.ctrl && change.taken {
            self.crop.forget();
        }
        self.settle(change, None)
    }

    /// Tab goes through the buttons below, for people without a mouse.
    fn focus_key(&mut self, code: u32, held: Modifiers, is_free: bool) -> Option<Change> {
        let state = self.state();
        let buttons: Vec<Button> = self.below.buttons.iter().map(|(button, _)| *button).filter(|button| state.is_enabled(*button)).collect();
        let places_emoji = self.board.drawings.tool() == Tool::Emoji;
        if code == keys::TAB && is_free && !held.ctrl && !places_emoji {
            let at = buttons.iter().position(|button| self.focused == Some(*button));
            self.focused = match (at, held.shift) {
                (None, false) => buttons.first(),
                (None, true) => buttons.last(),
                (Some(at), false) => buttons.get(at + 1),
                (Some(at), true) => at.checked_sub(1).and_then(|at| buttons.get(at)),
            }
            .copied();
            return Some(self.ask(None));
        }
        let focused = self.focused.take()?;
        Some(match code {
            keys::ENTER | keys::SPACE => self.press_button(focused),
            keys::ESCAPE => self.ask(None),
            _ => return None,
        })
    }

    // The pointer

    pub fn cursor(&self) -> Cursor {
        let Some(p) = self.pointer else { return Cursor::Arrow };
        if self.pan.is_some() {
            return Cursor::Move;
        }
        if !self.board.is_busy() && !self.crop.is_dragging() && self.is_on_bars(p) {
            return if self.button_under(p).is_some() { Cursor::Hand } else { Cursor::Arrow };
        }
        if self.crop.is_adjusted() && !self.board.is_over_ui(p) {
            return match self.crop.grip_at(self.on_picture(p), self.whole(), self.crop_reach()) {
                0 => Cursor::Cross,
                INSIDE => Cursor::Move,
                LEFT | RIGHT => Cursor::Sideways,
                TOP | BOTTOM => Cursor::UpAndDown,
                grip if grip == LEFT | TOP || grip == RIGHT | BOTTOM => Cursor::Falling,
                _ => Cursor::Rising,
            };
        }
        self.board.cursor().unwrap_or(Cursor::Cross)
    }

    // What changed

    /// Before the picture is used for something: what is half drawn goes, and what is typed belongs to it.
    pub(crate) fn finish(&mut self) {
        self.owed = self.owed.union(self.board.finish().redraw);
    }

    fn ask(&mut self, ask: Option<Ask>) -> Change {
        let change = self.board.settle(true, None);
        self.settle(change, ask)
    }

    /// After another part of the picture is seen.
    fn everything(&mut self, ask: Option<Ask>) -> Change {
        self.canvas = self.board.drawings.picture().clone();
        let change = self.board.settle(true, None);
        self.board.take_stale();
        let change = self.settle(change, ask);
        self.renew(self.room);
        Change { redraw: self.all_is_due(), ..change }
    }

    fn all_is_due(&mut self) -> Rect {
        let all = Rect::new(0, 0, self.size.0, self.size.1);
        self.due = all.into();
        all
    }

    pub(crate) fn renew(&mut self, area: Rect) {
        let place = self.place();
        renew(&mut self.shown, area, self.board.picture(), place, &self.look, &Colors::new(&self.look, self.has_contrast), &mut self.shares);
    }

    pub(crate) fn settle(&mut self, change: board::Change, ask: Option<Ask>) -> Change {
        let ask = ask.or(match change.wish {
            Some(board::Wish::CopyText(text)) => Some(Ask::CopyText(text)),
            Some(board::Wish::PasteText) => Some(Ask::PasteText),
            Some(board::Wish::Menu(menu)) => Some(Ask::Menu(menu)),
            Some(board::Wish::PictureMenu(at)) => Some(Ask::Menu(self.picture_menu(at))),
            Some(board::Wish::Tool(_) | board::Wish::Cancel) | None => None,
        });
        let owed = std::mem::replace(&mut self.owed, Rect::EMPTY);
        // A cut, or a step back to a picture with another size.
        if !Arc::ptr_eq(&self.canvas, self.board.drawings.picture()) {
            self.canvas = self.board.drawings.picture().clone();
            self.crop.forget();
            let _ = self.fit_window();
            return Change { redraw: self.all_is_due(), ask, taken: change.taken };
        }

        let mut changed = self.board.take_due();
        let told = change.redraw.union(owed);
        if changed.bounds().union(told) != changed.bounds() {
            changed.add(told);
        }
        self.board.take_stale().rows().parts().for_each(|part| self.renew(part));
        if self.hovered.is_some() && !self.tip_is_done && self.now.saturating_sub(self.hovered_since) >= TIP_DELAY {
            self.tip_is_shown = true;
        }
        let pieces = self.own_pieces();
        let gone = self.pieces.iter().filter(|piece| !pieces.contains(piece));
        let new = pieces.iter().filter(|piece| !self.pieces.contains(piece));
        gone.chain(new).for_each(|piece| changed.add_all(&piece.area));
        self.pieces = pieces;
        let cropped = self.cropped().filter(|_| self.crop_label().is_some());
        match (std::mem::replace(&mut self.was_cropped, cropped), cropped) {
            (before, now) if before == now => {}
            (Some(before), Some(now)) => changed.add_between(before, now, 0),
            _ => changed.add(self.room),
        }
        let changed = changed.within(Rect::new(0, 0, self.size.0, self.size.1));
        self.due.add_all(&changed);
        Change { redraw: changed.bounds(), ask, taken: change.taken }
    }

    fn own_pieces(&self) -> Vec<Piece> {
        let at = |button: Option<Button>, buttons: &[(Button, Rect)]| button.filter(|button| buttons.iter().any(|(other, _)| other == button));
        let mut pieces = vec![
            Piece { area: self.tools.area.into(), sign: format!("{} {:?} {:?} {}", self.board.tool(), at(self.hovered, &self.tools.buttons), self.board.color(), self.crop.is_dragging()) },
            Piece { area: self.below.area.into(), sign: format!("{:?} {:?} {:?} {:?}", self.state(), at(self.hovered, &self.below.buttons), self.pressed, self.focused) },
        ];
        if let Some((text, area)) = self.tip() {
            pieces.push(Piece { area: area.into(), sign: text });
        }
        if let (Some(area), Some((label, detail))) = (self.cropped(), self.crop_label()) {
            // It gets dark around it everywhere, which `settle` knows.
            let reach = self.look.px(10) / 2 + 2;
            let mut parts = Region::default();
            area.grow(reach).around(area.grow(-reach)).into_iter().for_each(|part| parts.add(part));
            parts.add(label);
            pieces.push(Piece { area: parts, sign: format!("{area:?} {label:?} {detail} {}", self.crop.is_adjusted()) });
        }
        pieces
    }

    fn tip(&self) -> Option<(String, Rect)> {
        let button = self.hovered.filter(|_| self.tip_is_shown)?;
        let (label, shortcut) = button.name();
        let label = self.board.word(label);
        let text = match button {
            Button::Tool(tool) => self.board.tip_of(&tool, &label),
            _ if shortcut.is_empty() => label,
            _ => format!("{label} ({})", keys::shown(shortcut)),
        };
        let size = self.board.with_fonts(|fonts| labels::tip(&self.look, fonts, &text));
        let is_below = self.below.buttons.iter().any(|(other, _)| *other == button);
        let area = if is_below {
            tip_area(&self.look, size, self.below.place_of(button), true, Rect::new(0, 0, self.size.0, self.size.1))
        } else {
            labels::place_tip(&self.look, size, self.tools.place_of(button), self.tools.area, self.room)
        };
        Some((text, area))
    }

    // Drawing

    /// Draws a part of the window. `to` is all of it, with the size it was told.
    ///
    /// When it is the same window as the last time and `clip` is what the changes since then gave, only what really
    /// changed in it is drawn. `drawn` says what that was.
    pub fn draw(&mut self, to: &mut [u32], clip: Rect) {
        let (width, height) = self.size;
        let clip = clip.intersect(Rect::new(0, 0, width, height));
        let (due, window) = (std::mem::take(&mut self.due), (to.as_ptr() as usize, to.len()));
        let is_same = std::mem::replace(&mut self.window, window) == window;
        self.drawn = if is_same && due.bounds() == clip { due } else { clip.into() };
        let all = self.drawn.rows();
        let region = self.drawn.within(self.room);
        let seen = region.rows();
        for part in seen.parts() {
            for y in part.y..part.bottom() {
                let row = (y * width + part.x) as usize..(y * width + part.right()) as usize;
                to[row.clone()].copy_from_slice(&self.shown.pixels[row]);
            }
        }
        self.draw_crop(&mut Canvas::with_rows(to, width, height, &seen));

        let (look, color, chosen, hovered) = (self.look, self.board.color(), self.board.tool(), self.hovered);
        let fonts = self.board.options.fonts.clone();
        // They are out of the way while an area is dragged.
        if !self.crop.is_dragging() {
            let mut canvas = Canvas::with_rows(to, width, height, &all);
            let mut ink = Ink { to: &mut canvas, look: &look, fonts: &mut *fonts.borrow_mut(), icons: &mut self.board.icons };
            self.tools.draw(&mut ink, chosen, hovered, color);
        }
        self.board.draw(to, width, height, &seen);

        let (state, tip, words) = (self.state(), self.tip(), self.board.options.words.clone());
        let mut canvas = Canvas::with_rows(to, width, height, &all);
        let mut ink = Ink { to: &mut canvas, look: &look, fonts: &mut *fonts.borrow_mut(), icons: &mut self.board.icons };
        self.below.draw(&mut ink, &*words, &state, hovered, self.pressed, self.focused);
        if let Some((text, area)) = tip {
            labels::draw_tip(ink.to, &look, ink.fonts, &text, area);
        }
    }

    /// What `draw` changed last.
    pub fn drawn(&self) -> &Region {
        &self.drawn
    }

    fn draw_crop(&self, to: &mut Canvas) {
        let Some(area) = self.cropped() else { return };
        for part in self.room.around(area) {
            to.fill(part, DIM);
        }
        // Just outside, so nothing that stays is covered.
        let line = self.look.px(2);
        let outer = area.grow(line + 1);
        let (middle, inner) = (outer.grow(-1), outer.grow(-1 - line));
        outer.around(middle).into_iter().for_each(|part| to.fill(part, FRAME_EDGE));
        middle.around(inner).into_iter().for_each(|part| to.fill(part, FRAME_LINE));
        if self.crop.is_adjusted() {
            let size = self.look.px(10);
            for (x, y) in [(0, 0), (1, 0), (2, 0), (0, 1), (2, 1), (0, 2), (1, 2), (2, 2)] {
                let handle = Rect::new(area.x + area.w * x / 2 - size / 2, area.y + area.h * y / 2 - size / 2, size, size);
                to.fill_round(handle.grow(1), size as f32 / 2.0 + 1.0, FRAME_EDGE);
                to.fill_round(handle, size as f32 / 2.0, FRAME_LINE);
            }
        }
        if let Some((label, detail)) = self.crop_label() {
            self.board.with_fonts(|fonts| labels::draw_size(to, &self.look, fonts, self.crop.area, Some(&detail), label));
        }
    }
}

const TURNS: [(&str, &str, &str); 4] =
    [("turn-right", "Rotate right", "Ctrl+R"), ("turn-left", "Rotate left", "Ctrl+Shift+R"), ("flip-sideways", "Flip sideways", ""), ("flip-upside-down", "Flip upside down", "")];
const ADDS: [(&str, &str, &str); 5] = [
    ("paste-on-top", "Paste on top", "Ctrl+V"),
    ("file-on-top", "File on top...", ""),
    ("paste-beside", "Paste beside", ""),
    ("file-beside", "File beside...", ""),
    ("see-through", "See-through", ""),
];
const PICTURE: [(&str, &str, &str); 4] =
    [("copy", "Copy", "Ctrl+C"), ("paste-on-top", "Paste on top", "Ctrl+V"), ("print", "Print", "Ctrl+P"), ("restore", "Go back to original", "")];
