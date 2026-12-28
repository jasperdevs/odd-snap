//! The bar next to a text that is typed, and the popup with its outline and background. As in
//! `RegionOverlayForm.TextToolbar.cs` and `TextStylePopup.cs`.

use crate::ink::{body, faded, floats, grown, secondary, Ink, Side};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::look::Look;
use oddsnap_core::text::{Fonts, Style};
use oddsnap_drawing::{Text, TextBox};

const SIZES: [f32; 18] = [10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 32.0, 36.0, 40.0, 48.0, 56.0, 64.0, 72.0, 80.0, 96.0, 120.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Bold,
    Italic,
    Outline,
    Shadow,
    Background,
    /// More about the outline and the background.
    Style,
    Color,
    Smaller,
    Larger,
    Font,
}

impl Button {
    /// In English.
    pub fn tip(self) -> &'static str {
        match self {
            Self::Bold => "Bold",
            Self::Italic => "Italic",
            Self::Outline => "Outline",
            Self::Shadow => "Shadow",
            Self::Background => "Background",
            Self::Style => "Outline and background options",
            Self::Color => "Text color",
            Self::Smaller => "Decrease font size",
            Self::Larger => "Increase font size",
            Self::Font => "Font",
        }
    }
}

/// The next of the usual sizes.
pub fn step(size: f32, larger: bool) -> f32 {
    if larger {
        SIZES.into_iter().find(|next| *next > size + 0.5).unwrap_or(120.0)
    } else {
        SIZES.into_iter().rev().find(|next| *next < size - 0.5).unwrap_or(10.0)
    }
}

fn font_name(family: &str) -> String {
    if family.chars().count() > 14 { family.chars().take(13).chain(['\u{2026}']).collect() } else { family.to_owned() }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub area: Rect,
    pub buttons: Vec<(Button, Rect)>,
    /// Where the size is written.
    size: Rect,
}

impl Bar {
    /// Above the frame of the text, or below when there is no room. `window` is everything there is.
    pub fn new(look: &Look, fonts: &mut dyn Fonts, family: &str, frame: Rect, window: Rect) -> Self {
        use Button::*;
        let (button, gap, edge, apart) = (look.px(32), look.px(4), look.px(8), look.px(12));
        let name = fonts.measure(&font_name(family), &body(look)).0 + look.px(40);
        // Each with its width and the space after it.
        let widths = [
            (Bold, button, gap), (Italic, button, apart), (Outline, button, gap), (Shadow, button, gap), (Background, button, 0),
            (Style, look.px(20), apart), (Color, button, apart), (Smaller, button, look.px(36)), (Larger, button, apart), (Font, name, 0),
        ];
        let (w, h) = (widths.iter().map(|(_, width, after)| width + after).sum::<i32>() + edge * 2, button + edge * 2);
        let above = frame.y - h - look.px(8);
        let y = if above < window.y + 4 { frame.bottom() + look.px(8) } else { above };
        let keep = |v: i32, from: i32, to: i32| v.clamp(from + 4, (from + 4).max(to - 4));
        let area = Rect::new(keep(frame.x, window.x, window.right() - w), keep(y, window.y, window.bottom() - h), w, h);
        let mut x = area.x + edge;
        let mut size = Rect::EMPTY;
        let buttons = widths
            .into_iter()
            .map(|(which, width, after)| {
                let place = Rect::new(x, area.y + edge, width, button);
                x += width + after;
                if which == Smaller {
                    size = Rect::new(place.right(), place.y, after, button);
                }
                (which, place)
            })
            .collect();
        Self { area, buttons, size }
    }

    pub fn button_at(&self, p: Point) -> Option<Button> {
        self.buttons.iter().find(|(_, place)| place.contains(p)).map(|(button, _)| *button)
    }

    pub fn place_of(&self, button: Button) -> Rect {
        self.buttons.iter().find(|(which, _)| *which == button).map_or(self.area, |(_, place)| *place)
    }

