//! What to do, at the top of the screen instead of the bar, while an area is chosen for a recording or for scrolling.
//! A recording also has a button for each format.

use crate::canvas::Canvas;
use crate::geometry::{Point, Rect};
use crate::readable::Readable;
use crate::look::{Color, Look, CONTROL_RADIUS, SURFACE_RADIUS};
use crate::text::{Fonts, Style};

#[derive(Clone, Debug)]
pub struct Prompt {
    pub text: String,
    /// In pixels of the picture.
    pub monitor: Rect,
    /// The name of each format, and what its size label says below the size. Buttons are only there for more than one.
    pub formats: Vec<(String, String)>,
    pub chosen: usize,
    /// For the button that starts it after the area was changed.
    pub icon: &'static str,
    pub takes_windows: bool,
    /// An area has to be larger than this.
    pub smallest: i32,
    pub right_button_cancels: bool,
}

pub struct PromptBar {
    pub prompt: Prompt,
    pub area: Rect,
    text: Rect,
    buttons: Vec<Rect>,
    pub hovered: Option<usize>,
}

fn style(look: &Look) -> Style {
    Style::plain(14.0 * look.scale)
}

impl PromptBar {
    pub fn new(prompt: Prompt, look: &Look, fonts: &mut dyn Fonts) -> Self {
        let mut width = |text: &str, edges: i32| fonts.measure(text, &style(look)).0 + look.px(edges);
        let (monitor, top) = (prompt.monitor, prompt.monitor.y + look.px(16));
        if prompt.formats.len() < 2 {
            let w = width(&prompt.text, 36);
            let area = Rect::new(monitor.x + (monitor.w - w) / 2, top, w, look.px(40));
            return Self { prompt, area, text: area, buttons: Vec::new(), hovered: None };
        }
        let (edge, gap, h) = (look.px(4), look.px(4), look.px(32));
        let text = width(&prompt.text, 24);
        let widths: Vec<i32> = prompt.formats.iter().map(|(name, _)| width(name, 24)).collect();
        let w = edge * 2 + text + widths.iter().sum::<i32>() + gap * (widths.len() as i32 - 1);
        let area = Rect::new(monitor.x + (monitor.w - w) / 2, top, w, h + edge * 2);
        let text = Rect::new(area.x + edge, area.y, text, area.h);
        let mut x = text.right();
        let place = |w: i32| {
            x += w + gap;
            Rect::new(x - w - gap, area.y + edge, w, h)
        };
        Self { buttons: widths.into_iter().map(place).collect(), prompt, area, text, hovered: None }
    }

    pub fn has_buttons(&self) -> bool {
        !self.buttons.is_empty()
    }

    pub fn button_at(&self, p: Point) -> Option<usize> {
        self.buttons.iter().position(|button| button.contains(p))
    }

    /// To the next format, or the one before.
    pub fn step(&mut self, forwards: bool) {
        let count = self.buttons.len();
        if count > 0 {
            self.prompt.chosen = (self.prompt.chosen + if forwards { 1 } else { count - 1 }) % count;
        }
    }

    pub fn detail(&self) -> Option<&str> {
        self.prompt.formats.get(self.prompt.chosen).map(|(_, detail)| detail.as_str())
    }

    /// The formats, for a screen reader.
    pub fn readable(&self) -> Vec<Readable> {
        let one = |(i, (place, (name, _))): (usize, (&Rect, &(String, String)))| Readable {
            name: name.clone(),
            place: *place,
            is_on: i == self.prompt.chosen,
            ..Readable::default()
        };
        self.buttons.iter().zip(&self.prompt.formats).enumerate().map(one).collect()
    }

    pub fn draw(&self, to: &mut Canvas, look: &Look, fonts: &mut dyn Fonts) {
        to.surface(self.area, look.px(SURFACE_RADIUS) as f32, look);
        let mut write = |to: &mut Canvas, text: &str, place: Rect, color: Color| {
            let mask = fonts.draw(text, &style(look));
            let at = Rect::new(place.x + (place.w - mask.width) / 2, place.y + (place.h - mask.height) / 2, mask.width, mask.height);
            to.fill_mask(&mask.cover, at, color);
        };
        write(to, &self.prompt.text, self.text, look.text);
        let radius = CONTROL_RADIUS as f32 * look.scale;
        for (i, (place, (name, _))) in self.buttons.iter().zip(&self.prompt.formats).enumerate() {
            let ink = to.choice(*place, radius, look, i == self.prompt.chosen, self.hovered == Some(i));
            write(to, name, *place, ink);
        }
    }
}
