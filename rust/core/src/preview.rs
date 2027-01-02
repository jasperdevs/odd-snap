//! The preview of a capture: its size and look, how long it stays, and how it comes and goes. All times are in
//! milliseconds on a clock that the caller chooses.

use crate::canvas::{round_corners, Canvas};
use crate::geometry::{Point, Rect};
use crate::icons::IconCache;
use crate::image::Image;
use crate::look::{Color, Look, CONTROL_RADIUS, SURFACE_RADIUS};
use crate::message::{self, Card};
use crate::readable::{Readable, Role};
use crate::preview_buttons::{Button, Buttons, Slot};
use crate::text::Fonts;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    Right,
    Left,
    TopLeft,
    TopRight,
}

pub const EDGE: i32 = 8;
pub const STACK_GAP: i32 = 8;
const BUTTON: i32 = 32;
const BUTTON_ICON: i32 = 20;
const COPIED_MS: f64 = 1400.0;
const ENTRY_MS: f64 = 140.0;
/// When only the text in it is new.
const SWAP_MS: f64 = 100.0;
const BUTTONS_MS: f64 = 150.0;
const SLIDE_MS: f64 = 150.0;
/// How far it moves when something is in its way.
const SHORT_TRAVEL: i32 = 40;

/// How large the preview of a picture is, before scaling.
pub fn size_of(width: i32, height: i32, buttons: i32) -> (i32, i32) {
    let (most_w, most_h, least_w, least_h) = (332.0, 220.0, 140.0, 56.0);
    let (sw, sh) = (f64::from(width.max(1)), f64::from(height.max(1)));
    let aspect = sw / sh;
    let (mut w, mut h) = (most_w, most_w / aspect);
    if h > most_h {
        (w, h) = (most_h * aspect, most_h);
    }
    // Small ones get at most twice as large.
    if w > sw * 2.0 {
        (w, h) = (sw * 2.0, sw * 2.0 / aspect);
    }
    if w < least_w && least_w / aspect <= most_h {
        (w, h) = (least_w, least_w / aspect);
    }
    if h < least_h && least_h * aspect <= most_w {
        (w, h) = (least_h * aspect, least_h);
    }
    let round = |v: f64, least: i32, most: f64| (v.clamp(1.0, most).max(f64::from(least))).round_ties_even() as i32;
    (round(w, buttons.max(152), most_w), round(h, 100, most_h))
}

/// Where the left top corner goes. `below` is how high the previews are that are already there.
pub fn place(position: Position, w: i32, h: i32, work: Rect, edge: i32, below: i32) -> Point {
    let x = if matches!(position, Position::Left | Position::TopLeft) { work.x + edge } else { work.right() - w - edge };
    let is_top = matches!(position, Position::TopLeft | Position::TopRight);
    Point { x, y: if is_top { work.y + edge + below } else { work.bottom() - h - edge - below } }
}

/// How many of the oldest have to go so a new one fits.
pub fn too_many(heights: &[i32], new: i32, available: i32, gap: i32) -> usize {
    let mut total = new + heights.iter().map(|h| h + gap).sum::<i32>();
    heights.iter().take_while(|h| {
        let full = total > available;
        total -= *h + gap;
        full
    }).count()
}

#[derive(Clone, Copy, Debug)]
pub struct Behavior {
    pub position: Position,
    pub seconds: f64,
    pub fade: Option<f64>,
    pub animations: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub opacity: f32,
    pub offset: Point,
    /// When there is something new to show. None: not until something happens.
    pub again_in: Option<f64>,
    pub gone: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Button(Button),
    /// The picture itself, or a message.
    Picture,
    /// The button with text in a message.
    Action,
}

struct Leaving {
    since: f64,
    duration: f64,
    travel: Point,
    fades: bool,
    slides: bool,
}

pub struct Preview {
    picture: Image,
    look: Look,
    buttons: Vec<(Button, Rect)>,
    behavior: Behavior,
    /// Where the button with text of a message is. None in a preview, which has other buttons.
    message: Option<Rect>,
    /// What it is or says, besides its buttons. The names are English.
    named: Vec<Readable>,
    points_at_action: bool,
    action_name: String,
    has_file: bool,
    /// Its picture is only the first one, so there is nothing to print or read.
    is_recording: bool,
    pinned: bool,
    /// Set by the caller: nothing else is where it slides to.
    pub way_out_is_clear: bool,
    /// Set by the caller: how much of the screen lies behind the end of where it may be, such as the menu bar of a Mac.
    pub behind: i32,
    came: f64,
    entry: f64,
    /// While nobody points at it: since when, and how long it still had then.
    counting: Option<f64>,
    left: f64,
    pointed_at: bool,
    /// Where someone pointed last.
    pointer: Point,
    /// What the keyboard is on.
    focused: Option<Press>,
    /// From how visible to how visible, and since when.
    buttons_shown: (f32, f32, f64),
    hovered: Option<Button>,
    pressed: Option<Press>,
    copied: Option<(bool, f64)>,
    leaving: Option<Leaving>,
    leave_after_pointing: bool,
    pressed_at: Point,
    /// Someone drags it into another app.
    dragged: bool,
    /// It is a bit smaller then. From how much to how much, and since when.
    drag_shown: (f32, f32, f64),
}

fn ease_out(t: f64) -> f64 {
    1.0 - (1.0 - t).powi(3)
}

fn ease_in_out(t: f64) -> f64 {
    if t < 0.5 { 4.0 * t.powi(3) } else { 1.0 - (2.0 - 2.0 * t).powi(3) / 2.0 }
}