    /// `open` is the button whose popup is open.
    pub fn draw(&self, ink: &mut Ink, text: &Text, hovered: Option<Button>, open: Option<Button>) {
        ink.surface(self.area);
        let look = ink.look;
        for (button, place) in &self.buttons {
            let is_on = open == Some(*button)
                || match button {
                    Button::Bold => text.bold,
                    Button::Italic => text.italic,
                    Button::Outline => text.outline,
                    Button::Shadow => text.shadow,
                    Button::Background => text.background,
                    _ => false,
                };
            ink.button(*place, is_on, hovered == Some(*button), false);
            let letter = Style::plain(17.0 * look.scale);
            match button {
                Button::Bold => ink.text("B", &Style { bold: true, ..letter }, *place, Side::Middle, look.text),
                Button::Italic => ink.text("I", &Style { italic: true, ..letter }, *place, Side::Middle, look.text),
                Button::Outline | Button::Shadow | Button::Background => sample(ink, *button, *place),
                Button::Style => ink.icon("chevron", false, look.px(12), *place, secondary(look)),
                Button::Color => ink.color_dot(*place, text.color),
                Button::Smaller => ink.icon("minimize", false, look.px(14), *place, look.text),
                Button::Larger => ink.icon("plus", false, look.px(14), *place, look.text),
                Button::Font => {
                    let name = Rect::new(place.x + look.px(8), place.y, place.w - look.px(28), place.h);
                    ink.text(&font_name(&text.family), &body(look), name, Side::Left, look.text);
                    let arrow = Rect::new(place.right() - look.px(24), place.y, look.px(16), place.h);
                    ink.icon("chevron", false, look.px(12), arrow, secondary(look));
                }
            }
        }
        ink.text(&format!("{}", text.size.round_ties_even()), &body(look), self.size, Side::Middle, look.text);
    }
}

/// An "A" with what the button does.
fn sample(ink: &mut Ink, button: Button, place: Rect) {
    let look = ink.look;
    let style = Style::bold(17.0 * look.scale);
    let moved = |by: i32| Rect { x: place.x + by, y: place.y + by, ..place };
    match button {
        Button::Background => {
            let (w, h) = ink.fonts.measure("A", &style);
            // Letters are lower than their line.
            let letter = Rect::new(place.x + (place.w - w) / 2, place.y + place.h / 2 - h * 3 / 8, w, h * 3 / 4);
            ink.round(grown(floats(letter), 2.0), 2.0, look.text);
            ink.text("A", &style, place, Side::Middle, look.surface);
        }
        Button::Shadow => {
            ink.text("A", &style, moved(look.px(2)), Side::Middle, faded(look.text, 110));
            ink.text("A", &style, place, Side::Middle, look.text);
        }
        _ => {
            // Around the letter, and then the letter in the color below it.
            for (x, y) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                ink.text("A", &style, Rect { x: place.x + x, y: place.y + y, ..place }, Side::Middle, look.text);
            }
            ink.text("A", &style, place, Side::Middle, look.surface);
        }
    }
}

pub const BOXES: [(TextBox, &str); 3] = [(TextBox::Fill, "Color"), (TextBox::Dark, "Dark"), (TextBox::Light, "Light")];
const THINNEST: f32 = 1.0;
const THICKEST: f32 = 8.0;

/// Outline and background.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StylePopup {
    pub area: Rect,
    scale: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StylePart {
    Slider,
    Box(usize),
}

impl StylePopup {
    pub fn size(look: &Look) -> (i32, i32) {
        (look.px(248), look.px(12) * 2 + look.px(20) * 2 + look.px(24) + 12 + 6 + look.px(32))
    }

    pub fn new(look: &Look, area: Rect) -> Self {
        Self { area, scale: look.scale }
    }

    fn px(&self, size: i32) -> i32 {
        ((size as f32 * self.scale).round() as i32).max(1)
    }

    fn row(&self) -> Rect {
        let edge = self.px(12);
        Rect::new(self.area.x + edge, self.area.y + edge, self.area.w - edge * 2, self.px(20))
    }

    fn slider(&self) -> Rect {
        let row = self.row();
        Rect::new(row.x, row.bottom(), row.w, self.px(24))
    }

    pub fn box_button(&self, index: usize) -> Rect {
        let (above, count) = (self.slider(), BOXES.len() as i32);
        Rect::new(above.x + index as i32 * (above.w / count), above.bottom() + 12 + self.px(20) + 6, above.w / count, self.px(32))
    }

