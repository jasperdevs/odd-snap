//! A capture that floats above everything else: what the mouse and the keyboard do with it, and what it looks like. As in
//! `PinnedCaptureWindow.cs`. All places are in pixels of the screens.

use crate::board::Cursor;
use crate::keys;
use crate::show::sample;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::icons::IconCache;
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, Look, CONTROL_RADIUS};
use oddsnap_drawing::Modifiers;

/// The English title of the window.
pub const TITLE: &str = "Pinned capture";

const LEAST_OPACITY: f64 = 0.2;
const STEP: f64 = 1.1;
const SMALLEST_EDGE: f64 = 48.0;
const LARGEST: f64 = 5.0;
const GRAB: f64 = 10.0;
const BUTTON: i32 = 32;
const BUTTON_EDGE: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinAsk {
    Close,
    CloseAll,
    Copy,
    /// Open it in the editor, and close this.
    Edit,
    Print,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    /// It is somewhere else, or as strong as `opacity` says now.
    pub is_placed: bool,
    /// It looks different, so it has to be drawn again.
    pub is_drawn: bool,
    pub ask: Option<PinAsk>,
    /// False when a key was not for it.
    pub taken: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    /// Its id goes to `menu_chosen`. The text is in the language of the user.
    Entry(usize, String),
    Group(String, Vec<(usize, String)>),
    Separator,
}

const ACTIONS: [(usize, &str); 6] = [(1, "Copy"), (2, "Edit"), (3, "Print"), (4, "Actual size"), (5, "Close"), (6, "Close all pinned captures")];
const PERCENTS: [usize; 4] = [100, 75, 50, 25];
/// In front of the percent, so these ids are different from the others.
const OPACITY: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Grab {
    /// Where in the window it is held.
    All(f64, f64),
    /// Which edges, -1 to 1, and the point that stays where it is.
    Edge(i32, i32, (f64, f64)),
    Button,
}

pub struct Pin {
    picture: Image,
    look: Look,
    /// Around all monitors.
    screens: Rect,
    at: (f64, f64),
    /// 1 is a pixel of the picture for each pixel of the monitor.
    zoom: f64,
    opacity: f64,
    grab: Option<Grab>,
    pointer: Option<Point>,
    icons: IconCache,
}

impl Pin {
    /// In the middle of `area`, which is a monitor without its taskbar. At its real size unless that does not fit.
    pub fn new(picture: Image, look: Look, area: Rect, screens: Rect) -> Self {
        let mut pin = Self { picture, look, screens, at: (0.0, 0.0), zoom: 1.0, opacity: 1.0, grab: None, pointer: None, icons: IconCache::default() };
        let (width, height) = pin.real();
        pin.set_zoom((f64::from(area.w) * 0.9 / width).min(f64::from(area.h) * 0.9 / height).min(1.0));
        let (w, h) = pin.size();
        pin.at = (f64::from(area.x) + (f64::from(area.w) - w) / 2.0, f64::from(area.y) + (f64::from(area.h) - h) / 2.0);
        pin
    }

    pub fn picture(&self) -> &Image {
        &self.picture
    }

    pub fn into_picture(self) -> Image {
        self.picture
    }

    pub fn opacity(&self) -> f64 {
        self.opacity
    }

    pub fn place(&self) -> Rect {
        let (w, h) = self.size();
        Rect::new(self.at.0.round() as i32, self.at.1.round() as i32, (w.round() as i32).max(1), (h.round() as i32).max(1))
    }

    fn real(&self) -> (f64, f64) {
        (f64::from(self.picture.width.max(1)), f64::from(self.picture.height.max(1)))
    }

    fn size(&self) -> (f64, f64) {
        let (w, h) = self.real();
        (w * self.zoom, h * self.zoom)
    }

    fn set_zoom(&mut self, zoom: f64) {
        let (w, h) = self.real();
        let smallest = (SMALLEST_EDGE * f64::from(self.look.scale) / w.min(h)).min(1.0);
        // Windows does not make windows larger than the screens, and only one side would stop growing.
        let largest = LARGEST.min(f64::from(self.screens.w) / w).min(f64::from(self.screens.h) / h);
        self.zoom = zoom.clamp(smallest, smallest.max(largest));
    }

    /// `at` is a point of the screens, which stays where it is on the picture.
    fn zoom_around(&mut self, factor: f64, at: (f64, f64)) -> Moved {
        let before = self.zoom;
        self.set_zoom(self.zoom * factor);
        let ratio = self.zoom / before;
        self.at = (at.0 - (at.0 - self.at.0) * ratio, at.1 - (at.1 - self.at.1) * ratio);
        Moved { is_placed: true, is_drawn: ratio != 1.0, taken: true, ask: None }
    }

