//! A picture that moves and shows how a screenshot is taken: shortcut, draw, drag, paste. Every picture of it comes from
//! the time alone, so a step can also be shown standing still.

use oddsnap_core::geometry::Rect;
use oddsnap_core::icons::IconCache;
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, Look, DIM};
use oddsnap_core::text::{Fonts, Mask, Style};
use oddsnap_drawing::path::{ellipse, round_rect, Figure, P};
use oddsnap_drawing::surface::{scaled, Surface};
use oddsnap_languages::Texts;

/// Where each step starts, in seconds, and then how long all of it takes.
pub const LOOP_STARTS: [f64; 5] = [0.0, 2.4, 6.8, 10.0, 12.8];
/// Letting go of the selection takes the screenshot, so drawing comes before it.
pub const STEPS: [(&str, &str, &str); 4] = [
    ("press", "Press your shortcut", "The screen freezes and the toolbar appears."),
    ("draw", "Draw on the screen", "Open the More menu, pick a tool and paint. Skip this if you don't need it."),
    ("drag", "Drag over what you want", "Choose Rectangle select and drag. Letting go takes the screenshot."),
    ("paste", "Paste it anywhere", "By default it's copied, and a preview pops up."),
];

/// The scene. All places below are in it.
const WIDTH: f32 = 520.0;
const HEIGHT: f32 = 292.0;
type Area = (f32, f32, f32, f32);

const KEYS_PRESSED: f64 = 1.3;
const BAR_SHOWN: f64 = 1.5;
/// The keys and the bar are both there.
const KEYS_LEAVE: f64 = BAR_SHOWN + 0.2;
const MORE_CLICKED: f64 = 3.1;
const DRAW_CLICKED: f64 = 4.0;
const STROKE: (f64, f64) = (4.6, 6.2);
const RECT_CLICKED: f64 = 7.5;
const DRAG: (f64, f64) = (8.2, 9.7);
const PREVIEW_SHOWN: f64 = 10.2;

const BAR: Area = (150.0, 12.0, 220.0, 38.0);
const MENU: Area = (236.0, 58.0, 118.0, 104.0);
const CHART: Area = (196.0, 110.0, 150.0, 104.0);
const BARS: [f32; 8] = [0.42, 0.52, 0.48, 0.63, 0.58, 0.72, 0.96, 0.78];
const HIGHEST: usize = 6;
const SELECTION: Area = (158.0, 84.0, 226.0, 152.0);
const PREVIEW: Area = (WIDTH - 182.0, HEIGHT - 152.0, 170.0, 140.0);
const BAR_ICONS: [&str; 6] = ["rect", "ocr", "picker", "more", "color", "close"];
const MENU_ITEMS: [(&str, &str); 3] = [("draw", "Draw"), ("arrow", "Arrow"), ("text", "Text")];
const RED: Color = Color::rgb(0xFF, 0x3B, 0x30);
const WHITE: Color = Color::rgb(255, 255, 255);
const LINE: Color = Color::rgb(0xD5, 0xD9, 0xE0);
const POINTER: [P; 7] = [(0.0, 0.0), (0.0, 17.0), (4.2, 13.2), (7.0, 19.6), (10.0, 18.3), (7.3, 12.1), (12.6, 12.1)];

pub fn step_at(time: f64) -> usize {
    (1..STEPS.len()).rev().find(|step| time >= LOOP_STARTS[*step]).unwrap_or(0)
}

/// Where it is after so many seconds. When nothing should move it stays where all that a step explains can be seen.
pub fn time(seconds: f64, moves: bool) -> f64 {
    let time = seconds.max(0.0) % LOOP_STARTS[STEPS.len()];
    if moves { time } else { [KEYS_LEAVE, 6.5, DRAG.1 - 0.05, 11.5][step_at(time)] }
}

/// From 0 to 1, slow at both ends.
fn progress(time: f64, from: f64, to: f64) -> f32 {
    let t = ((time - from) / (to - from)).clamp(0.0, 1.0);
    (t * t * (3.0 - 2.0 * t)) as f32
}