/// Things that leave speed up, but start moving right away.
fn leave(t: f64) -> f64 {
    let curve = |s: f64, a: f64, b: f64| 3.0 * (1.0 - s).powi(2) * s * a + 3.0 * (1.0 - s) * s * s * b + s.powi(3);
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..20 {
        let middle = (low + high) / 2.0;
        if curve(middle, 0.4, 1.0) < t { low = middle } else { high = middle }
    }
    curve(low, 0.1, 0.7)
}

impl Preview {
    pub fn new(image: &Image, buttons: &Buttons, look: Look, behavior: Behavior, pinned: bool, now: f64) -> Self {
        let (w, h) = size_of(image.width, image.height, buttons.row_width());
        let (pw, ph) = (look.px(w), look.px(h));
        let picture = Image { pixels: vec![pack(look.surface); (pw * ph) as usize], width: pw, height: ph };
        Self::with_picture(image, picture, (w, h), buttons, look, behavior, pinned, now)
    }

    /// With a title and a line or more under the picture.
    #[allow(clippy::too_many_arguments)]
    pub fn titled(
        image: &Image, (title, body): (&str, &str), buttons: &Buttons, look: Look, behavior: Behavior, pinned: bool, now: f64,
        fonts: &mut dyn Fonts,
    ) -> Self {
        let aspect = f64::from(image.width.max(1)) / f64::from(image.height.max(1));
        let w = (180.0 * aspect).clamp(200.0, 340.0) as i32;
        let h = (f64::from(w) / aspect.max(0.35)).clamp(80.0, 200.0) as i32;
        let text = message::text(title, body, &look, fonts, look.px(w - 28));
        let (pw, ph) = (look.px(w), look.px(h) + look.px(24) + text.height);
        let mut picture = Image { pixels: vec![pack(look.surface); (pw * ph) as usize], width: pw, height: ph };
        // Texts from right to left start at the other side.
        let x = if text.is_right_to_left { pw - look.px(16) - text.width } else { look.px(16) };
        let at = Point { x, y: look.px(h) + look.px(12) };
        text.draw(&mut picture, at, &look, fonts);
        let mut made = Self::with_picture(image, picture, (w, h), buttons, look, behavior, pinned, now);
        made.named.extend(text.named(at, &look));
        made
    }

    /// Puts the image at the top of `picture`, `w` by `h` before scaling, with the buttons on it.
    #[allow(clippy::too_many_arguments)]
    fn with_picture(
        image: &Image, mut picture: Image, (w, h): (i32, i32), buttons: &Buttons, look: Look, behavior: Behavior, pinned: bool, now: f64,
    ) -> Self {
        let (pw, ph) = (look.px(w), look.px(h));
        // As large as fits, in the middle.
        let share = (f64::from(pw) / f64::from(image.width)).min(f64::from(ph) / f64::from(image.height));
        let fit = |size: i32, most: i32| ((f64::from(size) * share).round() as i32).clamp(1, most);
        let (iw, ih) = (fit(image.width, pw), fit(image.height, ph));
        // A pixel less than the window would look like a line along its edge.
        let (iw, ih) = (if pw - iw <= 2 { pw } else { iw }, if ph - ih <= 2 { ph } else { ih });
        let small = image.scaled(iw, ih, look.surface);
        for (y, row) in small.pixels.chunks_exact(iw as usize).enumerate() {
            let start = ((y as i32 + (ph - ih) / 2) * pw + (pw - iw) / 2) as usize;
            picture.pixels[start..start + iw as usize].copy_from_slice(row);
        }
        let size = look.px(BUTTON);
        let place = |slot: Slot| {
            let (x, y) = slot.place(w, h);
            Rect::new(look_px(&look, x), look_px(&look, y), size, size)
        };
        let buttons = buttons.0.iter().map(|(button, slot)| (*button, place(*slot))).collect();
        let named = vec![Readable::new(Role::Picture, "Toast preview image", "Toast preview image", Rect::new(0, 0, pw, ph))];
        Self::made(picture, buttons, None, named, look, behavior, pinned, now)
    }

    pub fn message(card: Card, look: Look, mut behavior: Behavior, now: f64) -> Self {
        if card.action.is_some() {
            behavior.seconds = behavior.seconds.max(10.0);
        }
        let buttons = card.close.map(|place| (Button::Close, place)).into_iter().collect();
        let made = Self::made(card.picture, buttons, Some(card.action.unwrap_or(Rect::EMPTY)), card.named, look, behavior, false, now);
        Self { action_name: card.action_name, ..made }
    }

    #[allow(clippy::too_many_arguments)]
    fn made(
        picture: Image, buttons: Vec<(Button, Rect)>, message: Option<Rect>, named: Vec<Readable>, look: Look, behavior: Behavior, pinned: bool, now: f64,
    ) -> Self {
        Self {
            picture,
            buttons,
            message,
            named,
            points_at_action: false,
            action_name: String::new(),
            look,
            behavior,
            has_file: false,
            is_recording: false,
            pinned,
            way_out_is_clear: true,
            behind: 0,
            came: now,
            entry: ENTRY_MS,
            counting: (!pinned).then_some(now),
            left: behavior.seconds * 1000.0,
            pointed_at: false,
            pointer: Point::default(),
            focused: None,
            buttons_shown: (0.0, 0.0, f64::MIN),
            hovered: None,
            pressed: None,
            copied: None,
            leaving: None,
            leave_after_pointing: false,
            pressed_at: Point::default(),
            dragged: false,
            drag_shown: (0.0, 0.0, f64::MIN),
        }
    }

    /// Its text takes the place of another one in the same window, under a pointer that does not move.
    pub fn follow(&mut self, before: &Self, now: f64) {
        self.entry = SWAP_MS;
        if before.pointed_at {
            self.pointer_moved(before.pointer, now);
        }
    }