    fn middle(&self) -> (f64, f64) {
        let (w, h) = self.size();
        (self.at.0 + w / 2.0, self.at.1 + h / 2.0)
    }

    /// It is on a monitor with another scale now, where each pixel of it stays one. `screens` may have changed too.
    pub fn set_look(&mut self, look: Look, screens: Rect) -> Moved {
        (self.look, self.screens) = (look, screens);
        let held = if let (Some(Grab::All(..)), Some(p)) = (self.grab, self.pointer) { (f64::from(p.x), f64::from(p.y)) } else { self.at };
        // Only the smallest and the largest size are others there.
        let moved = self.zoom_around(1.0, held);
        if let Some(Grab::All(x, y)) = &mut self.grab {
            (*x, *y) = (held.0 - self.at.0, held.1 - self.at.1);
        }
        Moved { is_drawn: true, ..moved }
    }

    // The mouse. All points are on the screens.

    /// Which edge or corner is there: -1 left or top, 1 right or bottom, 0 neither.
    fn edge_at(&self, p: Point) -> (i32, i32) {
        let place = self.place();
        let side = |at: i32, size: i32| {
            // On a tiny one most of it has to stay for moving.
            let wide = (GRAB * f64::from(self.look.scale)).min(f64::from(size) / 5.0);
            if f64::from(at) < wide { -1 } else if f64::from(at) >= f64::from(size) - wide { 1 } else { 0 }
        };
        (side(p.x - place.x, place.w), side(p.y - place.y, place.h))
    }

    /// The button that closes it. Counted from the corner of the window.
    fn button(&self) -> Option<Rect> {
        let (place, look) = (self.place(), &self.look);
        let is_shown = self.pointer.is_some() && place.w >= look.px(80) && place.h >= look.px(50);
        is_shown.then(|| Rect::new(place.w - look.px(BUTTON + BUTTON_EDGE), look.px(BUTTON_EDGE), look.px(BUTTON), look.px(BUTTON)))
    }

    fn is_on_button(&self, p: Point) -> bool {
        let place = self.place();
        self.button().is_some_and(|button| button.contains(Point { x: p.x - place.x, y: p.y - place.y }))
    }

    pub fn cursor(&self) -> Cursor {
        let Some(p) = self.pointer else { return Cursor::Move };
        let edge = match self.grab {
            Some(Grab::All(..)) => (0, 0),
            Some(Grab::Edge(side, top, _)) => (side, top),
            Some(Grab::Button) => return Cursor::Hand,
            None if self.is_on_button(p) => return Cursor::Hand,
            None => self.edge_at(p),
        };
        match edge {
            (0, 0) => Cursor::Move,
            (0, _) => Cursor::UpAndDown,
            (_, 0) => Cursor::Sideways,
            (side, top) if side == top => Cursor::Falling,
            _ => Cursor::Rising,
        }
    }

    pub fn press(&mut self, p: Point) {
        self.pointer = Some(p);
        if self.is_on_button(p) {
            self.grab = Some(Grab::Button);
            return;
        }
        let (side, top) = self.edge_at(p);
        self.grab = Some(if (side, top) == (0, 0) {
            Grab::All(f64::from(p.x) - self.at.0, f64::from(p.y) - self.at.1)
        } else {
            // The opposite corner, or the middle of the opposite edge.
            let (w, h) = self.size();
            Grab::Edge(side, top, (self.at.0 + w * f64::from(1 - side) / 2.0, self.at.1 + h * f64::from(1 - top) / 2.0))
        });
    }

    pub fn moved(&mut self, p: Point) -> Moved {
        let had_button = self.button().is_some();
        self.pointer = Some(p);
        let mut moved = Moved { is_drawn: !had_button && self.button().is_some(), taken: true, ..Moved::default() };
        match self.grab {
            Some(Grab::All(x, y)) => {
                self.at = (f64::from(p.x) - x, f64::from(p.y) - y);
                moved.is_placed = true;
            }
            Some(Grab::Edge(side, top, anchor)) => {
                // Follows the mouse and keeps the proportions.
                let (w, h) = self.real();
                let wide = if side == 0 { 0.0 } else { (f64::from(p.x) - anchor.0) * f64::from(side) / w };
                let high = if top == 0 { 0.0 } else { (f64::from(p.y) - anchor.1) * f64::from(top) / h };
                self.set_zoom(wide.max(high));
                let (w, h) = self.size();
                self.at = (anchor.0 - w * f64::from(1 - side) / 2.0, anchor.1 - h * f64::from(1 - top) / 2.0);
                (moved.is_placed, moved.is_drawn) = (true, true);
            }
            _ => {}
        }
        moved
    }

