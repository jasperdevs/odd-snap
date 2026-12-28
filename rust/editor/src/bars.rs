//! The tools at the top of the editor, and the buttons below the picture. As in `EditorBar.cs`.

use crate::ink::{body, faded, window_back, Ink, Side};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::look::{Color, Look};
use oddsnap_core::text::Fonts;
use oddsnap_core::tools::{icon_of, Tool as Item};

pub const TOP_MARGIN: i32 = 16;
pub const TOOLS_HEIGHT: i32 = 44;
pub const BOTTOM_HEIGHT: i32 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Tool(Item),
    More,
    Color,
    Undo,
    Redo,
    Turn,
    Resize,
    AddPicture,
    Background,
    ZoomOut,
    Fit,
    ZoomIn,
    Copy,
    Print,
    Pdf,
    Pin,
    SaveAsNew,
    Save,
}

/// Those at the bottom, from left to right.
const BELOW: [Button; 15] = [
    Button::Undo, Button::Redo, Button::Turn, Button::Resize, Button::AddPicture, Button::Background, Button::ZoomOut, Button::Fit, Button::ZoomIn,
    Button::Copy, Button::Print, Button::Pdf, Button::Pin, Button::SaveAsNew, Button::Save,
];

impl Button {
    /// In English, with its keys as they are on Windows.
    pub fn name(self) -> (&'static str, &'static str) {
        match self {
            Self::Tool(tool) => (if tool.id == "rect" { "Crop" } else { tool.label }, ""),
            Self::More => ("More tools", ""),
            Self::Color => ("Color", ""),
            Self::Undo => ("Undo", "Ctrl+Z"),
            Self::Redo => ("Redo", "Ctrl+Y"),
            Self::Turn => ("Rotate or flip", "Ctrl+R"),
            Self::Resize => ("Resize", ""),
            Self::AddPicture => ("Add a picture", "Ctrl+V"),
            Self::Background => ("Background", "Ctrl+B"),
            Self::ZoomOut => ("Zoom out", "Ctrl+-"),
            Self::Fit => ("Fit to window", "Ctrl+0"),
            Self::ZoomIn => ("Zoom in", "Ctrl++"),
            Self::Copy => ("Copy", "Ctrl+C"),
            Self::Print => ("Print", "Ctrl+P"),
            Self::Pdf => ("Save as PDF", ""),
            Self::Pin => ("Pin on top", ""),
            Self::SaveAsNew => ("Save as new", "Ctrl+Shift+S"),
            Self::Save => ("Save", "Ctrl+S"),
        }
    }

    fn icon(self) -> Option<&'static str> {
        Some(match self {
            Self::Tool(tool) => icon_of(tool.id),
            Self::More => "more",
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::Turn => "rotateRight",
            Self::Resize => "resize",
            Self::AddPicture => "addImage",
            Self::Background => "backdrop",
            Self::ZoomOut => "minimize",
            Self::ZoomIn => "plus",
            Self::Copy => "copy",
            Self::Print => "print",
            Self::Pdf => "pdf",
            Self::Pin => "pin",
            Self::Color | Self::Fit | Self::SaveAsNew | Self::Save => return None,
        })
    }
}


#[derive(Clone, Debug, Default)]
pub struct Tools {
    pub area: Rect,
    pub buttons: Vec<(Button, Rect)>,
    /// What did not fit.
    pub rest: Vec<Item>,
}

fn sections(main: &[Item]) -> usize {
    main.windows(2).filter(|two| two[0].section != two[1].section).count()
}

