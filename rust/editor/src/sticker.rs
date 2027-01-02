//! Corrects a sticker: paints back what was cut off by mistake, and erases what should not be there. As in
//! `StickerEditorWindow.cs` and `StickerCanvas.cs`.

use crate::board::{Cursor, Mouse, MouseButton, What};
use crate::form::{Control, Event, Form, Id, Paint, Skin, EDGE, HEIGHT};
use crate::ink::{body, is_dark, secondary, Icons, Ink};
use crate::keys;
use crate::pane::{after, Dialog, Reaction};
use crate::show::{checkerboard, put};
use oddsnap_core::canvas::Canvas;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::Color;
use oddsnap_core::text::Style;
use oddsnap_drawing::Modifiers;
use oddsnap_stickers::Document;

type P = (f32, f32);

const SMALLEST_BRUSH: f64 = 6.0;
const LARGEST_BRUSH: f64 = 240.0;
const FIRST_BRUSH: f64 = 44.0;
const CLOSEST: f32 = 12.0;
const MOST_REMEMBERED: usize = 60;
/// How much is seen of what was cut away.
const FAINT: f32 = 0.22;
const TOOLS: i32 = 56;
const NOTE: i32 = 380;

const BRING_BACK: Id = ("bring back", 0);
const ERASE: Id = ("erase", 0);
const BRUSH: Id = ("brush", 0);
const FIT: Id = ("fit", 0);
const UNDO: Id = ("undo", 0);
const REDO: Id = ("redo", 0);
const OUTLINE: Id = ("outline", 0);
const SHADOW: Id = ("shadow", 0);
const SAVE: Id = ("save", 0);
const SAVE_AS_NEW: Id = ("save as new", 0);
const CANCEL: Id = ("cancel", 0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StickerAsk {
    /// Save `StickerWindow::sticker`, and call `saved`. As new, the old one is kept too.
    Save { as_new: bool },
    /// Whether changes may be lost. The window waits for `discard_chosen`.
    Discard,
    Close,
}

pub struct StickerWindow {
    form: Form,
    sticker: Document,
    before: (bool, bool),
    /// Without outline and shadow, for the screen.
    subject: Image,
    /// With them. It follows once the brush is lifted, because it takes longer than a frame.
    finished: Option<Image>,
    past: Vec<Vec<u8>>,
    future: Vec<Vec<u8>>,
    canvas: Rect,
    zoom: f32,
    offset: P,
    mouse: P,
    last: P,
    is_over: bool,
    painting: Option<MouseButton>,
    panning: Option<MouseButton>,
    space_is_down: bool,
    brings_back: bool,
    waits: bool,
}

fn point(p: Point) -> P {
    (p.x as f32, p.y as f32)
}

impl StickerWindow {
    pub fn new(skin: Skin, sticker: Document) -> Self {
        let mut form = Form::new(skin);
        let has_source = sticker.has_source();
        form.tool(BRING_BACK, "Bring back", "bringBack", "B", true);
        form.item_mut(BRING_BACK).is_enabled = has_source;
        form.tool(ERASE, "Erase", "eraseButton", "E", true);
        let tip = form.skin.word("Ctrl and scroll");
        form.add(BRUSH, "Brush size", Control::Slider { value: FIRST_BRUSH, from: SMALLEST_BRUSH, to: LARGEST_BRUSH }).tip = Some(tip);
        form.tool(FIT, "Fit to window", "zoomFit", "Ctrl+0", false);
        form.tool(UNDO, "Undo", "undo", "Ctrl+Z", false);
        form.tool(REDO, "Redo", "redo", "Ctrl+Y", false);
        // Without the picture, an outline it already has would get another one around it.
        form.add(OUTLINE, "Outline", Control::Switch { is_on: sticker.outline }).is_shown = has_source;
        form.add(SHADOW, "Shadow", Control::Switch { is_on: sticker.shadow }).is_shown = has_source;
        form.button(SAVE, "Save", Paint::Accent).tip = Some(keys::shown("Ctrl+S"));
        form.button(SAVE_AS_NEW, "Save as new", Paint::Plain).tip = Some(keys::shown("Ctrl+Shift+S"));
        form.button(CANCEL, "Cancel", Paint::Plain);
        let (width, height) = (sticker.width(), sticker.height());
        let mut window = Self {
            form,
            before: (sticker.outline, sticker.shadow),
            subject: Image { pixels: sticker.result(Rect::new(0, 0, width, height), true), width, height },
            finished: None,
            sticker,
            past: Vec::new(),
            future: Vec::new(),
            canvas: Rect::EMPTY,
            zoom: 1.0,
            offset: (0.0, 0.0),
            mouse: (0.0, 0.0),
            last: (0.0, 0.0),
            is_over: false,
            painting: None,
            panning: None,
            space_is_down: false,
            brings_back: false,
            waits: false,
        };
        window.choose(has_source);
        window.refresh_finished();
        window.update();
        window
    }

    pub fn sticker(&self) -> &Document {
        &self.sticker
    }

    pub fn has_changes(&self) -> bool {
        !self.past.is_empty() || (self.sticker.outline, self.sticker.shadow) != self.before
    }

    // Answers

    /// Closes the window, or gives it back to try again.
    pub fn saved(&mut self, is_saved: bool) -> Reaction<StickerAsk> {
        self.waits = false;
        if is_saved { Reaction::own(StickerAsk::Close) } else { Reaction::default() }
    }

    pub fn discard_chosen(&mut self, discards: bool) -> Reaction<StickerAsk> {
        self.saved(discards)
    }

    // What can be done

    fn choose(&mut self, brings_back: bool) {
        self.brings_back = brings_back && self.sticker.has_source();
        let paint = |is_on| if is_on { Paint::Accent } else { Paint::Plain };
        self.form.set_paint(BRING_BACK, paint(self.brings_back));
        self.form.set_paint(ERASE, paint(!self.brings_back));
    }

    fn update(&mut self) {
        let has_changes = self.has_changes();
        self.form.item_mut(UNDO).is_enabled = !self.past.is_empty();
        self.form.item_mut(REDO).is_enabled = !self.future.is_empty();
        self.form.item_mut(SAVE).is_enabled = has_changes;
        self.form.item_mut(SAVE_AS_NEW).is_enabled = has_changes;
    }

    fn refresh_finished(&mut self) {
        self.finished = (self.sticker.outline || self.sticker.shadow).then(|| self.sticker.render());
    }

    fn refresh(&mut self, area: Rect) {
        let area = area.intersect(Rect::new(0, 0, self.subject.width, self.subject.height));
        if area.is_empty() {
            return;
        }
        let new = self.sticker.result(area, true);
        for (row, y) in new.chunks_exact(area.w as usize).zip(area.y..) {
            let start = (y * self.subject.width + area.x) as usize;
            self.subject.pixels[start..start + area.w as usize].copy_from_slice(row);
        }
    }

    fn undo(&mut self, forward: bool) -> Reaction<StickerAsk> {
        let (from, to) = if forward { (&mut self.future, &mut self.past) } else { (&mut self.past, &mut self.future) };
        if self.painting.is_none() {
            if let Some(mask) = from.pop() {
                to.push(self.sticker.mask().to_vec());
                self.sticker.set_mask(mask);
                self.refresh(Rect::new(0, 0, self.subject.width, self.subject.height));
                self.refresh_finished();
                self.update();
            }
        }
        self.everything()
    }

    fn everything(&self) -> Reaction<StickerAsk> {
        Reaction { taken: true, ..Reaction::redraw(self.form.all()) }
    }

    fn save(&mut self, as_new: bool) -> Reaction<StickerAsk> {
        if !self.has_changes() {
            return Reaction { taken: true, ..Reaction::default() };
        }
        self.waits = true;
        Reaction::own(StickerAsk::Save { as_new })
    }

    // Where the sticker is

    /// How many pixels of the window one of the sticker has.
    fn scale(&self) -> f32 {
        let (look, room) = (&self.form.skin.look, self.form.skin.px(48));
        let across = (self.canvas.w - room) as f32 / self.subject.width as f32;
        let down = (self.canvas.h - room) as f32 / self.subject.height as f32;
        across.min(down).max(0.001).min(4.0 * look.scale) * self.zoom
    }

    fn place(&self) -> (f32, f32, f32, f32) {
        let scale = self.scale();
        let (w, h) = (self.subject.width as f32 * scale, self.subject.height as f32 * scale);
        let (x, y) = (self.canvas.x as f32 + (self.canvas.w as f32 - w) / 2.0, self.canvas.y as f32 + (self.canvas.h as f32 - h) / 2.0);
        (x + self.offset.0, y + self.offset.1, w, h)
    }

    fn on_sticker(&self, p: P) -> P {
        let ((x, y, ..), scale) = (self.place(), self.scale());
        ((p.0 - x) / scale, (p.1 - y) / scale)
    }

    fn zoom_around(&mut self, factor: f32, at: P) {
        let (before, (x, y, w, h)) = (self.scale(), self.place());
        self.zoom = (self.zoom * factor).clamp(1.0, CLOSEST);
        let change = self.scale() / before;
        // What is under the mouse stays there.
        let middle = (x + w / 2.0, y + h / 2.0);
        self.offset = if self.zoom <= 1.001 {
            (0.0, 0.0)
        } else {
            (self.offset.0 + (at.0 - middle.0) * (1.0 - change), self.offset.1 + (at.1 - middle.1) * (1.0 - change))
        };
    }

    // The brush

    /// Half of it, in the window. It stays the same when zooming in, which makes it finer.
    fn radius(&self) -> f32 {
        self.form.value(BRUSH) as f32 * self.form.skin.look.scale / 2.0
    }

    fn brush_area(&self) -> Rect {
        let (radius, (x, y)) = (self.radius() + 3.0 * self.form.skin.look.scale, self.mouse);
        Rect::edges((x - radius).floor() as i32, (y - radius).floor() as i32, (x + radius).ceil() as i32, (y + radius).ceil() as i32)
    }

    fn brush_brings_back(&self) -> bool {
        self.brings_back != (self.painting == Some(MouseButton::Right))
    }

    fn resize_brush(&mut self, factor: f64) -> Reaction<StickerAsk> {
        let before = self.brush_area();
        self.form.set_value(BRUSH, self.form.value(BRUSH) * factor);
        let slider = self.form.area(BRUSH).grow(self.form.skin.px(4));
        Reaction { taken: true, ..Reaction::redraw(before.union(self.brush_area()).intersect(self.canvas).union(slider)) }
    }

    /// What was painted, in the window.
    fn paint_to(&mut self, at: P) -> Rect {
        let (from, to, scale) = (self.on_sticker(self.last), self.on_sticker(at), self.scale());
        let area = self.sticker.stroke(from, to, self.radius() / scale, self.brush_brings_back());
        self.refresh(area);
        self.last = at;
        if area.is_empty() {
            return Rect::EMPTY;
        }
        let (x, y, ..) = self.place();
        let (left, top) = (x + area.x as f32 * scale, y + area.y as f32 * scale);
        let (right, bottom) = (x + area.right() as f32 * scale, y + area.bottom() as f32 * scale);
        // Smoothing reaches a pixel of the sticker further.
        Rect::edges(left as i32, top as i32, right.ceil() as i32, bottom.ceil() as i32).grow(scale.ceil() as i32 * 2 + 2)
    }

    fn press(&mut self, button: MouseButton) -> Reaction<StickerAsk> {
        if self.panning.is_some() || self.painting.is_some() {
            return Reaction { taken: true, ..Reaction::default() };
        }
        self.form.forget_focus();
        if button == MouseButton::Middle || self.space_is_down && button == MouseButton::Left {
            self.panning = Some(button);
            self.last = self.mouse;
            return self.everything();
        }
        self.past.push(self.sticker.mask().to_vec());
        if self.past.len() > MOST_REMEMBERED {
            self.past.remove(0);
        }
        self.future.clear();
        self.painting = Some(button);
        self.last = self.mouse;
        self.paint_to(self.mouse);
        self.everything()
    }

    fn release(&mut self, button: MouseButton) -> Option<Reaction<StickerAsk>> {
        if self.panning == Some(button) {
            self.panning = None;
        } else if self.painting == Some(button) {
            self.painting = None;
            self.refresh_finished();
            self.update();
        } else {
            return None;
        }
        Some(self.everything())
    }

    fn moved(&mut self) -> Rect {
        if self.panning.is_some() {
            self.offset = (self.offset.0 + self.mouse.0 - self.last.0, self.offset.1 + self.mouse.1 - self.last.1);
            self.last = self.mouse;
            return self.canvas;
        }
        if self.painting.is_some() { self.paint_to(self.mouse) } else { Rect::EMPTY }
    }

    fn set_space(&mut self, is_down: bool) -> Reaction<StickerAsk> {
        self.space_is_down = is_down;
        Reaction { taken: true, ..Reaction::redraw(self.brush_area().intersect(self.canvas)) }
    }

    fn note(&self) -> Vec<String> {
        if self.sticker.has_source() {
            return Vec::new();
        }
        let skin = &self.form.skin;
        let text = skin.word("This sticker was saved without its original picture, so parts can only be erased.");
        skin.wrapped(&text, &Style::plain(12.0 * skin.look.scale), skin.px(NOTE))
    }

    fn tools_width(&self) -> i32 {
        let (form, skin) = (&self.form, &self.form.skin);
        let label = skin.measure(&form.item(BRUSH).name, &body(&skin.look)).0;
        let left = form.needed(BRING_BACK) + form.needed(ERASE) + label + skin.px(160);
        left + (form.needed(FIT) + skin.px(8)) * 3 + skin.px(8) * 3 + skin.px(EDGE) * 2 + skin.px(16)
    }

    fn footer_width(&self) -> i32 {
        let (form, skin) = (&self.form, &self.form.skin);
        let switches = if self.sticker.has_source() { form.needed(OUTLINE) + form.needed(SHADOW) + skin.px(20) } else { skin.px(NOTE) };
        switches + skin.px(16) + form.answers_width(&[SAVE, SAVE_AS_NEW, CANCEL]) + skin.px(EDGE) * 2
    }
}

impl StickerWindow {
    fn pointed(&mut self, mouse: Mouse) -> Option<Reaction<StickerAsk>> {
        let is_held = self.painting.is_some() || self.panning.is_some();
        let before = if self.is_over { self.brush_area() } else { Rect::EMPTY };
        if let What::Leave = mouse.what {
            self.is_over = false;
            let form = self.form.mouse(mouse).map_or(Rect::EMPTY, |step| step.redraw);
            return Some(Reaction::redraw(before.intersect(self.canvas).union(form)));
        }
        self.mouse = point(mouse.at);
        let is_inside = self.canvas.contains(mouse.at);
        match mouse.what {
            // Another button, while the first one drags the size of the brush.
            What::Press(..) if self.form.is_held() => Some(Reaction { taken: true, ..Reaction::default() }),
            What::Press(button, _) if is_inside || is_held => Some(self.press(button)),
            What::Release(button) => self.release(button),
            What::Wheel(away) if is_inside => {
                if mouse.held.ctrl {
                    return Some(self.resize_brush(if away { 1.15 } else { 1.0 / 1.15 }));
                }
                self.zoom_around(if away { 1.2 } else { 1.0 / 1.2 }, self.mouse);
                Some(Reaction { taken: true, ..Reaction::redraw(self.canvas) })
            }
            What::Move => {
                let was_over = std::mem::replace(&mut self.is_over, is_inside || is_held);
                if !was_over && !self.is_over {
                    return None;
                }
                let painted = self.moved();
                let size = self.radius();
                let after = if self.is_over { self.brush_area() } else { Rect::EMPTY };
                // A button that the pointer was on before does not stay lit.
                let form = if is_held { Rect::EMPTY } else { self.form.mouse(mouse).map_or(Rect::EMPTY, |step| step.redraw) };
                // Its size is dragged, and the pointer went off the slider.
                let painted = if self.radius() == size { painted } else { self.canvas };
                Some(Reaction { taken: true, ..Reaction::redraw(before.union(after).union(painted).intersect(self.canvas).union(form)) })
            }
            _ => None,
        }
    }
}

impl Dialog for StickerWindow {
    type Ask = StickerAsk;

    fn form(&self) -> &Form {
        &self.form
    }

    fn form_mut(&mut self) -> &mut Form {
        &mut self.form
    }

    fn title(&self) -> &'static str {
        "Edit sticker"
    }

    fn smallest(&self) -> Option<(i32, i32)> {
        let skin = &self.form.skin;
        Some((skin.px(820).max(self.tools_width()).max(self.footer_width()), skin.px(480)))
    }

    fn opening_size(&self) -> (i32, i32) {
        let smallest = Dialog::smallest(self).map_or(0, |size| size.0);
        (self.form.skin.px(940).max(smallest), self.form.skin.px(720))
    }

    fn layout(&mut self, size: (i32, i32)) {
        self.form.start_layout(size);
        let look = self.form.skin.look;
        let (edge, high, gap) = (look.px(EDGE), look.px(HEIGHT), look.px(8));
        let below = size.1 - self.form.footer();
        self.canvas = Rect::edges(0, look.px(TOOLS), size.0, below.max(look.px(TOOLS) + 1));

        let (mut x, y) = (edge, look.px(12));
        for id in [BRING_BACK, ERASE] {
            let wide = self.form.needed(id);
            self.form.place(id, Rect::new(x, y, wide, high));
            x += wide + gap;
        }
        let name = self.form.item(BRUSH).name.clone();
        let wide = self.form.skin.measure(&name, &body(&look)).0 + 1;
        self.form.say(&[name], &body(&look), look.text, Rect::new(x, y, wide, 0), high, false);
        self.form.place(BRUSH, Rect::new(x + wide + gap, y, look.px(160), high));
        let mut right = size.0 - edge;
        for id in [REDO, UNDO, FIT] {
            let wide = self.form.needed(id);
            self.form.place(id, Rect::new(right - wide, y, wide, high));
            right -= wide + gap;
        }

        let y = below + (size.1 - below - high) / 2;
        let outline = self.form.needed(OUTLINE);
        self.form.place(OUTLINE, Rect::new(edge, y, outline, high));
        self.form.place(SHADOW, Rect::new(edge + outline + look.px(20), y, self.form.needed(SHADOW), high));
        let (note, line) = (self.note(), look.px(16));
        let top = y + (high - note.len() as i32 * line) / 2;
        self.form.say(&note, &Style::plain(12.0 * look.scale), secondary(&look), Rect::new(edge, top, look.px(NOTE) + 1, 0), line, false);
        self.form.place_answers(&[SAVE, SAVE_AS_NEW, CANCEL]);
    }

    fn paint(&mut self, to: &mut [u32], clip: Rect) {
        let (all, back, look) = (self.form.all(), self.form.skin.back(), self.form.skin.look);
        Canvas::new(to, all.w, all.h, clip).fill(clip, back);
        let clip = clip.intersect(self.canvas);
        if clip.is_empty() {
            return;
        }
        let mut canvas = Canvas::new(to, all.w, all.h, clip);
        let (even, odd) = if is_dark(&look) { (50, 38) } else { (230, 250) };
        checkerboard(&mut canvas, self.canvas, look.px(10), [Color::rgb(even, even, even), Color::rgb(odd, odd, odd)]);
        let (scale, (x, y, w, h)) = (self.scale(), self.place());
        let rounded = |x: f32, y: f32, w: f32, h: f32| Rect::edges(x.round() as i32, y.round() as i32, (x + w).round() as i32, (y + h).round() as i32);
        let place = rounded(x, y, w, h);
        if self.sticker.has_source() {
            put(&mut canvas, self.sticker.source(), false, place, clip, FAINT);
        }
        match self.finished.as_ref().filter(|_| self.painting.is_none()) {
            Some(finished) => {
                let around = (finished.width - self.subject.width) as f32 / 2.0 * scale;
                put(&mut canvas, finished, false, rounded(x - around, y - around, w + around * 2.0, h + around * 2.0), clip, 1.0);
            }
            None => put(&mut canvas, &self.subject, true, place, clip, 1.0),
        }

        let mut icons = Icons::default();
        let fonts = self.form.skin.fonts.clone();
        let mut ink = Ink { to: &mut canvas, look: &look, fonts: &mut *fonts.borrow_mut(), icons: &mut icons };
        for side in place.around(place.grow(-1)) {
            ink.to.fill(side, Color::argb(70, 128, 128, 128));
        }
        if !self.is_over || self.panning.is_some() || self.space_is_down {
            return;
        }
        // Dark and light, so it shows on anything. Green brings back, red erases.
        let radius = self.radius();
        let brush = (self.mouse.0 - radius, self.mouse.1 - radius, radius * 2.0, radius * 2.0);
        let color = if self.brush_brings_back() { Color::argb(60, 60, 200, 90) } else { Color::argb(60, 235, 70, 60) };
        ink.round(brush, radius, color);
        ink.ring(brush, radius, 3.0 * look.scale, Color::rgb(0, 0, 0));
        ink.ring(brush, radius, 1.5 * look.scale, Color::rgb(255, 255, 255));
    }

    fn mouse_first(&mut self, mouse: Mouse) -> Option<Reaction<StickerAsk>> {
        if self.waits {
            return Some(Reaction::default());
        }
        // A button can go up, or the wheel turn, where the pointer never was before. The brush goes there first.
        if matches!(mouse.what, What::Move | What::Leave) || point(mouse.at) == self.mouse {
            return self.pointed(mouse);
        }
        let way = self.pointed(Mouse { what: What::Move, ..mouse }).map_or(Rect::EMPTY, |reaction| reaction.redraw);
        let there = self.pointed(mouse).unwrap_or_else(|| {
            let step = self.form.mouse(mouse).unwrap_or_default();
            after(self, step)
        });
        Some(Reaction { redraw: there.redraw.union(way), ..there })
    }
    fn key_first(&mut self, code: u32, held: Modifiers) -> Option<Reaction<StickerAsk>> {
        const OPENING: u32 = 0xDB;
        const CLOSING: u32 = 0xDD;
        if self.waits {
            return Some(Reaction { taken: true, ..Reaction::default() });
        }
        // Both together write a letter on many keyboards.
        let ctrl = held.ctrl && !held.alt;
        Some(match code {
            keys::Z if ctrl => self.undo(held.shift),
            keys::Y if ctrl => self.undo(true),
            keys::S if ctrl => self.save(held.shift),
            keys::ZERO | keys::PAD_ZERO if ctrl => {
                (self.zoom, self.offset) = (1.0, (0.0, 0.0));
                self.everything()
            }
            keys::B if self.sticker.has_source() => {
                self.choose(true);
                self.everything()
            }
            E => {
                self.choose(false);
                self.everything()
            }
            OPENING => self.resize_brush(1.0 / 1.2),
            CLOSING => self.resize_brush(1.2),
            keys::SPACE if !self.form.has_focus() => self.set_space(true),
            _ => return None,
        })
    }

    fn own_key_up(&mut self, code: u32) -> Reaction<StickerAsk> {
        if code == keys::SPACE && self.space_is_down { self.set_space(false) } else { Reaction::default() }
    }

    fn happened(&mut self, event: Event) -> Reaction<StickerAsk> {
        match event {
            Event::Clicked(BRING_BACK) => self.choose(true),
            Event::Clicked(ERASE) => self.choose(false),
            Event::Clicked(FIT) => (self.zoom, self.offset) = (1.0, (0.0, 0.0)),
            Event::Clicked(UNDO) => return self.undo(false),
            Event::Clicked(REDO) => return self.undo(true),
            // It can be over the sticker, where the keys change it.
            Event::Changed(BRUSH) => return Reaction::redraw(self.canvas),
            Event::Changed(_) => {
                (self.sticker.outline, self.sticker.shadow) = (self.form.is_on(OUTLINE), self.form.is_on(SHADOW));
                self.refresh_finished();
                self.update();
            }
            Event::Clicked(SAVE) => return self.save(false),
            Event::Clicked(SAVE_AS_NEW) => return self.save(true),
            Event::Clicked(CANCEL) | Event::Cancelled => return self.closed(),
            _ => return Reaction::default(),
        }
        self.everything()
    }

    fn own_cursor(&self) -> Option<Option<Cursor>> {
        self.is_over.then_some(if self.panning.is_some() || self.space_is_down { Some(Cursor::Move) } else { None })
    }

    fn closed(&mut self) -> Reaction<StickerAsk> {
        if self.waits {
            return Reaction::default();
        }
        self.waits = self.has_changes();
        Reaction::own(if self.waits { StickerAsk::Discard } else { StickerAsk::Close })
    }
}

const E: u32 = 0x45;