    pub fn release(&mut self, p: Point) -> Moved {
        let is_closed = self.grab.take() == Some(Grab::Button) && self.is_on_button(p);
        Moved { ask: is_closed.then_some(PinAsk::Close), taken: true, ..Moved::default() }
    }

    /// The mouse was taken by something else.
    pub fn let_go(&mut self) {
        self.grab = None;
    }

    /// The pointer went away.
    pub fn leave(&mut self) -> Moved {
        let had_button = self.button().is_some();
        self.pointer = None;
        Moved { is_drawn: had_button, ..Moved::default() }
    }

    pub fn wheel(&mut self, away: bool, p: Point, held: Modifiers) -> Moved {
        if held.ctrl {
            return self.set_opacity(self.opacity + if away { 0.1 } else { -0.1 });
        }
        self.zoom_around(if away { STEP } else { 1.0 / STEP }, (f64::from(p.x), f64::from(p.y)))
    }

    fn set_opacity(&mut self, opacity: f64) -> Moved {
        self.opacity = opacity.clamp(LEAST_OPACITY, 1.0);
        Moved { is_placed: true, taken: true, ..Moved::default() }
    }

    fn step(&mut self, x: f64, y: f64) -> Moved {
        self.at = (self.at.0 + x, self.at.1 + y);
        Moved { is_placed: true, taken: true, ..Moved::default() }
    }

    pub fn key(&mut self, code: u32, held: Modifiers) -> Moved {
        let step = f64::from(if held.shift { self.look.px(10) } else { self.look.px(1) });
        let ask = |ask| Moved { ask: Some(ask), taken: true, ..Moved::default() };
        match code {
            keys::ESCAPE => ask(PinAsk::Close),
            keys::C if held.ctrl && !held.shift && !held.alt => ask(PinAsk::Copy),
            keys::ZERO | keys::PAD_ZERO => self.zoom_around(1.0 / self.zoom, self.middle()),
            keys::PLUS | keys::PAD_PLUS => self.zoom_around(STEP, self.middle()),
            keys::MINUS | keys::PAD_MINUS => self.zoom_around(1.0 / STEP, self.middle()),
            keys::LEFT => self.step(-step, 0.0),
            keys::RIGHT => self.step(step, 0.0),
            keys::UP => self.step(0.0, -step),
            keys::DOWN => self.step(0.0, step),
            _ => Moved::default(),
        }
    }

    // The menu

    pub fn menu(word: &dyn Fn(&str) -> String) -> Vec<Row> {
        let mut rows: Vec<Row> = ACTIONS.iter().map(|(id, text)| Row::Entry(*id, word(text))).collect();
        let percents = PERCENTS.iter().map(|percent| (OPACITY + percent, format!("{percent}%"))).collect();
        rows.splice(4..4, [Row::Group(word("Opacity"), percents), Row::Separator]);
        rows
    }

    pub fn menu_chosen(&mut self, id: usize) -> Moved {
        let ask = match id {
            1 => PinAsk::Copy,
            2 => PinAsk::Edit,
            3 => PinAsk::Print,
            4 => return self.zoom_around(1.0 / self.zoom, self.middle()),
            5 => PinAsk::Close,
            6 => PinAsk::CloseAll,
            _ if id > OPACITY => return self.set_opacity((id - OPACITY) as f64 / 100.0),
            _ => return Moved::default(),
        };
        Moved { ask: Some(ask), taken: true, ..Moved::default() }
    }

    // Drawing

