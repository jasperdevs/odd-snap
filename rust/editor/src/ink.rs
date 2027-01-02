//! What every bar and popup is drawn with. Sizes and colors are those of `UiChrome.cs`, `WindowsDockRenderer.cs` and
//! `Theme.cs`.

use oddsnap_core::canvas::Canvas;
use oddsnap_core::geometry::Rect;
use oddsnap_core::icons::{render, IconCache};
use oddsnap_core::look::{Color, Look, CONTROL_RADIUS, SURFACE_RADIUS};
use oddsnap_core::text::{Fonts, Style};
use std::collections::HashMap;

pub type P = (f32, f32);
/// Left, top, width and height.
pub type Area = (f32, f32, f32, f32);

const CHEVRON: &str = "M4.15 7.65a.5.5 0 0 1 .7 0L10 12.79l5.15-5.14a.5.5 0 0 1 .7.7l-5.5 5.5a.5.5 0 0 1-.7 0l-5.5-5.5a.5.5 0 0 1 0-.7Z";
const STAR: &str = "M10 1.6 12.6 6.9 18.4 7.7 14.2 11.8 15.2 17.6 10 14.9 4.8 17.6 5.8 11.8 1.6 7.7 7.4 6.9ZM10 3.9 8.1 7.8 3.8 8.4 6.9 11.5 6.2 15.7 10 13.7 13.8 15.7 13.1 11.5 16.2 8.4 11.9 7.8Z";
const STAR_FILLED: &str = "M10 1.6 12.6 6.9 18.4 7.7 14.2 11.8 15.2 17.6 10 14.9 4.8 17.6 5.8 11.8 1.6 7.7 7.4 6.9Z";

const SPLIT: &str = "M10 2.48Q10 2.28 9.86 2.14Q9.72 2 9.5 2Q9.28 2 9.14 2.14Q9 2.28 9 2.48V17.48Q9 17.72 9.14 17.86Q9.28 18 9.5 18Q9.72 18 9.86 17.86Q10 17.72 10 17.48ZM4 4Q3.16 4 2.58 4.58Q2 5.16 2 6V14Q2 14.84 2.58 15.42Q3.16 16 4 16H8V15H4Q3.6 15 3.3 14.7Q3 14.4 3 14V6Q3 5.6 3.3 5.3Q3.6 5 4 5H8V4ZM11 4V5H15Q15.4 5 15.7 5.3Q16 5.6 16 6V14Q16 14.4 15.7 14.7Q15.4 15 15 15H11V16H15Q15.84 16 16.42 15.42Q17 14.84 17 14V6Q17 5.16 16.42 4.58Q15.84 4 15 4Z";
const SPEED: &str = "M10 2Q12.48 2 14.52 3.4Q16.56 4.8 17.46 7.08Q18.36 9.36 17.8 11.78Q17.24 14.2 15.44 15.88L15.36 15.92Q15.2 16.04 15 16Q14.8 15.96 14.7 15.8Q14.6 15.64 14.6 15.46Q14.6 15.28 14.76 15.12L15 14.88Q15.88 14 16.38 12.86Q16.88 11.72 16.96 10.52H15.48Q15.28 10.48 15.14 10.34Q15 10.2 15 10Q15 9.8 15.14 9.64Q15.28 9.48 15.48 9.52H17Q16.84 7.8 15.96 6.36Q15.08 4.92 13.64 4.04Q12.2 3.16 10.52 3V4.52Q10.48 4.72 10.34 4.86Q10.2 5 10 5Q9.8 5 9.66 4.86Q9.52 4.72 9.52 4.52V3Q7.16 3.2 5.4 4.72L6.48 5.76Q6.64 5.92 6.62 6.12Q6.6 6.32 6.46 6.46Q6.32 6.6 6.12 6.6Q5.92 6.6 5.76 6.48L4.72 5.4Q3.2 7.16 3 9.52H4.52Q4.72 9.52 4.86 9.66Q5 9.8 5 10Q5 10.2 4.86 10.34Q4.72 10.48 4.52 10.52H3.04Q3.12 11.72 3.62 12.86Q4.12 14 5 14.88L5.32 15.2Q5.4 15.36 5.38 15.56Q5.36 15.76 5.22 15.88Q5.08 16 4.9 16Q4.72 16 4.56 15.88Q2.76 14.2 2.2 11.78Q1.64 9.36 2.54 7.08Q3.44 4.8 5.48 3.4Q7.52 2 10 2ZM13.2 6.12Q13.32 6 13.5 6Q13.68 6 13.82 6.12Q13.96 6.24 13.98 6.42Q14 6.6 13.92 6.76L12.68 8.96L11.72 10.56L11.36 11.16Q11.24 11.36 11.04 11.56Q10.6 11.96 10 11.96Q9.4 11.96 8.98 11.52Q8.56 11.08 8.54 10.48Q8.52 9.88 8.92 9.44Q9.08 9.28 9.8 8.72Z";