    /// It is the same one with another size, look or buttons, and goes on where it was.
    pub fn take_over(&mut self, before: Self) {
        let new = std::mem::replace(self, before);
        (self.picture, self.look, self.buttons, self.behavior) = (new.picture, new.look, new.buttons, new.behavior);
        (self.message, self.action_name, self.named) = (new.message, new.action_name, new.named);
        // Something else can be under the pointer now.
        (self.pressed, self.hovered, self.points_at_action) = (None, None, false);
    }

    /// For what changes nothing about how it looks now.
    pub fn set_behavior(&mut self, behavior: Behavior) {
        self.behavior = behavior;
    }

    pub fn is_message(&self) -> bool {
        self.message.is_some()
    }

    /// Where its surface can be glass: nowhere when it is only a picture. And the pictures, which stay as they are.
    pub fn glass(&self) -> (Rect, Vec<Rect>) {
        let (w, h) = self.size();
        let pictures: Vec<Rect> = self.readable(&str::to_owned).iter().filter(|part| part.role == Role::Picture).map(|part| part.place).collect();
        let all = Rect::new(0, 0, w, h);
        if pictures.contains(&all) { (Rect::EMPTY, Vec::new()) } else { (all, pictures) }
    }

    pub fn size(&self) -> (i32, i32) {
        (self.picture.width, self.picture.height)
    }

    pub fn is_pinned(&self) -> bool {
        self.pinned
    }

    pub fn is_pointed_at(&self) -> bool {
        self.pointed_at
    }

    pub fn is_dragged(&self) -> bool {
        self.dragged
    }

    pub fn is_leaving(&self) -> bool {
        self.leaving.is_some()
    }

    /// Some buttons are only there once the capture is saved.
    pub fn set_has_file(&mut self, has_file: bool) {
        self.has_file = has_file;
    }

    pub fn set_recording(&mut self, is_recording: bool) {
        self.is_recording = is_recording;
    }

    fn is_there(&self, button: Button) -> bool {
        (self.has_file || !button.needs_file()) && !(self.is_recording && button.needs_picture())
    }

    /// Everything on it, for tips and screen readers. `translate` gets English.
    pub fn readable(&self, translate: &dyn Fn(&str) -> String) -> Vec<Readable> {
        let says = |button: Button| match (button, self.copied) {
            (Button::Close, _) if self.is_message() => ("Close notification", "Close this notification."),
            (Button::Copy, Some((true, _))) => ("Copied", "Image copied to clipboard."),
            (Button::Copy, Some((false, _))) => ("Copy failed", "Could not copy the image. Try again."),
            _ => button.says(self.pinned, self.is_recording),
        };
        let buttons = self.buttons.iter().filter(|(button, _)| self.is_there(*button)).map(|(button, place)| {
            let (name, help) = says(*button);
            Readable { is_on: *button == Button::Pin && self.pinned, has_focus: self.focused == Some(Press::Button(*button)), ..Readable::new(Role::Button, name, help, *place) }
        });
        let mut all: Vec<Readable> = self.named.iter().cloned().chain(buttons).collect();
        for part in &mut all {
            (part.name, part.help) = (translate(&part.name), translate(&part.help));
        }
        if let Some(place) = self.message.filter(|action| !action.is_empty()) {
            let action = Readable { has_focus: self.focused == Some(Press::Action), ..Readable::new(Role::Button, &self.action_name, "", place) };
            all.insert(self.named.len(), action);
        }
        all
    }

    /// The tip for where someone points, and what it is about.
    pub fn tip(&self, translate: &dyn Fn(&str) -> String) -> Option<(Rect, String)> {
        let on_picture = |part: &Readable| part.role == Role::Picture && !self.is_message();
        let all = self.readable(translate);
        // Buttons are on top of the rest.
        let part = all.into_iter().rev().find(|part| self.pointed_at && part.place.contains(self.pointer))?;
        // Text that did not fit is read whole.
        let says = if part.role == Role::Text { part.name.clone() } else { part.help.clone() };
        (!on_picture(&part) && !says.is_empty()).then_some((part.place, says))
    }

    /// What the keyboard can go to.
    fn stops(&self) -> Vec<Press> {
        let action = self.message.filter(|action| !action.is_empty()).map(|_| Press::Action);
        action.into_iter().chain(self.buttons.iter().filter(|(button, _)| self.is_there(*button)).map(|(button, _)| Press::Button(*button))).collect()
    }

    /// It waits as long as the keyboard is on it.
    pub fn move_focus(&mut self, back: bool, now: f64) {
        let stops = self.stops();
        let count = stops.len();
        if count == 0 {
            return;
        }
        let next = match self.focused.and_then(|focused| stops.iter().position(|stop| *stop == focused)) {
            Some(at) => (at + if back { count - 1 } else { 1 }) % count,
            None => if back { count - 1 } else { 0 },
        };
        self.focused = Some(stops[next]);
        self.hold(now);
    }

    pub fn focused(&self) -> Option<Press> {
        self.focused.filter(|focused| self.stops().contains(focused))
    }

    pub fn focus_left(&mut self, now: f64) {
        if self.focused.take().is_some() && !self.pointed_at {
            self.let_go(now);
        }
    }

    fn at(&self, p: Point) -> Press {
        if self.message.is_some_and(|action| action.contains(p)) {
            return Press::Action;
        }
        let button = self.buttons.iter().find(|(button, place)| self.is_there(*button) && place.contains(p));
        button.map_or(Press::Picture, |(button, _)| Press::Button(*button))
    }