    pub fn part_at(&self, p: Point) -> Option<StylePart> {
        let slider = self.slider();
        if Rect::new(slider.x, slider.y - 6, slider.w, slider.h + 12).contains(p) {
            return Some(StylePart::Slider);
        }
        (0..BOXES.len()).find(|i| self.box_button(*i).contains(p)).map(StylePart::Box)
    }

    /// How thick the outline is when the slider is moved to here.
    pub fn thickness_at(&self, p: Point) -> f32 {
        let slider = self.slider();
        let part = ((p.x - slider.x - 9) as f32 / (slider.w - 18).max(1) as f32).clamp(0.0, 1.0);
        (THINNEST + part * (THICKEST - THINNEST)).round_ties_even()
    }

    pub fn draw(&self, ink: &mut Ink, text: &Text, words: &dyn Fn(&str) -> String) {
        let (look, font, row, slider) = (ink.look, body(ink.look), self.row(), self.slider());
        ink.surface(self.area);
        ink.text(&words("Outline"), &font, row, Side::Left, look.text);
        let value = if text.outline { format!("{} px", text.outline_width.round_ties_even()) } else { words("Off") };
        ink.text(&value, &font, row, Side::Right, secondary(look));
        ink.slider(slider, (text.outline_width.clamp(THINNEST, THICKEST) - THINNEST) / (THICKEST - THINNEST), text.outline);
        ink.text(&words("Background"), &font, Rect::new(slider.x, slider.bottom() + 12, slider.w, self.px(20)), Side::Left, look.text);
        for (i, (which, label)) in BOXES.iter().enumerate() {
            let button = self.box_button(i);
            let button = Rect::new(button.x + 2, button.y, button.w - 4, button.h);
            let color = ink.choice(button, text.text_box == *which, false);
            let label = ink.shortened(&words(label), &font, button.w - 4);
            ink.text(&label, &font, button, Side::Middle, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::look::Color;
    use oddsnap_core::text::Boxes;

    fn look() -> Look {
        Look::new(true, Color::rgb(76, 194, 255), 1.0)
    }

    #[test]
    fn sizes_go_up_and_down_in_steps() {
        assert_eq!((step(24.0, true), step(24.0, false), step(25.7, true), step(120.0, true), step(10.2, false)), (28.0, 20.0, 28.0, 120.0, 10.0));
    }

    #[test]
    fn the_bar_goes_where_there_is_room() {
        let window = Rect::new(0, 0, 900, 600);
        let at = |x, y| Bar::new(&look(), &mut Boxes, "Segoe UI", Rect::new(x, y, 80, 40), window).area;
        assert_eq!((at(300, 300).x, at(300, 300).y), (300, 300 - 48 - 8));
        assert_eq!(at(300, 20).y, 68);
        assert_eq!(at(880, 300).right(), 896);
        let bar = Bar::new(&look(), &mut Boxes, "A very long name of a font", Rect::new(100, 100, 80, 40), window);
        assert_eq!(bar.place_of(Button::Font).right() + 8, bar.area.right());
        assert_eq!(bar.size.right(), bar.place_of(Button::Larger).x);
        assert_eq!(font_name("A very long name"), "A very long n\u{2026}");
    }

    #[test]
    fn the_slider_has_whole_steps() {
        let (w, h) = StylePopup::size(&look());
        let popup = StylePopup::new(&look(), Rect::new(0, 0, w, h));
        let slider = popup.slider();
        assert_eq!(popup.thickness_at(Point { x: 0, y: slider.y }), 1.0);
        assert_eq!(popup.thickness_at(Point { x: slider.x + slider.w / 2 + 4, y: slider.y }), 5.0);
        assert_eq!(popup.thickness_at(Point { x: 999, y: slider.y }), 8.0);
        assert_eq!(popup.box_button(2).bottom() + 12, h);
        let middle = popup.box_button(1);
        assert_eq!(popup.part_at(Point { x: middle.x + 5, y: middle.y + 5 }), Some(StylePart::Box(1)));
    }
}