/// Icons, also those that only the editor has.
#[derive(Default)]
pub struct Icons {
    shared: IconCache,
    own: HashMap<(&'static str, i32), Vec<u8>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Middle,
    Right,
}

pub struct Ink<'a, 'b> {
    pub to: &'a mut Canvas<'b>,
    pub look: &'a Look,
    pub fonts: &'a mut dyn Fonts,
    pub icons: &'a mut Icons,
}

pub fn is_dark(look: &Look) -> bool {
    look.is_dark()
}

pub fn secondary(look: &Look) -> Color {
    look.quiet()
}

fn strong_border(look: &Look) -> Color {
    if look.has_contrast { look.text } else { look.ink(34, 36) }
}

fn elevated(look: &Look) -> Color {
    if look.has_contrast { look.surface } else if is_dark(look) { Color::rgb(56, 56, 56) } else { Color::rgb(255, 255, 255) }
}

/// Behind and around a picture in the editor.
pub fn canvas_back(look: &Look) -> u8 {
    if is_dark(look) { 32 } else { 243 }
}

/// For the title of a window.
pub fn title_back(look: &Look) -> Color {
    let back = canvas_back(look);
    Color::rgb(back, back, back)
}

/// Behind the buttons at the bottom of the editor.
pub fn window_back(look: &Look) -> Color {
    if is_dark(look) { Color::rgb(28, 28, 28) } else { Color::rgb(245, 245, 245) }
}

pub fn faded(color: Color, alpha: u8) -> Color {
    Color { a: alpha, ..color }
}

pub fn body(look: &Look) -> Style {
    Style::plain(14.0 * look.scale)
}

pub fn floats(area: Rect) -> Area {
    (area.x as f32, area.y as f32, area.w as f32, area.h as f32)
}

pub fn grown(area: Area, by: f32) -> Area {
    (area.0 - by, area.1 - by, area.2 + by * 2.0, area.3 + by * 2.0)
}

fn outer(area: Area) -> Rect {
    Rect::edges(area.0.floor() as i32, area.1.floor() as i32, (area.0 + area.2).ceil() as i32, (area.1 + area.3).ceil() as i32)
}

/// How far a point is outside of a box with round corners. Less than 0 is inside.
fn outside(area: Area, radius: f32, p: P) -> f32 {
    let radius = radius.min(area.2 / 2.0).min(area.3 / 2.0);
    let (dx, dy) = ((p.0 - area.0 - area.2 / 2.0).abs() - area.2 / 2.0 + radius, (p.1 - area.1 - area.3 / 2.0).abs() - area.3 / 2.0 + radius);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
}

fn from_line(a: P, b: P, p: P) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let along = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(0.0001)).clamp(0.0, 1.0);
    (p.0 - a.0 - dx * along).hypot(p.1 - a.1 - dy * along)
}

impl Ink<'_, '_> {
    /// `away` says how far each point is outside of the shape.
    fn shape(&mut self, area: Rect, color: Color, away: impl Fn(P) -> f32) {
        if area.is_empty() {
            return;
        }
        let cover = |x: i32, y: i32| ((0.5 - away((x as f32 + 0.5, y as f32 + 0.5))).clamp(0.0, 1.0) * 255.0).round() as u8;
        let mask: Vec<u8> = (area.y..area.bottom()).flat_map(|y| (area.x..area.right()).map(move |x| (x, y))).map(|(x, y)| cover(x, y)).collect();
        self.to.fill_mask(&mask, area, color);
    }

    pub fn round(&mut self, area: Area, radius: f32, color: Color) {
        self.shape(outer(area), color, |p| outside(area, radius, p));
    }