    pub fn pointer_moved(&mut self, p: Point, now: f64) {
        self.pointer = p;
        if !self.pointed_at {
            self.pointed_at = true;
            self.hold(now);
        }
        self.points_at_action = self.at(p) == Press::Action;
        self.hovered = match self.at(p) {
            Press::Button(button) => Some(button),
            _ => None,
        };
    }

    /// Someone uses it, so it does not go now.
    fn hold(&mut self, now: f64) {
        if self.leaving.take().is_some() {
            self.leave_after_pointing = true;
        }
        if let Some(since) = self.counting.take() {
            self.left = (self.left - (now - since)).max(100.0);
        }
        if self.buttons_shown.1 < 1.0 {
            self.show_buttons(1.0, now);
        }
    }

    pub fn pointer_left(&mut self, now: f64) {
        self.pointed_at = false;
        self.hovered = None;
        self.points_at_action = false;
        self.pressed = None;
        if self.focused.is_none() {
            self.let_go(now);
        }
    }

    fn let_go(&mut self, now: f64) {
        self.show_buttons(0.0, now);
        if self.pinned || self.dragged {
            return;
        }
        if std::mem::take(&mut self.leave_after_pointing) {
            self.dismiss(now);
        } else {
            self.counting = Some(now);
        }
    }

    pub fn pointer_pressed(&mut self, p: Point) {
        self.pressed = Some(self.at(p));
        self.pressed_at = p;
    }

    /// True once, when it is moved far enough with the button down. Then it is dragged until `drag_ended`.
    pub fn starts_drag(&mut self, p: Point, now: f64) -> bool {
        let far = self.look.px(5);
        let is_far = (p.x - self.pressed_at.x).abs() >= far || (p.y - self.pressed_at.y).abs() >= far;
        if self.dragged || !is_far || self.pressed != Some(Press::Picture) {
            return false;
        }
        (self.pressed, self.dragged, self.counting) = (None, true, None);
        self.drag_shown = (self.drag_visible(now), 1.0, now);
        true
    }

    /// One that should stay can be dragged into several apps. Any other goes when an app took it.
    pub fn drag_ended(&mut self, was_dropped: bool, is_pointed_at: bool, now: f64) {
        self.drag_shown = (self.drag_visible(now), 0.0, now);
        self.dragged = false;
        if was_dropped && !self.pinned {
            return self.dismiss(now);
        }
        if !is_pointed_at {
            self.pointer_left(now);
        }
    }

    fn drag_visible(&self, now: f64) -> f32 {
        let (from, to, since) = self.drag_shown;
        from + (to - from) * self.progress(since, BUTTONS_MS, now, ease_out) as f32
    }

    pub fn pointer_released(&mut self, p: Point) -> Option<Press> {
        self.pressed.take().filter(|pressed| *pressed == self.at(p))
    }

    pub fn toggle_pin(&mut self, now: f64) {
        self.set_pinned(!self.pinned, now);
    }

    pub fn set_pinned(&mut self, pinned: bool, now: f64) {
        self.pinned = pinned;
        self.leave_after_pointing = false;
        self.left = self.behavior.seconds * 1000.0;
        self.counting = (!pinned && !self.pointed_at && self.focused.is_none()).then_some(now);
    }

    /// The copy button says for a moment whether it worked.
    pub fn show_copied(&mut self, worked: bool, now: f64) {
        self.copied = Some((worked, now));
    }

    fn show_buttons(&mut self, to: f32, now: f64) {
        self.buttons_shown = (self.buttons_visible(now), to, now);
    }

    fn buttons_visible(&self, now: f64) -> f32 {
        let (from, to, since) = self.buttons_shown;
        from + (to - from) * self.progress(since, BUTTONS_MS, now, ease_out) as f32
    }

    fn progress(&self, since: f64, duration: f64, now: f64, ease: fn(f64) -> f64) -> f64 {
        if self.behavior.animations { ease(((now - since) / duration).clamp(0.0, 1.0)) } else { 1.0 }
    }

    /// How far it goes to be off the screen.
    pub fn way_out(&self) -> Point {
        let (w, h) = self.size();
        let more = self.look.px(24) + self.behind;
        match self.behavior.position {
            Position::Right => Point { x: w + more, y: 0 },
            Position::Left => Point { x: -w - more, y: 0 },
            Position::TopLeft | Position::TopRight => Point { x: 0, y: -h - more },
        }
    }

    pub fn dismiss(&mut self, now: f64) {
        if self.leaving.is_some() {
            return;
        }
        self.counting = None;
        self.leaving = Some(match self.behavior.fade {
            Some(seconds) => Leaving { since: now, duration: seconds * 1000.0, travel: Point::default(), fades: true, slides: false },
            None => {
                let (out, short) = (self.way_out(), self.look.px(SHORT_TRAVEL));
                let clear = self.way_out_is_clear;
                let travel = if clear { out } else { Point { x: out.x.signum() * short, y: out.y.signum() * short } };
                Leaving { since: now, duration: SLIDE_MS, travel, fades: !clear, slides: true }
            }
        });
    }

    pub fn frame(&mut self, now: f64) -> Frame {
        if let Some(since) = self.counting {
            if now - since >= self.left {
                self.dismiss(now);
            }
        }
        if self.copied.is_some_and(|(_, since)| now - since >= COPIED_MS) {
            self.copied = None;
        }
        let dragged = 1.0 - 0.12 * self.drag_visible(now);
        if let Some(leaving) = &self.leaving {
            let t = self.progress(leaving.since, leaving.duration, now, if leaving.slides { leave } else { ease_in_out });
            let gone = !self.behavior.animations || now - leaving.since >= leaving.duration;
            let part = |v: i32| (f64::from(v) * t).round() as i32;
            return Frame {
                opacity: if leaving.fades { 1.0 - t as f32 } else { 1.0 },
                offset: Point { x: part(leaving.travel.x), y: part(leaving.travel.y) },
                again_in: (!gone).then_some(0.0),
                gone,
            };
        }
        let moving = self.behavior.animations && (now - self.came < self.entry || now - self.buttons_shown.2 < BUTTONS_MS || now - self.drag_shown.2 < BUTTONS_MS);
        let next = [
            moving.then_some(0.0),
            self.counting.map(|since| self.left - (now - since)),
            self.copied.map(|(_, since)| COPIED_MS - (now - since)),
        ];
        Frame {
            opacity: self.progress(self.came, self.entry, now, ease_out) as f32 * dragged,
            offset: Point::default(),
            again_in: next.into_iter().flatten().reduce(f64::min),
            gone: false,
        }
    }