fn between(a: P, b: P, t: f32) -> P {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn bar_button(index: usize) -> P {
    (BAR.0 + 25.0 + index as f32 * 34.0, BAR.1 + BAR.3 / 2.0)
}

/// On a circle around the highest bar, as if drawn by hand.
fn stroke_point(t: f32) -> P {
    let angle = -1.9 + t * std::f32::consts::PI * 2.08;
    let radius = 24.0 + 2.5 * (angle * 2.0).sin();
    (318.0 + angle.cos() * radius * 1.12, 140.0 + angle.sin() * radius)
}

/// Keeps what is the same in every picture.
#[derive(Default)]
pub struct Demo {
    desktop: Option<Image>,
    preview: Option<Image>,
    icons: IconCache,
}

/// How one picture is drawn: `scale` is dots for each part of the scene.
struct Scene<'a> {
    scale: f32,
    look: &'a Look,
    selected: Color,
    fonts: &'a mut dyn Fonts,
    icons: &'a mut IconCache,
}

impl Demo {
    /// `keys` are those of the shortcut, `wallpaper` is what is behind it. As wide as asked for.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, width: i32, time: f64, keys: &[&str], look: &Look, texts: &Texts, wallpaper: &Image, fonts: &mut dyn Fonts) -> Image {
        let width = width.max(1);
        let scale = width as f32 / WIDTH;
        let height = (HEIGHT * scale).round() as i32;
        if self.desktop.as_ref().is_none_or(|desktop| desktop.width != width) {
            let desktop = desktop(width, height, scale, wallpaper);
            self.preview = Some(preview(&desktop, scale));
            self.desktop = Some(desktop);
        }
        let mut picture = self.desktop.clone().expect("it was just made");
        let selected = if look.text.r > 128 { Color::argb(21, 255, 255, 255) } else { Color::argb(15, 0, 0, 0) };
        let mut scene = Scene { scale, look, selected, fonts, icons: &mut self.icons };
        draw_stroke(&mut picture, scale, progress(time, STROKE.0, STROKE.1));
        if (BAR_SHOWN..DRAG.0).contains(&time) {
            scene.layer(&mut picture, progress(time, BAR_SHOWN, BAR_SHOWN + 0.25), |scene, to| scene.bar(to, time));
        }
        if (MORE_CLICKED..DRAW_CLICKED + 0.15).contains(&time) {
            scene.layer(&mut picture, progress(time, MORE_CLICKED, MORE_CLICKED + 0.15), |scene, to| scene.menu(to, time, texts));
        }
        if (DRAG.0..PREVIEW_SHOWN).contains(&time) {
            selection(&mut picture, scale, progress(time, DRAG.0, DRAG.1));
        }
        if time >= PREVIEW_SHOWN {
            let away = (1.0 - progress(time, PREVIEW_SHOWN, PREVIEW_SHOWN + 0.35)) * 190.0;
            scene.preview(&mut picture, away, self.preview.as_ref().expect("made with the desktop"), texts);
        }
        if time < BAR_SHOWN + 0.5 {
            let shown = progress(time, 0.15, 0.45) * (1.0 - progress(time, KEYS_LEAVE, BAR_SHOWN + 0.5));
            let is_down = (KEYS_PRESSED..KEYS_PRESSED + 0.3).contains(&time);
            scene.layer(&mut picture, shown, |scene, to| scene.keys(to, keys, is_down));
        }
        if (BAR_SHOWN..PREVIEW_SHOWN).contains(&time) {
            draw_pointer(&mut picture, scale, time);
        }
        picture
    }
}

fn everything(image: &Image) -> Rect {
    Rect::new(0, 0, image.width, image.height)
}

fn times(area: Area, scale: f32) -> Area {
    (area.0 * scale, area.1 * scale, area.2 * scale, area.3 * scale)
}

fn on_pixels(area: Area, scale: f32) -> Rect {
    let (x, y, w, h) = times(area, scale);
    Rect::edges(x.round() as i32, y.round() as i32, (x + w).round() as i32, (y + h).round() as i32)
}

fn fill(to: &mut Surface, area: Area, radius: f32, scale: f32, color: Color) {
    to.fill(&[round_rect(times(area, scale), radius * scale)], color);
}

fn circle(middle: P, radius: f32, scale: f32) -> Figure {
    ellipse(times((middle.0 - radius, middle.1 - radius, radius * 2.0, radius * 2.0), scale))
}