    /// A line around a box, half inside and half outside.
    pub fn ring(&mut self, area: Area, radius: f32, width: f32, color: Color) {
        self.shape(outer(grown(area, width / 2.0 + 1.0)), color, |p| outside(area, radius, p).abs() - width / 2.0);
    }

    pub fn dot(&mut self, middle: P, radius: f32, color: Color) {
        self.round((middle.0 - radius, middle.1 - radius, radius * 2.0, radius * 2.0), radius, color);
    }

    pub fn line(&mut self, points: &[P], width: f32, color: Color) {
        let Some(first) = points.first() else { return };
        let edges = points.iter().fold((first.0, first.1, first.0, first.1), |all, p| (all.0.min(p.0), all.1.min(p.1), all.2.max(p.0), all.3.max(p.1)));
        let area = outer(grown((edges.0, edges.1, edges.2 - edges.0, edges.3 - edges.1), width / 2.0 + 1.0));
        self.shape(area, color, |p| points.windows(2).map(|ends| from_line(ends[0], ends[1], p)).fold(f32::MAX, f32::min) - width / 2.0);
    }

    // Text

    /// In the middle from top to bottom.
    pub fn text(&mut self, text: &str, style: &Style, area: Rect, side: Side, color: Color) {
        if text.is_empty() {
            return;
        }
        let mask = self.fonts.draw(text, style);
        let x = match side {
            Side::Left => area.x,
            Side::Middle => area.x + (area.w - mask.width) / 2,
            Side::Right => area.right() - mask.width,
        };
        self.to.fill_mask(&mask.cover, Rect::new(x, area.y + (area.h - mask.height) / 2, mask.width, mask.height), color);
    }

    /// The start of a text that is too long, with three dots.
    pub fn shortened(&mut self, text: &str, style: &Style, width: i32) -> String {
        shortened(self.fonts, text, style, width)
    }

    // Icons

    fn mask(&mut self, id: &'static str, filled: bool, size: i32) -> &[u8] {
        let own = match id {
            "chevron" => CHEVRON,
            "splitPart" => SPLIT,
            "speed" => SPEED,
            "star" if filled => STAR_FILLED,
            "star" => STAR,
            _ => return self.icons.shared.get(id, filled, size),
        };
        let name = if id == "star" && filled { "star filled" } else { id };
        self.icons.own.entry((name, size)).or_insert_with(|| render(own, size.max(1) as usize))
    }

    /// In the middle of an area.
    pub fn icon(&mut self, id: &'static str, filled: bool, size: i32, area: Rect, color: Color) {
        let at = Rect::new(area.x + (area.w - size) / 2, area.y + (area.h - size) / 2, size, size);
        let mask = self.mask(id, filled, size).to_vec();
        self.to.fill_mask(&mask, at, color);
    }

    // Parts of bars and popups

    pub fn surface(&mut self, area: Rect) {
        self.to.surface(area, self.look.px(SURFACE_RADIUS) as f32, self.look);
    }

    fn radius(&self) -> f32 {
        CONTROL_RADIUS as f32 * self.look.scale
    }

    pub fn control(&mut self, area: Rect, color: Color) {
        self.to.fill_round(area, self.radius(), color);
    }

    pub fn button(&mut self, area: Rect, is_on: bool, is_hovered: bool, is_pressed: bool) {
        let look = self.look;
        if look.has_contrast {
            if is_hovered || is_pressed {
                self.hover(area);
            } else if is_on {
                self.to.edge(area, self.radius(), look);
            }
            return;
        }
        if is_on {
            self.control(area, look.ink(21, 15));
        } else if is_pressed {
            self.control(area, look.ink(10, 6));
        }
        if is_hovered && (is_on || !is_pressed) {
            self.hover(area);
        }
    }

    /// The back of what the pointer is on.
    pub fn hover(&mut self, area: Rect) {
        self.to.hover(area, self.radius(), self.look);
    }

    /// The back of something that is always there, like a field.
    pub fn field(&mut self, area: Rect) {
        self.control(area, self.look.hover);
        self.to.edge(area, self.radius(), self.look);
    }