    /// `to` is as large as `place`. Its colors are multiplied by their alpha.
    pub fn draw(&mut self, to: &mut [u32]) {
        let place = self.place();
        assert_eq!(to.len(), place.w as usize * place.h as usize);
        let read = |pixel: u32| {
            let alpha = (pixel >> 24) as f32;
            let part = |shift: u32| (pixel >> shift & 255) as f32 * alpha / 255.0;
            [part(0), part(8), part(16), alpha]
        };
        let all = Rect::new(0, 0, place.w, place.h);
        sample(&self.picture, all, all, false, read, |x, y, color| {
            let [b, g, r, a] = color.map(|v| v.round().clamp(0.0, 255.0) as u32);
            to[(y * place.w + x) as usize] = a << 24 | r.min(a) << 16 | g.min(a) << 8 | b.min(a);
        });
        let Some(button) = self.button() else { return };
        let icon = self.look.px(12);
        let cross = self.icons.get("close", false, icon).to_vec();
        let (radius, middle) = (CONTROL_RADIUS as f32 * self.look.scale, button.w as f32 / 2.0);
        let start = (button.w - icon) / 2;
        let (back, strength, ink) = match self.look.has_contrast {
            true => (self.look.surface, 1.0, self.look.text),
            false => (Color::rgb(32, 32, 32), 200.0 / 255.0, Color::rgb(255, 255, 255)),
        };
        for y in 0..button.h {
            for x in 0..button.w {
                let pixel = &mut to[((button.y + y) * place.w + button.x + x) as usize];
                let from = |at: i32| ((at as f32 + 0.5 - middle).abs() - middle + radius).max(0.0);
                let cover = (radius - from(x).hypot(from(y)) + 0.5).clamp(0.0, 1.0);
                *pixel = over(*pixel, back, cover * strength);
                let (cx, cy) = (x - start, y - start);
                if (0..icon).contains(&cx) && (0..icon).contains(&cy) {
                    *pixel = over(*pixel, ink, f32::from(cross[(cy * icon + cx) as usize]) / 255.0);
                }
            }
        }
    }
}