impl Tools {
    pub fn new(look: &Look, tools: &[Item], window: Rect) -> Self {
        let (button, space, gap, padding) = (look.px(36), look.px(4), look.px(12), look.px(4));
        let mut main = tools.to_vec();
        let mut rest = Vec::new();
        let span = |main: &[Item], has_more: bool| {
            let count = main.len() as i32 + i32::from(has_more) + 1;
            button * count + space * (count - 1) + padding * 2 + (sections(main) as i32 + 1) * gap
        };
        while main.len() > 1 && span(&main, !rest.is_empty()) > (window.w - look.px(16)).max(1) {
            rest.extend(main.pop());
        }
        rest.reverse();
        let (w, h) = (span(&main, !rest.is_empty()), look.px(TOOLS_HEIGHT));
        let area = Rect::new(window.x + ((window.w - w) / 2).max(8), window.y + look.px(TOP_MARGIN), w, h);
        let mut x = area.x + padding;
        let mut buttons = Vec::new();
        let mut add = |which, after: i32| {
            buttons.push((which, Rect::new(x, area.y + (h - button) / 2, button, button)));
            x += button + space + after;
        };
        for (i, tool) in main.iter().enumerate() {
            let is_last = main.get(i + 1).map_or(rest.is_empty(), |next| next.section != tool.section);
            add(Button::Tool(*tool), if is_last { gap } else { 0 });
        }
        if !rest.is_empty() {
            add(Button::More, gap);
        }
        add(Button::Color, 0);
        Self { area, buttons, rest }
    }

    pub fn place_of(&self, button: Button) -> Rect {
        self.buttons.iter().find(|(which, _)| *which == button).map_or(self.area, |(_, place)| *place)
    }

    pub fn draw(&self, ink: &mut Ink, chosen: &str, hovered: Option<Button>, color: Color) {
        ink.surface(self.area);
        let icon = ink.look.px(20);
        for (button, place) in &self.buttons {
            let is_hovered = hovered == Some(*button);
            let is_chosen = match button {
                Button::Tool(tool) => tool.id == chosen,
                Button::More => self.rest.iter().any(|tool| tool.id == chosen),
                _ => false,
            };
            let text = ink.choice(*place, is_chosen, is_hovered);
            match button.icon() {
                Some(id) => ink.icon(id, is_chosen, icon, *place, text),
                None => ink.color_dot(*place, color),
            }
        }
    }
}

/// What the buttons below show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub can_undo: bool,
    pub can_redo: bool,
    pub can_zoom_out: bool,
    pub can_zoom_in: bool,
    pub percent: i32,
}