    pub fn accent_button(&mut self, area: Rect, is_hovered: bool, is_pressed: bool) {
        let alpha = if self.look.has_contrast { 255 } else if is_pressed { 204 } else if is_hovered { 230 } else { 255 };
        self.control(area, faded(self.look.accent, alpha));
    }

    /// One of several choices. Returns the color for what goes on it.
    pub fn choice(&mut self, area: Rect, is_chosen: bool, is_hovered: bool) -> Color {
        if is_chosen {
            self.accent_button(area, is_hovered, false);
            return self.look.on_accent;
        }
        self.button(area, false, is_hovered, false);
        self.look.text
    }

    /// Around the button the keyboard is on.
    pub fn focus_ring(&mut self, area: Rect) {
        let (area, radius) = (floats(area), self.radius());
        self.ring(grown(area, 1.0), radius + 1.0, 2.0, self.look.text);
        self.ring(grown(area, -0.5), radius - 0.5, 1.0, self.look.surface);
    }

    /// The color that is in use. One that hardly differs from the bar gets a ring.
    pub fn color_dot(&mut self, button: Rect, color: Color) {
        let size = self.look.px(16);
        let area = floats(Rect::new(button.x + (button.w - size) / 2, button.y + (button.h - size) / 2, size, size));
        self.round(area, size as f32 / 2.0, color);
        let under = self.look.surface;
        let apart = |a: u8, b: u8| i32::from(a).abs_diff(i32::from(b));
        if apart(color.r, under.r) + apart(color.g, under.g) + apart(color.b, under.b) <= 90 {
            self.ring(area, size as f32 / 2.0, 1.0, self.look.muted);
        }
    }

    /// Four pixels wide, with round ends. `first` of the rows that can be the first one is at the top.
    pub fn scroll_bar(&mut self, bar: ScrollBar) {
        let wide = 4.0 * self.look.scale;
        let (y, h) = bar.thumb();
        self.round((bar.x as f32, y as f32, wide, h as f32), wide / 2.0, faded(self.look.text, 139));
    }

    pub fn slider(&mut self, area: Rect, part: f32, is_on: bool) {
        let look = self.look;
        let (middle, left, long) = (area.y as f32 + area.h as f32 / 2.0, area.x as f32 + 9.0, area.w as f32 - 18.0);
        let thumb = left + part * long;
        let color = if is_on { look.accent } else { look.muted };
        self.round((left, middle - 2.0, long, 4.0), 2.0, strong_border(look));
        self.round((left, middle - 2.0, (thumb - left).max(4.0), 4.0), 2.0, color);
        self.dot((thumb, middle), 10.0, elevated(look));
        self.dot((thumb, middle), 5.0, color);
    }
}

/// Shows which rows of a long list are seen.
#[derive(Clone, Copy, Debug)]
pub struct ScrollBar {
    pub x: i32,
    pub y: i32,
    pub h: i32,
    pub first: usize,
    pub seen: usize,
    pub all: usize,
}

impl ScrollBar {
    /// Where the thumb is, and how long.
    fn thumb(self) -> (i32, i32) {
        let most = self.all.saturating_sub(self.seen).max(1) as i32;
        let long = (self.h * self.seen as i32 / self.all.max(1) as i32).max(12);
        (self.y + self.first as i32 * (self.h - long) / most, long)
    }

    /// The first row when the thumb is moved to this height.
    pub fn row_at(self, y: i32) -> usize {
        let (_, long) = self.thumb();
        let travel = (self.h - long).max(1);
        let to = (y - self.y - long / 2).clamp(0, travel);
        (f64::from(to) / f64::from(travel) * self.all.saturating_sub(self.seen) as f64).round_ties_even() as usize
    }
}

pub fn shortened(fonts: &mut dyn Fonts, text: &str, style: &Style, width: i32) -> String {
    if fonts.measure(text, style).0 <= width {
        return text.to_owned();
    }
    let letters: Vec<char> = text.chars().collect();
    let with_dots = |count: usize| letters[..count].iter().chain(['\u{2026}'].iter()).collect::<String>();
    // The longest that fits.
    let (mut fits, mut not) = (0, letters.len());
    while not - fits > 1 {
        let half = (fits + not) / 2;
        if fonts.measure(&with_dots(half), style).0 <= width { fits = half } else { not = half }
    }
    with_dots(fits)
}