/// A color on a pixel that can be see-through.
fn over(under: u32, color: Color, cover: f32) -> u32 {
    let mix = |shift: u32, new: f32| (((under >> shift & 255) as f32 * (1.0 - cover) + new * cover).round() as u32) << shift;
    mix(24, 255.0) | mix(16, color.r.into()) | mix(8, color.g.into()) | mix(0, color.b.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::look::Color;

    const NONE: Modifiers = Modifiers { shift: false, ctrl: false, alt: false };
    const AREA: Rect = Rect::new(0, 0, 1000, 800);

    fn look(scale: f32) -> Look {
        Look::new(true, Color::rgb(0, 120, 212), scale)
    }

    fn pin(width: i32, height: i32) -> Pin {
        let picture = Image { pixels: vec![0xFF20_4060; (width * height) as usize], width, height };
        Pin::new(picture, look(1.0), AREA, Rect::new(-1000, 0, 2000, 800))
    }

    fn at(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    #[test]
    fn it_opens_in_the_middle_as_large_as_there_is_room_for() {
        assert_eq!(pin(200, 100).place(), Rect::new(400, 350, 200, 100));
        assert_eq!(pin(2000, 800).place(), Rect::new(50, 220, 900, 360));
    }

    #[test]
    fn dragging_moves_and_edges_resize() {
        let mut one = pin(200, 100);
        one.press(at(500, 400));
        assert_eq!(one.cursor(), Cursor::Move);
        assert!(one.moved(at(510, 380)).is_placed);
        one.release(at(510, 380));
        assert_eq!(one.place(), Rect::new(410, 330, 200, 100));
        // The lower right corner: the upper left one stays.
        one.press(at(609, 429));
        assert_eq!(one.cursor(), Cursor::Falling);
        one.moved(at(810, 480));
        assert_eq!(one.place(), Rect::new(410, 330, 400, 200));
        one.release(at(810, 480));
        // The left edge: the middle of the right one stays.
        one.press(at(411, 430));
        assert_eq!(one.cursor(), Cursor::Sideways);
        one.moved(at(610, 430));
        assert_eq!(one.place(), Rect::new(610, 380, 200, 100));
    }

    #[test]
    fn it_never_gets_too_small_or_larger_than_the_screens() {
        let mut one = pin(200, 100);
        (0..60).for_each(|_| {
            one.wheel(false, at(500, 400), NONE);
        });
        assert_eq!((one.place().w, one.place().h), (96, 48));
        (0..60).for_each(|_| {
            one.key(keys::PLUS, NONE);
        });
        assert_eq!((one.place().w, one.place().h), (1000, 500));
        one.key(keys::ZERO, NONE);
        assert_eq!((one.place().w, one.place().h), (200, 100));
    }

    #[test]
    fn the_point_under_the_pointer_stays_there() {
        let mut one = pin(200, 100);
        one.wheel(true, at(400, 350), NONE);
        assert_eq!(one.place(), Rect::new(400, 350, 220, 110));
    }

    #[test]
    fn another_monitor_shows_the_same_pixels() {
        let all = Rect::new(0, 0, 4000, 4000);
        let mut one = pin(200, 100);
        one.press(at(450, 400));
        assert!(one.set_look(look(2.0), all).is_drawn);
        assert_eq!(one.place(), Rect::new(400, 350, 200, 100));
        // It is still held at the same part of the picture.
        one.moved(at(460, 400));
        assert_eq!(one.place(), Rect::new(410, 350, 200, 100));
        // One that is too small to be used there grows, and is held at the same part.
        let mut tiny = pin(200, 100);
        (0..60).for_each(|_| {
            tiny.key(keys::MINUS, NONE);
        });
        assert_eq!(tiny.place(), Rect::new(452, 376, 96, 48));
        tiny.press(at(500, 400));
        tiny.set_look(look(2.0), all);
        assert_eq!(tiny.place(), Rect::new(404, 352, 192, 96));
        tiny.moved(at(510, 400));
        assert_eq!(tiny.place(), Rect::new(414, 352, 192, 96));
    }

    #[test]
    fn the_button_closes_and_is_only_there_when_needed() {
        let mut one = pin(200, 100);
        assert!(one.moved(at(500, 400)).is_drawn);
        let mut pixels = vec![0; 20_000];
        one.draw(&mut pixels);
        assert_eq!((pixels[0], pixels[24 * 200 + 165]), (0xFF20_4060, 0xFF20_272E));
        one.press(at(400 + 176, 350 + 24));
        assert_eq!(one.release(at(400 + 176, 350 + 24)).ask, Some(PinAsk::Close));
        assert!(one.leave().is_drawn);
        one.draw(&mut pixels);
        assert!(pixels.iter().all(|pixel| *pixel == 0xFF20_4060));
        let mut tiny = pin(70, 60);
        assert!(!tiny.moved(at(500, 400)).is_drawn);
    }

    #[test]
    fn opacity_and_the_menu() {
        let mut one = pin(200, 100);
        let ctrl = Modifiers { ctrl: true, ..NONE };
        (0..12).for_each(|_| {
            one.wheel(false, at(500, 400), ctrl);
        });
        assert!((one.opacity() - 0.2).abs() < 1e-9);
        let rows = Pin::menu(&str::to_owned);
        assert_eq!((rows.len(), &rows[5]), (8, &Row::Separator));
        let Row::Group(name, percents) = &rows[4] else { panic!("{rows:?}") };
        assert_eq!((&**name, &*percents[2].1), ("Opacity", "50%"));
        one.menu_chosen(percents[2].0);
        assert!((one.opacity() - 0.5).abs() < 1e-9);
        assert_eq!(one.menu_chosen(6).ask, Some(PinAsk::CloseAll));
        assert_eq!(one.key(keys::C, ctrl).ask, Some(PinAsk::Copy));
        assert!(!one.key(keys::C, NONE).taken);
    }

    /// What it says has changed is all that changed, and it never gets lost or larger than the screens.
    #[test]
    fn whatever_is_done_with_it_is_shown() {
        use crate::anything::Dice;
        for seed in 1..=40 {
            let mut dice = Dice::new(seed);
            let mut pin = pin(dice.between(1, 700), dice.between(1, 500));
            let pixels = |pin: &mut Pin| {
                let place = pin.place();
                let mut to = vec![0; (place.w * place.h) as usize];
                pin.draw(&mut to);
                (place.w, to)
            };
            let (mut shown, mut place, mut opacity) = (pixels(&mut pin), pin.place(), pin.opacity());
            for step in 0..60 {
                let p = at(place.x + dice.between(-20, place.w + 20), place.y + dice.between(-20, place.h + 20));
                let held = Modifiers { shift: dice.one_in(3), ctrl: dice.one_in(4), alt: false };
                let what = dice.below(9);
                let moved = match what {
                    0..=2 => pin.moved(p),
                    3 => {
                        let moved = pin.moved(p);
                        pin.press(p);
                        moved
                    }
                    4 => pin.release(p),
                    5 => pin.leave(),
                    6 => pin.wheel(dice.one_in(2), p, held),
                    7 => pin.key(*dice.one_of(&[keys::ZERO, keys::PLUS, keys::MINUS, keys::LEFT, keys::DOWN, keys::C]), held),
                    _ => pin.menu_chosen(*dice.one_of(&[4, 1025, 1050, 1100, 7])),
                };
                let now = pixels(&mut pin);
                assert!(moved.is_drawn || now == shown, "{seed}, step {step}: {what} changes the picture and does not say so");
                assert!(moved.is_placed || (pin.place(), pin.opacity()) == (place, opacity), "{seed}, step {step}: {what} moves it and does not say so");
                (shown, place, opacity) = (now, pin.place(), pin.opacity());
                assert!(place.w <= 2001 && place.h <= 801 && (0.1..=1.0).contains(&opacity), "{seed}, step {step}: {place:?} {opacity}");
            }
        }
    }
}