/// A report with a chart that is worth pointing at.
fn desktop(width: i32, height: i32, scale: f32, wallpaper: &Image) -> Image {
    let mut picture = Image { pixels: vec![0xFF00_0000; (width * height) as usize], width, height };
    let all = everything(&picture);
    let mut to = Surface::new(&mut picture, all);
    let art = scaled(wallpaper, width, (width * wallpaper.height / wallpaper.width.max(1)).max(1));
    to.picture(&art, Rect::new(0, (height - art.height) / 2, art.width, art.height), 1.0);
    fill(&mut to, (112.0, 62.0, 300.0, 200.0), 8.0, scale, WHITE);
    fill(&mut to, (132.0, 78.0, 92.0, 7.0), 3.0, scale, Color::rgb(0x9A, 0xA3, 0xB2));
    for (y, w) in [(94.0, 220.0), (226.0, 258.0), (238.0, 200.0)] {
        fill(&mut to, (132.0, y, w, 5.0), 2.0, scale, LINE);
    }
    let (step, bottom) = (CHART.2 / BARS.len() as f32, CHART.1 + CHART.3);
    for (i, share) in BARS.iter().enumerate() {
        let color = if i == HIGHEST { Color::rgb(0x1D, 0x5F, 0xD0) } else { Color::rgb(0xB5, 0xCA, 0xF2) };
        let high = CHART.3 * share;
        fill(&mut to, (CHART.0 + i as f32 * step + 2.0, bottom - high, step - 4.0, high), 2.0, scale, color);
    }
    fill(&mut to, (CHART.0, bottom, CHART.2, 1.0), 0.0, scale, LINE);
    picture
}

/// What was selected, with the drawing on it, as large as it is in the preview.
fn preview(desktop: &Image, scale: f32) -> Image {
    let mut picture = desktop.clone();
    draw_stroke(&mut picture, scale, 1.0);
    let (w, h) = (PREVIEW.2 - 16.0, 98.0);
    // It fills the preview, and what is too high is cut off below.
    let part = on_pixels((SELECTION.0, SELECTION.1, SELECTION.2, SELECTION.2 * h / w), scale).intersect(everything(desktop));
    let rows = (part.y..part.bottom()).flat_map(|y| {
        let start = (y * picture.width + part.x) as usize;
        picture.pixels[start..start + part.w as usize].iter().copied()
    });
    let cut = Image { pixels: rows.collect(), width: part.w, height: part.h };
    scaled(&cut, ((w * scale).round() as i32).max(1), ((h * scale).round() as i32).max(1))
}

fn draw_stroke(picture: &mut Image, scale: f32, amount: f32) {
    let last = (60.0 * amount) as i32;
    if last < 1 {
        return;
    }
    let points = (0..=last).map(|i| stroke_point(i as f32 / 60.0)).map(|(x, y)| (x * scale, y * scale)).collect();
    let all = everything(picture);
    Surface::new(picture, all).stroke(&[Figure::open(points)], 4.0 * scale, RED);
}

fn selection(picture: &mut Image, scale: f32, amount: f32) {
    let shown = (SELECTION.0, SELECTION.1, SELECTION.2 * amount, SELECTION.3 * amount);
    let (all, hole) = (everything(picture), on_pixels(shown, scale));
    let mut to = Surface::new(picture, all);
    for around in all.around(hole) {
        to.fill_rect(around, DIM);
    }
    let line = ((2.0 * scale).round() as i32).max(1);
    for side in hole.grow(line).around(hole) {
        to.fill_rect(side, WHITE);
    }
}

fn draw_pointer(picture: &mut Image, scale: f32, time: f64) {
    let (rest, item) = ((400.0, 210.0), (MENU.0 + 50.0, MENU.1 + 20.0));
    let (start, end) = ((SELECTION.0, SELECTION.1), (SELECTION.0 + SELECTION.2, SELECTION.1 + SELECTION.3));
    let at = match time {
        t if t < MORE_CLICKED => between(rest, bar_button(3), progress(t, 2.4, MORE_CLICKED - 0.1)),
        t if t < DRAW_CLICKED => between(bar_button(3), item, progress(t, MORE_CLICKED + 0.2, DRAW_CLICKED - 0.2)),
        t if t < STROKE.0 => between(item, stroke_point(0.0), progress(t, DRAW_CLICKED + 0.1, STROKE.0)),
        t if t < STROKE.1 => stroke_point((60.0 * progress(t, STROKE.0, STROKE.1)).floor() / 60.0),
        t if t < RECT_CLICKED => between(stroke_point(1.0), bar_button(0), progress(t, STROKE.1 + 0.5, RECT_CLICKED - 0.1)),
        t if t < DRAG.0 => between(bar_button(0), start, progress(t, RECT_CLICKED + 0.1, DRAG.0)),
        t => between(start, end, progress(t, DRAG.0, DRAG.1)),
    };
    let all = everything(picture);
    let mut to = Surface::new(picture, all);
    // A ring with each click, and one that stays while the button is down.
    for click in [MORE_CLICKED, DRAW_CLICKED, RECT_CLICKED] {
        let age = ((time - click) / 0.35) as f32;
        if (0.0..1.0).contains(&age) {
            to.stroke(&[circle(at, 6.0 + 14.0 * age, scale)], 2.5 * scale, Color::argb((220.0 * (1.0 - age)) as u8, 255, 255, 255));
        }
    }
    if (STROKE.0..STROKE.1).contains(&time) || (DRAG.0..DRAG.1).contains(&time) {
        to.fill(&[circle(at, 10.0, scale)], Color::argb(90, 255, 255, 255));
        to.stroke(&[circle(at, 10.0, scale)], scale, Color::argb(120, 0, 0, 0));
    }
    let pointer = [Figure::closed(POINTER.iter().map(|(x, y)| ((x + at.0) * scale, (y + at.1) * scale)).collect())];
    to.fill(&pointer, WHITE);
    to.stroke(&pointer, 1.2 * scale, Color::rgb(0, 0, 0));
}

