//! Where the capture bar and its buttons are, and how they look.

use crate::canvas::Canvas;
use crate::geometry::{Point, Rect};
use crate::icons::IconCache;
use crate::look::{Color, Look, CONTROL_RADIUS, SURFACE_RADIUS};
use crate::tools::{icon_of, Kind, Tool};

const HEIGHT: i32 = 44;
const BUTTON: i32 = 36;
const SPACING: i32 = 4;
const TOP_MARGIN: i32 = 16;
const GROUP_GAP: i32 = 12;
const PADDING: i32 = 4;
const ICON_INSET: i32 = 8;
const COLOR_DOT: i32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Tool(Tool),
    More,
    Color,
    Close,
}

#[derive(Clone, Debug)]
pub struct Bar {
    pub area: Rect,
    pub buttons: Vec<(Action, Rect)>,
    /// What did not fit or is not pinned, for the menu behind "more".
    pub rest: Vec<Tool>,
}

impl Bar {
    /// `screen` is the part of the picture that windows may cover, without the taskbar.
    pub fn new(tools: &[Tool], pinned: &[&str], screen: Rect, look: &Look) -> Self {
        let (mut main, mut rest): (Vec<Tool>, Vec<Tool>) =
            tools.iter().partition(|t| t.id == "select" || pinned.contains(&t.id));
        let available = (screen.w - look.px(16)).max(1);
        while main.len() > 1 && span(&main, !rest.is_empty(), look) > available {
            rest.insert(0, main.pop().unwrap());
        }

        let (w, h) = (span(&main, !rest.is_empty(), look), look.px(HEIGHT));
        let area = Rect::new(screen.x + ((screen.w - w) / 2).max(8), screen.y + look.px(TOP_MARGIN), w, h);
        let gaps = gaps(&main, !rest.is_empty());
        let actions = main.iter().map(|t| Action::Tool(*t)).chain((!rest.is_empty()).then_some(Action::More));
        let button = look.px(BUTTON);
        let mut x = area.x + look.px(PADDING);
        let buttons = actions
            .chain([Action::Color, Action::Close])
            .enumerate()
            .map(|(i, action)| {
                let place = Rect::new(x, area.y + (h - button) / 2, button, button);
                x += button + look.px(SPACING) + if gaps.contains(&i) { look.px(GROUP_GAP) } else { 0 };
                (action, place)
            })
            .collect();
        Self { area, buttons, rest }
    }

    pub fn button_at(&self, p: Point) -> Option<usize> {
        self.buttons.iter().position(|(_, place)| place.contains(p))
    }

    pub fn draw(&self, to: &mut Canvas, icons: &mut IconCache, look: &Look, chosen: &str, hovered: Option<usize>, color: Color) {
        to.fill_round(self.area, look.px(SURFACE_RADIUS) as f32, look.surface);
        let radius = CONTROL_RADIUS as f32 * look.scale;
        for (i, (action, place)) in self.buttons.iter().enumerate() {
            let is_chosen = matches!(action, Action::Tool(t) if t.id == chosen)
                || (*action == Action::More && self.rest.iter().any(|t| t.id == chosen));
            let is_hovered = hovered == Some(i);
            let mut ink = look.text;
            if is_chosen {
                let alpha = if is_hovered { 230 } else { 255 };
                to.fill_round(*place, radius, Color { a: alpha, ..look.accent });
                ink = look.on_accent;
            } else if is_hovered {
                to.fill_round(*place, radius, look.hover);
            }

            let icon = match action {
                Action::Tool(t) => icon_of(t.id),
                Action::More => "more",
                Action::Close => "close",
                Action::Color => {
                    let size = look.px(COLOR_DOT);
                    let dot = Rect::new(place.x + (place.w - size) / 2, place.y + (place.h - size) / 2, size, size);
                    to.fill_round(dot, size as f32 / 2.0, color);
                    continue;
                }
            };
            let size = place.w - 2 * look.px(ICON_INSET);
            let at = Rect::new(place.x + (place.w - size) / 2, place.y + (place.h - size) / 2, size, size);
            to.fill_mask(icons.get(icon, is_chosen, size), at, ink);
        }
    }
}

/// After which buttons there is a wider gap.
fn gaps(main: &[Tool], more: bool) -> Vec<usize> {
    let mut gaps: Vec<usize> = main
        .windows(2)
        .enumerate()
        // While capturing there are only a few drawing tools, which are fine as one group.
        .filter(|(_, t)| t[0].section != t[1].section && (t[0].kind != Kind::Drawing || t[1].kind != Kind::Drawing))
        .map(|(i, _)| i)
        .collect();
    gaps.push(main.len() - 1 + usize::from(more));
    gaps
}

fn span(main: &[Tool], more: bool, look: &Look) -> i32 {
    let count = (main.len() + usize::from(more) + 2) as i32;
    look.px(BUTTON) * count
        + look.px(SPACING) * (count - 1)
        + look.px(PADDING) * 2
        + gaps(main, more).len() as i32 * look.px(GROUP_GAP)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::{ALL, PINNED};

    fn look(scale: f32) -> Look {
        Look::new(true, Color::rgb(76, 194, 255), scale)
    }

    #[test]
    fn buttons_fill_the_bar_at_every_scale() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let screen = Rect::new(0, 0, 2560, 1400);
            let bar = Bar::new(&ALL, &PINNED, screen, &look(scale));
            assert_eq!(bar.buttons.len(), 16);
            let last = bar.buttons.last().unwrap();
            assert_eq!(last.0, Action::Close);
            assert_eq!(last.1.right() + look(scale).px(PADDING), bar.area.right());
            assert!(bar.buttons.windows(2).all(|b| b[0].1.right() < b[1].1.x));
        }
    }

    #[test]
    fn what_does_not_fit_goes_behind_more() {
        let bar = Bar::new(&ALL, &PINNED, Rect::new(0, 0, 400, 800), &look(1.0));
        assert!(bar.area.w <= 400 - 16);
        assert_eq!(bar.rest.len() + bar.buttons.len() - 3, ALL.len());
        let everything: Vec<&str> = ALL.iter().map(|t| t.id).collect();
        assert!(Bar::new(&ALL, &everything, Rect::new(0, 0, 4000, 800), &look(1.0)).rest.is_empty());
    }
}