    pub fn draw(&self, to: &mut [u32], icons: &mut IconCache, now: f64) {
        let (w, h) = self.size();
        let mut canvas = Canvas::new(to, w, h, Rect::new(0, 0, w, h));
        canvas.copy(&self.picture.pixels);
        if let Some(action) = self.message {
            let radius = CONTROL_RADIUS as f32 * self.look.scale;
            if self.points_at_action {
                canvas.hover(action, radius, &self.look);
            }
            // Always there, not only while someone points at it.
            for (button, place) in &self.buttons {
                if self.hovered == Some(*button) {
                    canvas.hover(*place, radius, &self.look);
                }
                let size = self.look.px(12);
                let at = Rect::new(place.x + (place.w - size) / 2, place.y + (place.h - size) / 2, size, size);
                canvas.fill_mask(icons.get(button.icon(), false, size), at, self.look.text);
            }
            canvas.edge(Rect::new(0, 0, w, h), self.look.px(SURFACE_RADIUS) as f32, &self.look);
            self.draw_focus(&mut canvas);
            return round_corners(to, w, self.look.px(SURFACE_RADIUS) as f32);
        }
        let visible = self.buttons_visible(now);
        for (button, place) in &self.buttons {
            // What is pinned shows that it is.
            let is_on = *button == Button::Pin && self.pinned;
            let opacity = if is_on { visible.max(0.7) } else { visible };
            if opacity <= 0.0 || !self.is_there(*button) {
                continue;
            }
            let (icon, active) = match self.copied {
                Some((true, _)) if *button == Button::Copy => ("check", true),
                Some((false, _)) if *button == Button::Copy => ("warning", false),
                _ => (button.icon(), is_on || self.hovered == Some(*button)),
            };
            let faded = |c: Color| Color { a: (f32::from(c.a) * opacity + 0.5) as u8, ..c };
            let surface = if active { self.look.button_hovered } else { self.look.button };
            let radius = CONTROL_RADIUS as f32 * self.look.scale;
            canvas.fill_round(*place, radius, faded(surface));
            if self.look.has_contrast {
                let (width, line) = if active { (2, self.look.accent) } else { (1, self.look.text) };
                canvas.ring(*place, radius, self.look.px(width), faded(line));
            }
            let size = self.look.px(BUTTON_ICON);
            let at = Rect::new(place.x + (place.w - size) / 2, place.y + (place.h - size) / 2, size, size);
            canvas.fill_mask(icons.get(icon, active, size), at, faded(self.look.text));
        }
        canvas.edge(Rect::new(0, 0, w, h), self.look.px(SURFACE_RADIUS) as f32, &self.look);
        self.draw_focus(&mut canvas);
        round_corners(to, w, self.look.px(SURFACE_RADIUS) as f32);
        let dragged = self.drag_visible(now);
        if dragged > 0.0 {
            shrink(to, w, h, 1.0 - 0.04 * dragged);
        }
    }

    fn draw_focus(&self, canvas: &mut Canvas) {
        let place = match self.focused() {
            Some(Press::Button(button)) => self.place_of(button),
            Some(Press::Action) => self.message,
            _ => None,
        };
        if let Some(place) = place {
            let around = place.grow(self.look.px(2));
            let corners = [(around.x, around.y), (around.right(), around.y), (around.right(), around.bottom()), (around.x, around.bottom())];
            canvas.line(&corners.map(|(x, y)| Point { x, y }), true, 2.0 * self.look.scale, self.look.text);
        }
    }

    /// Where a button is in the window, for a menu under it.
    pub fn place_of(&self, button: Button) -> Option<Rect> {
        self.buttons.iter().find(|(other, _)| *other == button).map(|(_, place)| *place)
    }
}

/// Makes the picture smaller around its middle. Its colors are multiplied by how solid they are.
fn shrink(pixels: &mut [u32], w: i32, h: i32, scale: f32) {
    let from = pixels.to_vec();
    let get = |x: i32, y: i32| if x < 0 || y < 0 || x >= w || y >= h { 0 } else { from[(y * w + x) as usize] };
    let source = |at: i32, size: i32| (at as f32 + 0.5 - size as f32 / 2.0) / scale + size as f32 / 2.0 - 0.5;
    for y in 0..h {
        let sy = source(y, h);
        let (top, down) = (sy.floor(), sy - sy.floor());
        for x in 0..w {
            let sx = source(x, w);
            let (left, right) = (sx.floor(), sx - sx.floor());
            let (left, top) = (left as i32, top as i32);
            let parts = [
                (get(left, top), (1.0 - right) * (1.0 - down)),
                (get(left + 1, top), right * (1.0 - down)),
                (get(left, top + 1), (1.0 - right) * down),
                (get(left + 1, top + 1), right * down),
            ];
            let channel = |shift: u32| parts.iter().map(|(pixel, share)| (pixel >> shift & 255) as f32 * share).sum::<f32>() + 0.5;
            pixels[(y * w + x) as usize] = (channel(24) as u32) << 24 | (channel(16) as u32) << 16 | (channel(8) as u32) << 8 | channel(0) as u32;
        }
    }
}