impl State {
    pub fn is_enabled(&self, button: Button) -> bool {
        match button {
            Button::Undo => self.can_undo,
            Button::Redo => self.can_redo,
            Button::ZoomOut => self.can_zoom_out,
            Button::ZoomIn => self.can_zoom_in,
            _ => true,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Below {
    pub area: Rect,
    pub buttons: Vec<(Button, Rect)>,
    /// The narrowest it can be with no button on top of another one.
    pub needed: i32,
}

impl Below {
    /// At the bottom of a window of this size.
    pub fn new(look: &Look, fonts: &mut dyn Fonts, words: &dyn Fn(&str) -> String, can_save_as_new: bool, (width, height): (i32, i32)) -> Self {
        let bar = look.px(BOTTOM_HEIGHT);
        let area = Rect::new(0, height - bar, width, bar);
        let (edge, gap, high) = (look.px(16), look.px(8), look.px(32));
        let (y, icon) = (area.y + (bar - high) / 2, high + gap);
        let mut wide = |button: Button, more: i32| fonts.measure(&words(button.name().0), &body(look)).0 + look.px(more);
        let background = wide(Button::Background, 52);
        let (save, save_as_new) = (wide(Button::Save, 24).max(look.px(96)), wide(Button::SaveAsNew, 24));

        let mut buttons = Vec::new();
        let mut x = edge;
        for (button, wide, before) in [
            (Button::Undo, icon, 0), (Button::Redo, icon, gap / 2), (Button::Turn, icon, gap * 2), (Button::Resize, icon, gap / 2),
            (Button::AddPicture, icon, gap / 2), (Button::Background, background, gap), (Button::ZoomOut, high, gap * 2), (Button::Fit, look.px(48), 0),
            (Button::ZoomIn, high, 0),
        ] {
            x += before;
            buttons.push((button, Rect::new(x, y, wide, high)));
            x += wide;
        }
        let mut right = width - edge;
        for (button, wide, after) in [
            (Button::Save, save, 0), (Button::SaveAsNew, save_as_new, gap), (Button::Pin, icon, gap * 2), (Button::Pdf, icon, gap / 2),
            (Button::Print, icon, gap / 2), (Button::Copy, icon, gap / 2),
        ] {
            if button == Button::SaveAsNew && !can_save_as_new {
                continue;
            }
            right -= after + wide;
            buttons.push((button, Rect::new(right, y, wide, high)));
        }
        buttons.sort_by_key(|(button, _)| BELOW.iter().position(|other| other == button));
        Self { area, buttons, needed: x + look.px(24) + width - right }
    }

    pub fn place_of(&self, button: Button) -> Rect {
        self.buttons.iter().find(|(which, _)| *which == button).map_or(self.area, |(_, place)| *place)
    }

    /// `focused` is where the keyboard is.
    pub fn draw(&self, ink: &mut Ink, words: &dyn Fn(&str) -> String, state: &State, hovered: Option<Button>, pressed: Option<Button>, focused: Option<Button>) {
        let (look, font, icon) = (ink.look, body(ink.look), ink.look.px(20));
        ink.to.fill(self.area, window_back(look));
        for (button, place) in &self.buttons {
            let (is_enabled, is_hovered, is_pressed) = (state.is_enabled(*button), hovered == Some(*button), pressed == Some(*button));
            let rect = place.grow(-1);
            let is_main = *button == Button::Save;
            if is_main {
                ink.accent_button(rect, is_hovered, is_pressed);
            } else {
                ink.button(rect, matches!(button, Button::Background | Button::SaveAsNew), is_hovered && is_enabled, is_pressed);
            }
            let color = if is_main { look.on_accent } else { look.text };
            let color = if is_enabled { color } else { faded(color, 90) };
            let label = if *button == Button::Fit { format!("{}%", state.percent) } else { words(button.name().0) };
            match button.icon() {
                Some(id) if *button == Button::Background => {
                    let at = Rect::new(place.x + look.px(12), place.y, icon, place.h);
                    ink.icon(id, false, icon, at, color);
                    let left = at.right() + look.px(8);
                    ink.text(&label, &font, Rect::edges(left, place.y, place.right(), place.bottom()), Side::Left, color);
                }
                Some(id) => ink.icon(id, false, icon, *place, color),
                None => ink.text(&label, &font, *place, Side::Middle, color),
            }
            if focused == Some(*button) {
                ink.focus_ring(rect);
            }
        }
    }
}

pub fn button_at(buttons: &[(Button, Rect)], p: Point) -> Option<Button> {
    buttons.iter().find(|(_, place)| place.contains(p)).map(|(button, _)| *button)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::text::Boxes;
    use oddsnap_core::tools::{Kind, ALL};

    fn look(scale: f32) -> Look {
        Look::new(true, Color::rgb(76, 194, 255), scale)
    }

    fn all() -> Vec<Item> {
        ALL.into_iter().filter(|tool| tool.kind == Kind::Drawing || tool.id == "rect").collect()
    }

    #[test]
    fn tools_fill_their_bar_and_the_rest_goes_behind_more() {
        for scale in [1.0, 1.25, 1.5] {
            let look = look(scale);
            let tools = Tools::new(&look, &all(), Rect::new(0, 0, 2400, 900));
            assert!(tools.rest.is_empty());
            assert_eq!(tools.buttons.len(), 20);
            assert_eq!(tools.buttons.last().unwrap().1.right() + look.px(4), tools.area.right());
            let few = Tools::new(&look, &all(), Rect::new(0, 0, 700, 900));
            assert!(few.area.w <= 700 - look.px(16));
            assert_eq!(few.buttons.len() - 2 + few.rest.len(), 19);
            assert_eq!(few.rest.last().unwrap().id, "ruler");
            assert_eq!(few.buttons.last().unwrap().1.right() + look.px(4), few.area.right());
        }
    }

    #[test]
    fn buttons_below_have_room_in_the_smallest_window() {
        for (scale, is_new) in [(1.0, true), (1.25, false), (1.5, true)] {
            let make = |width| Below::new(&look(scale), &mut Boxes, &|word| word.to_owned(), is_new, (width, 700));
            let needed = make(1500).needed;
            let bar = make(needed);
            assert_eq!(bar.needed, needed);
            assert_eq!(bar.buttons.len(), 14 + usize::from(is_new));
            assert!(bar.buttons.windows(2).all(|two| two[0].1.right() <= two[1].1.x), "{bar:?}");
        }
    }
}