impl Scene<'_> {
    /// All that `draw` puts there gets see-through as one.
    fn layer(&mut self, picture: &mut Image, opacity: f32, draw: impl FnOnce(&mut Self, &mut Surface)) {
        if opacity <= 0.0 {
            return;
        }
        let all = everything(picture);
        if opacity >= 1.0 {
            return draw(self, &mut Surface::new(picture, all));
        }
        let mut layer = Image { pixels: vec![0; picture.pixels.len()], ..*picture };
        draw(self, &mut Surface::new(&mut layer, all));
        Surface::new(picture, all).picture(&layer, all, opacity);
    }

    fn surface(&self, to: &mut Surface, area: Area) {
        fill(to, area, 8.0, self.scale, self.look.surface);
    }

    fn icon(&mut self, to: &mut Surface, id: &str, middle: P, size: f32, color: Color) {
        let size = ((size * self.scale).round() as i32).max(1);
        let cover = self.icons.get(id, false, size).to_vec();
        let at = |middle: f32| (middle * self.scale - size as f32 / 2.0).round() as i32;
        to.letters(&Mask { cover, width: size, height: size }, (at(middle.0), at(middle.1)), color);
    }

    /// In the middle of its height. What is wider than `most` ends with dots.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, to: &mut Surface, text: &str, at: P, size: f32, bold: bool, color: Color, is_centered: bool, most: f32) {
        let style = if bold { Style::bold(size * self.scale) } else { Style::plain(size * self.scale) };
        let most = (most * self.scale) as i32;
        let mut shown = text.to_owned();
        let mut left = text.chars().count();
        while left > 0 && self.fonts.measure(&shown, &style).0 > most {
            left -= 1;
            shown = text.chars().take(left).collect::<String>().trim_end().to_owned() + "\u{2026}";
        }
        let letters = self.fonts.draw(&shown, &style);
        let x = at.0 * self.scale - if is_centered { letters.width as f32 / 2.0 } else { 0.0 };
        to.letters(&letters, (x.round() as i32, (at.1 * self.scale - letters.height as f32 / 2.0).round() as i32), color);
    }

    fn bar(&mut self, to: &mut Surface, time: f64) {
        self.surface(to, BAR);
        // Drawing is in the More menu, so that button is the chosen one meanwhile.
        let chosen = if (DRAW_CLICKED..RECT_CLICKED).contains(&time) { 3 } else { 0 };
        let has_menu = (MORE_CLICKED..DRAW_CLICKED).contains(&time);
        for (i, icon) in BAR_ICONS.iter().enumerate() {
            let middle = bar_button(i);
            if i == chosen || i == 3 && has_menu {
                let color = if i == chosen { self.look.accent } else { self.selected };
                fill(to, (middle.0 - 15.0, middle.1 - 15.0, 30.0, 30.0), 4.0, self.scale, color);
            }
            if *icon == "color" {
                to.fill(&[circle(middle, 7.0, self.scale)], RED);
            } else {
                let color = if i == chosen { self.look.on_accent } else { self.look.text };
                self.icon(to, icon, middle, 17.0, color);
            }
        }
    }

    fn menu(&mut self, to: &mut Surface, time: f64, texts: &Texts) {
        self.surface(to, MENU);
        for (i, (icon, label)) in MENU_ITEMS.iter().enumerate() {
            let (x, y, w) = (MENU.0 + 4.0, MENU.1 + 4.0 + i as f32 * 32.0, MENU.2 - 8.0);
            if i == 0 && time > MORE_CLICKED + 0.5 {
                fill(to, (x, y + 1.0, w, 30.0), 4.0, self.scale, self.selected);
            }
            self.icon(to, icon, (x + 18.0, y + 16.0), 15.0, self.look.text);
            self.text(to, &texts.translate(label), (x + 34.0, y + 16.0), 12.0, false, self.look.text, false, w - 38.0);
        }
    }

    fn preview(&mut self, picture: &mut Image, away: f32, shown: &Image, texts: &Texts) {
        let all = everything(picture);
        let to = &mut Surface::new(picture, all);
        let x = PREVIEW.0 + away;
        self.surface(to, (x, PREVIEW.1, PREVIEW.2, PREVIEW.3));
        let at = |place: f32| (place * self.scale).round() as i32;
        let mut round = shown.clone();
        oddsnap_core::canvas::round_corners(&mut round.pixels, round.width, 4.0 * self.scale);
        to.picture(&round, Rect::new(at(x + 8.0), at(PREVIEW.1 + 8.0), shown.width, shown.height), 1.0);
        let place = (x + 12.0, PREVIEW.1 + PREVIEW.3 - 17.0);
        self.text(to, &texts.translate("Copied to clipboard"), place, 12.0, true, self.look.text, false, PREVIEW.2 - 24.0);
    }

    fn keys(&mut self, to: &mut Surface, keys: &[&str], is_down: bool) {
        let style = Style::bold(18.0 * self.scale);
        let widths: Vec<f32> = keys.iter().map(|key| (self.fonts.measure(key, &style).0 as f32 / self.scale + 26.0).max(46.0)).collect();
        let mut x = (WIDTH - widths.iter().sum::<f32>() - 10.0 * keys.len().saturating_sub(1) as f32) / 2.0;
        let y = if is_down { 128.0 } else { 124.0 };
        for (key, w) in keys.iter().zip(widths) {
            let (back, ink) = if is_down { (self.look.accent, self.look.on_accent) } else { (self.look.surface, self.look.text) };
            fill(to, (x, y, w, 44.0), 8.0, self.scale, back);
            self.text(to, key, (x + w / 2.0, y + 22.0), 20.0, true, ink, true, WIDTH);
            x += w + 10.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::text::Boxes;

    #[test]
    fn each_moment_belongs_to_a_step() {
        assert_eq!([0.0, 2.39, 2.4, 7.0, 10.0, 12.7].map(step_at), [0, 0, 1, 2, 3, 3]);
        assert_eq!((time(13.0, true) * 10.0).round(), 2.0);
        assert_eq!(LOOP_STARTS[..4].iter().map(|start| step_at(time(*start, false))).collect::<Vec<_>>(), [0, 1, 2, 3]);
    }

    /// With ODDSNAP_PICTURES it also writes them there, to look at.
    #[test]
    fn it_shows_what_happens() {
        let bytes = std::fs::read("../../src/OddSnap/Assets/wallpaper.png").unwrap();
        let wallpaper = oddsnap_pictures::open::read(&bytes).unwrap();
        let (texts, mut demo) = (Texts::new("en", "en"), Demo::default());
        let look = Look::new(true, Color::rgb(76, 194, 255), 1.0);
        let mut draw = |time| demo.draw(520, time, &["Alt", "Shift", "S"], &look, &texts, &wallpaper, &mut Boxes);
        let quiet = draw(0.0);
        assert_eq!((quiet.width, quiet.height), (520, 292));
        let at = |picture: &Image, x: i32, y: i32| picture.pixels[(y * 520 + x) as usize];
        assert_eq!(at(&quiet, 300, 70), 0xFFFF_FFFF);
        // The selection is as light as before, and all around it is dark.
        let selected = draw(9.8);
        assert_eq!(at(&selected, 300, 90), 0xFFFF_FFFF);
        assert!(at(&selected, 300, 70) & 255 < 200);
        // The circle is there, and then it is in the preview too.
        let is_red = |pixel: u32| pixel >> 16 & 255 > 200 && pixel & 255 < 90;
        assert!(!quiet.pixels.iter().any(|pixel| is_red(*pixel)));
        let last = draw(12.0);
        assert!((350..510).any(|x| (150..250).any(|y| is_red(at(&last, x, y)))));
        if let Ok(folder) = std::env::var("ODDSNAP_PICTURES") {
            for time in [1.4, 3.8, 5.5, 9.0, 12.0] {
                std::fs::write(format!("{folder}/demo {time}.png"), draw(time).png().unwrap()).unwrap();
            }
        }
    }
}