fn look_px(look: &Look, size: i32) -> i32 {
    (size as f32 * look.scale).round() as i32
}

fn pack(c: Color) -> u32 {
    0xFF00_0000 | u32::from(c.r) << 16 | u32::from(c.g) << 8 | u32::from(c.b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Boxes;
    use serde_json::json;

    fn preview(buttons: serde_json::Value, fade: Option<f64>) -> Preview {
        let image = Image { pixels: vec![0xFF10_80C0; 1920 * 1080], width: 1920, height: 1080 };
        let look = Look::new(true, Color::rgb(76, 194, 255), 1.0);
        let behavior = Behavior { position: Position::Right, seconds: 4.0, fade, animations: true };
        Preview::new(&image, &Buttons::from(&buttons), look, behavior, false, 0.0)
    }

    #[test]
    fn sizes_are_those_of_csharp() {
        for (w, h) in [(1920, 1080), (800, 600), (1000, 500), (700, 900), (600, 600)] {
            let (pw, ph) = size_of(w, h, 0);
            let (from, to) = (f64::from(w) / f64::from(h), f64::from(pw) / f64::from(ph));
            assert!((to / from - 1.0).abs() < 0.06, "{w} {h}");
        }
        for (w, h) in [(300, 1000), (40, 40), (4000, 20), (20, 4000), (0, 0), (-5, 10)] {
            let (pw, ph) = size_of(w, h, 0);
            assert!((152..=332).contains(&pw) && (100..=220).contains(&ph), "{w} {h}: {pw} {ph}");
        }
        assert_eq!(size_of(1200, 500, 0).0, 332);
        assert_eq!(size_of(80, 60, 0), (160, 120));
    }

    #[test]
    fn one_with_text_has_it_under_the_picture_and_its_buttons_on_it() {
        let image = Image { pixels: vec![0xFF10_80C0; 1920 * 1080], width: 1920, height: 1080 };
        let look = Look::new(true, Color::rgb(76, 194, 255), 1.0);
        let behavior = Behavior { position: Position::Right, seconds: 4.0, fade: None, animations: true };
        let buttons = Buttons::from(&json!({"Extra": {"Print": 9}}));
        let mut p = Preview::titled(&image, ("Video recorded", "File copied to clipboard"), &buttons, look, behavior, false, 0.0, &mut Boxes);
        assert_eq!(p.size(), (320, 180 + 24 + 20 + 2 + 20));
        assert!(!p.is_message() && p.buttons.iter().all(|(_, place)| place.bottom() <= 180));
        let at = |p: &Preview, x: i32, y: i32| p.picture.pixels[(y * 320 + x) as usize];
        assert_eq!((at(&p, 100, 100), at(&p, 5, 190)), (0xFF10_80C0, pack(p.look.surface)));
        assert_ne!(at(&p, 20, 180 + 12 + 8), pack(p.look.surface));
        let texts: Vec<String> = p.readable(&str::to_owned).into_iter().filter(|part| part.role == Role::Text).map(|part| part.name).collect();
        assert_eq!(texts, ["Video recorded", "File copied to clipboard"]);
        // A recording has no picture to print.
        assert!(p.is_there(Button::Print));
        p.set_recording(true);
        assert!(!p.is_there(Button::Print) && p.is_there(Button::Copy));
    }

    #[test]
    fn goes_after_its_time_and_pointing_only_pauses_that() {
        let mut p = preview(json!({}), None);
        assert!(p.frame(50.0).opacity < 1.0);
        assert_eq!(p.frame(1000.0), Frame { opacity: 1.0, offset: Point::default(), again_in: Some(3000.0), gone: false });
        p.pointer_moved(Point { x: 100, y: 100 }, 3000.0);
        assert_eq!(p.frame(60_000.0).again_in, None);
        p.pointer_left(60_000.0);
        assert!(!p.is_leaving());
        p.frame(60_999.0);
        assert!(!p.is_leaving());
        p.frame(61_000.0);
        let half = p.frame(61_075.0);
        assert!(half.offset.x > 0 && half.offset.x < p.way_out().x && half.opacity == 1.0);
        assert!(p.frame(61_150.0).gone);
    }

    #[test]
    fn comes_back_when_pointed_at_while_it_leaves() {
        let mut p = preview(json!({}), Some(2.0));
        p.dismiss(0.0);
        assert!(p.frame(1000.0).opacity < 0.6);
        p.pointer_moved(Point { x: 1, y: 60 }, 1000.0);
        assert_eq!(p.frame(5000.0).opacity, 1.0);
        p.pointer_left(6000.0);
        assert!(p.is_leaving());
        assert!(p.frame(8000.0).gone);
    }

    #[test]
    fn stays_while_pinned() {
        let mut p = preview(json!({}), None);
        p.toggle_pin(100.0);
        assert_eq!(p.frame(1e9).again_in, None);
        p.toggle_pin(1e9);
        assert_eq!(p.frame(1e9 + 1.0).again_in, Some(3999.0));
    }

    fn message(title: &str, buttons_action: Option<&str>) -> Preview {
        let look = Look::new(true, Color::rgb(76, 194, 255), 1.0);
        let behavior = Behavior { position: Position::Right, seconds: 4.0, fade: None, animations: true };
        let message = crate::message::Message { title: title.into(), action: buttons_action.map(str::to_owned), ..Default::default() };
        Preview::message(message::draw(&message, &look, &mut Boxes, &mut IconCache::default(), true), look, behavior, 0.0)
    }

    #[test]
    fn buttons_have_names_and_tips() {
        let mut p = preview(json!({"ShowCopy": true, "ShowDelete": true}), None);
        let named = |p: &Preview| p.readable(&|text| format!("<{text}>"));
        let names = |p: &Preview| named(p).into_iter().filter(|part| part.role == Role::Button).map(|part| part.name).collect::<Vec<_>>();
        assert_eq!(names(&p), ["<Close preview>", "<Keep open>", "<Save preview>", "<Copy image>", "<Share>", "<Pin on top>"]);
        p.set_has_file(true);
        p.toggle_pin(0.0);
        p.show_copied(true, 0.0);
        assert_eq!(names(&p), ["<Close preview>", "<Let it close>", "<Save preview>", "<Copied>", "<Open in AI>", "<Delete file>", "<Share>", "<Pin on top>"]);
        assert!(named(&p).iter().all(|part| part.is_on == (part.name == "<Let it close>")));
        let tip = |p: &Preview| p.tip(&str::to_owned).map(|(_, text)| text);
        assert_eq!(tip(&p), None);
        p.pointer_moved(Point { x: 20, y: 20 }, 10.0);
        assert_eq!(tip(&p).unwrap(), "Let this preview close by itself again.");
        // The picture itself needs none.
        p.pointer_moved(Point { x: 150, y: 90 }, 10.0);
        assert_eq!(tip(&p), None);
        let long = "word ".repeat(80);
        let mut m = message(&long, None);
        m.pointer_moved(Point { x: 30, y: 20 }, 10.0);
        assert_eq!(tip(&m).as_deref(), Some(long.trim()));
    }

    #[test]
    fn the_keyboard_goes_around_and_holds_it() {
        let mut p = preview(json!({}), None);
        assert_eq!(p.focused(), None);
        p.move_focus(false, 1000.0);
        assert_eq!(p.focused(), Some(Press::Button(Button::Close)));
        p.move_focus(true, 1000.0);
        assert_eq!(p.focused(), Some(Press::Button(Button::Float)));
        assert_eq!(p.frame(60_000.0).again_in, None);
        p.pointer_moved(Point { x: 100, y: 90 }, 60_000.0);
        p.pointer_left(60_000.0);
        assert_eq!(p.frame(61_000.0).again_in, None);
        let (w, h) = p.size();
        let mut pixels = vec![0; (w * h) as usize];
        p.draw(&mut pixels, &mut IconCache::default(), 61_000.0);
        let place = p.place_of(Button::Float).unwrap();
        assert_eq!(pixels[((place.y - 2) * w + place.x + 16) as usize], pack(p.look.text));
        p.focus_left(61_000.0);
        assert_eq!((p.focused(), p.frame(61_000.0).again_in.is_some()), (None, true));
        let mut m = message("Nothing to pin yet", Some("Start"));
        m.move_focus(false, 0.0);
        assert_eq!(m.focused(), Some(Press::Action));
        // A button that is not there any more has no keyboard either.
        let mut p = preview(json!({"ShowDelete": true}), None);
        p.set_has_file(true);
        while p.focused() != Some(Press::Button(Button::Delete)) {
            p.move_focus(false, 0.0);
        }
        p.set_has_file(false);
        assert_eq!(p.focused(), None);
    }

    #[test]
    fn a_new_text_comes_faster_and_stays_while_pointed_at() {
        let mut old = message("one", None);
        old.pointer_moved(Point { x: 30, y: 20 }, 500.0);
        let mut new = message("two", None);
        new.came = 1000.0;
        new.follow(&old, 1000.0);
        assert!(new.frame(1050.0).opacity < 1.0);
        assert_eq!((new.frame(1100.0).opacity, new.frame(60_000.0).again_in), (1.0, None));
        assert!(!new.is_leaving());
    }

    #[test]
    fn one_that_is_made_again_goes_on_where_it_was() {
        let mut old = preview(json!({}), None);
        old.toggle_pin(100.0);
        old.set_has_file(true);
        let image = Image { pixels: vec![0xFF10_80C0; 1920 * 1080], width: 1920, height: 1080 };
        let mut new = Preview::new(&image, &Buttons::from(&json!({"ShowClose": false})), Look { scale: 2.0, ..old.look }, old.behavior, false, 5000.0);
        new.take_over(old);
        assert_eq!(new.size(), (664, 374));
        assert!(new.is_pinned() && new.has_file && new.place_of(Button::Close).is_none());
        assert_eq!(new.frame(5000.0), Frame { opacity: 1.0, offset: Point::default(), again_in: None, gone: false });
    }

    #[test]
    fn moves_only_a_little_when_something_is_in_the_way() {
        let mut p = preview(json!({}), None);
        let before = p.way_out();
        p.behind = 30;
        assert_eq!(p.way_out().x - before.x, 30);
        p.way_out_is_clear = false;
        p.dismiss(1000.0);
        let end = p.frame(1149.9);
        assert!(end.offset.x <= 40 && end.opacity < 0.1);
    }

    #[test]
    fn buttons_count_only_when_released_on_them_and_when_they_are_there() {
        let mut p = preview(json!({"ShowDelete": true}), None);
        let (close, delete) = (Point { x: 332 - 20, y: 20 }, Point { x: 332 - 60, y: 20 });
        p.pointer_pressed(close);
        assert_eq!(p.pointer_released(close), Some(Press::Button(Button::Close)));
        p.pointer_pressed(close);
        assert_eq!(p.pointer_released(delete), None);
        p.pointer_pressed(delete);
        assert_eq!(p.pointer_released(delete), Some(Press::Picture)); // not saved yet
        p.set_has_file(true);
        p.pointer_pressed(delete);
        assert_eq!(p.pointer_released(delete), Some(Press::Button(Button::Delete)));
    }

    #[test]
    fn dragging_makes_it_smaller_and_an_app_that_takes_it_ends_it() {
        let made = || {
            let mut preview = preview(json!({}), None);
            preview.pointer_moved(Point { x: 60, y: 60 }, 500.0);
            preview.pointer_pressed(Point { x: 60, y: 60 });
            preview
        };
        let mut preview = made();
        assert!(!preview.starts_drag(Point { x: 64, y: 56 }, 600.0));
        assert!(preview.starts_drag(Point { x: 65, y: 60 }, 600.0));
        assert!(!preview.starts_drag(Point { x: 90, y: 60 }, 610.0));
        preview.pointer_left(700.0);
        // It waits as long as it is dragged.
        let frame = preview.frame(60_000.0);
        assert!(!frame.gone && frame.again_in.is_none() && (frame.opacity - 0.88).abs() < 0.001);
        let (w, h) = preview.size();
        let mut pixels = vec![0; (w * h) as usize];
        preview.draw(&mut pixels, &mut IconCache::default(), 60_000.0);
        let middle = (h / 2 * w) as usize;
        assert_eq!((pixels[middle] >> 24, pixels[middle + w as usize / 2] >> 24), (0, 255));
        preview.drag_ended(true, false, 60_000.0);
        assert!(preview.is_leaving());

        let mut preview = made();
        assert!(preview.starts_drag(Point { x: 60, y: 90 }, 600.0));
        preview.drag_ended(false, false, 700.0);
        assert!(!preview.is_leaving() && preview.frame(60_000.0).again_in.is_some());
        // A button is not dragged.
        let mut preview = made();
        let button = preview.place_of(Button::Close).unwrap();
        preview.pointer_pressed(Point { x: button.x + 2, y: button.y + 2 });
        assert!(!preview.starts_drag(Point { x: 5, y: 90 }, 600.0));
    }

    #[test]
    fn stack_makes_room_from_the_oldest() {
        assert_eq!(too_many(&[200, 200, 200], 200, 1000, 8), 0);
        assert_eq!(too_many(&[200, 200, 200], 200, 700, 8), 1);
        assert_eq!(too_many(&[200, 200, 200], 900, 700, 8), 3);
        let work = Rect::new(0, 0, 1000, 800);
        assert_eq!(place(Position::Right, 300, 200, work, 8, 208), Point { x: 692, y: 384 });
        assert_eq!(place(Position::TopLeft, 300, 200, work, 8, 208), Point { x: 8, y: 216 });
    }

    #[test]
    fn draws_buttons_only_when_pointed_at_and_has_round_corners() {
        let mut p = preview(json!({}), None);
        let (w, h) = p.size();
        let mut icons = IconCache::default();
        let mut draw = |p: &Preview, now: f64| {
            let mut pixels = vec![0; (w * h) as usize];
            p.draw(&mut pixels, &mut icons, now);
            pixels
        };
        let plain = draw(&p, 500.0);
        assert_eq!((plain[0], plain[(w * h / 2 + w / 2) as usize]), (0, 0xFF10_80C0));
        p.pointer_moved(Point { x: 150, y: 90 }, 500.0);
        let pointed = draw(&p, 1000.0);
        assert_eq!(pointed[(10 * w + 20) as usize], pack(p.look.button));
        assert_ne!(plain, pointed);
    }

    #[test]
    fn it_always_goes_in_the_end_whatever_was_done_with_it() {
        for seed in 1..=400_u64 {
            let mut state = seed << 20;
            let mut below = |n: u64| {
                state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
                let mixed = (state ^ state >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                ((mixed ^ mixed >> 27).wrapping_mul(0x94D0_49BB_1331_11EB) >> 33) % n
            };
            let mut p = preview(json!({}), (seed % 3 == 0).then_some(1.0));
            p.behavior.animations = seed % 5 != 0;
            let (mut now, mut did) = (0.0, Vec::new());
            let (w, h) = p.size();
            for _ in 0..40 {
                now += (below(4) * below(900)) as f64;
                let at = Point { x: below(w as u64) as i32, y: below(h as u64) as i32 };
                let what = below(12);
                did.push((what, at, now));
                match what {
                    0..=2 => p.pointer_moved(at, now),
                    3 => p.pointer_left(now),
                    4 => p.pointer_pressed(at),
                    5 => drop(p.pointer_released(at)),
                    6 => p.move_focus(at.x % 2 == 0, now),
                    7 => p.focus_left(now),
                    8 => p.toggle_pin(now),
                    9 if p.is_dragged() => p.drag_ended(at.x % 2 == 0, at.y % 2 == 0, now),
                    9 => drop(p.starts_drag(at, now)),
                    10 => p.show_copied(at.x % 2 == 0, now),
                    _ => p.dismiss(now),
                }
                let frame = p.frame(now);
                assert!((0.0..=1.0).contains(&frame.opacity) && frame.again_in.is_none_or(|wait| wait >= 0.0), "{seed}: {frame:?} {did:?}");
                if frame.gone {
                    break;
                }
            }
            // Everybody goes away, and nobody asks for a picture but the preview itself.
            if p.is_dragged() {
                p.drag_ended(false, false, now);
            }
            p.pointer_left(now);
            p.focus_left(now);
            if p.is_pinned() {
                p.toggle_pin(now);
            }
            let end = now + 20_000.0;
            loop {
                let frame = p.frame(now);
                if frame.gone {
                    break;
                }
                let Some(wait) = frame.again_in else { panic!("{seed}: it stays for ever: {did:?}") };
                now += wait.max(8.0);
                assert!(now < end, "{seed}: it stays too long: {did:?}");
            }
        }
    }
}
