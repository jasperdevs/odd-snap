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
/// From the edge of the screen, at every scale.
const EDGE: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Tool(Tool),
    More,
    Color,
    Close,
}

/// The edge of the screen where the bar is. At the left and the right its buttons are below each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

impl Side {
    /// By its number in the settings.
    pub fn from(number: u64) -> Self {
        [Self::Top, Self::Bottom, Self::Left, Self::Right].get(number as usize).copied().unwrap_or_default()
    }

    pub fn is_upright(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }

    /// A button, but as thick as its bar.
    pub fn across(self, button: Rect, bar: Rect) -> Rect {
        if self.is_upright() { Rect { x: bar.x, w: bar.w, ..button } } else { Rect { y: bar.y, h: bar.h, ..button } }
    }

    /// Something that opens from the bar: away from the edge, `gap` from the middle of `anchor`, and inside `area`.
    pub fn place(self, anchor: Rect, (w, h): (i32, i32), gap: i32, margin: i32, area: Rect) -> Rect {
        let keep = |v: i32, from: i32, to: i32| v.clamp(from + margin, (from + margin).max(to - margin));
        let (middle_x, middle_y) = (anchor.x + anchor.w / 2 - w / 2, anchor.y + anchor.h / 2 - h / 2);
        let (x, y) = match self {
            Self::Top => (middle_x, anchor.bottom() + gap),
            Self::Bottom => (middle_x, anchor.y - h - gap),
            Self::Left => (anchor.right() + gap, middle_y),
            Self::Right => (anchor.x - w - gap, middle_y),
        };
        Rect::new(keep(x, area.x, area.right() - w), keep(y, area.y, area.bottom() - h), w, h)
    }
}

#[derive(Clone, Debug)]
pub struct Bar {
    pub area: Rect,
    pub side: Side,
    pub buttons: Vec<(Action, Rect)>,
    /// What did not fit or is not pinned, for the menu behind "more".
    pub rest: Vec<Tool>,
    tools: Vec<Tool>,
    pinned: Vec<String>,
}

impl Bar {
    /// `screen` is the part of the picture that windows may cover, without the taskbar.
    pub fn new(tools: &[Tool], pinned: &[&str], screen: Rect, side: Side, look: &Look) -> Self {
        let (mut main, mut rest): (Vec<Tool>, Vec<Tool>) =
            tools.iter().partition(|t| t.id == "select" || pinned.contains(&t.id));
        let available = (if side.is_upright() { screen.h } else { screen.w } - look.px(16)).max(1);
        while main.len() > 1 && span(&main, !rest.is_empty(), look) > available {
            rest.insert(0, main.pop().unwrap());
        }

        let (long, thick) = (span(&main, !rest.is_empty(), look), look.px(HEIGHT));
        let middle = |from: i32, room: i32| from + ((room - long) / 2).max(EDGE);
        let area = match side {
            Side::Top => Rect::new(middle(screen.x, screen.w), screen.y + look.px(TOP_MARGIN), long, thick),
            Side::Bottom => Rect::new(middle(screen.x, screen.w), screen.bottom() - thick - EDGE - 10, long, thick),
            Side::Left => Rect::new(screen.x + EDGE, middle(screen.y, screen.h), thick, long),
            Side::Right => Rect::new(screen.right() - thick - EDGE, middle(screen.y, screen.h), thick, long),
        };
        let gaps = gaps(&main, !rest.is_empty());
        let actions = main.iter().map(|t| Action::Tool(*t)).chain((!rest.is_empty()).then_some(Action::More));
        let button = look.px(BUTTON);
        let (mut along, across) = (look.px(PADDING), (thick - button) / 2);
        let buttons = actions
            .chain([Action::Color, Action::Close])
            .enumerate()
            .map(|(i, action)| {
                let (x, y) = if side.is_upright() { (across, along) } else { (along, across) };
                let place = Rect::new(area.x + x, area.y + y, button, button);
                along += button + look.px(SPACING) + if gaps.contains(&i) { look.px(GROUP_GAP) } else { 0 };
                (action, place)
            })
            .collect();
        Self { area, side, buttons, rest, tools: tools.to_vec(), pinned: pinned.iter().map(|id| (*id).to_owned()).collect() }
    }

    /// The same one on another screen.
    pub fn on(&self, screen: Rect, look: &Look) -> Self {
        let pinned: Vec<&str> = self.pinned.iter().map(String::as_str).collect();
        Self::new(&self.tools, &pinned, screen, self.side, look)
    }

    /// Where the pointer means the bar, which is a little more than what is seen of it.
    pub fn reach(&self, look: &Look) -> Rect {
        let mut reach = self.area.grow(look.px(8));
        if self.side.is_upright() { reach.w += look.px(10) } else { reach.h += look.px(10) }
        reach
    }

    pub fn button_at(&self, p: Point) -> Option<usize> {
        self.buttons.iter().position(|(_, place)| place.contains(p))
    }

    pub fn draw(&self, to: &mut Canvas, icons: &mut IconCache, look: &Look, chosen: &str, hovered: Option<usize>, color: Color) {
        to.surface(self.area, look.px(SURFACE_RADIUS) as f32, look);
        let radius = CONTROL_RADIUS as f32 * look.scale;
        for (i, (action, place)) in self.buttons.iter().enumerate() {
            let is_chosen = matches!(action, Action::Tool(t) if t.id == chosen)
                || (*action == Action::More && self.rest.iter().any(|t| t.id == chosen));
            let ink = to.choice(*place, radius, look, is_chosen, hovered == Some(i));
            let icon = match action {
                Action::Tool(t) => icon_of(t.id),
                Action::More => "more",
                Action::Close => "close",
                Action::Color => {
                    let size = look.px(COLOR_DOT);
                    let dot = Rect::new(place.x + (place.w - size) / 2, place.y + (place.h - size) / 2, size, size);
                    // One that is nearly the color of the bar would not be there.
                    let away = |a: u8, b: u8| i32::from(a.abs_diff(b));
                    let s = look.surface;
                    if away(color.r, s.r) + away(color.g, s.g) + away(color.b, s.b) <= 90 {
                        to.fill_round(dot.grow(1), size as f32 / 2.0 + 1.0, look.muted);
                    }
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
            let bar = Bar::new(&ALL, &PINNED, screen, Side::Top, &look(scale));
            assert_eq!(bar.buttons.len(), 16);
            let last = bar.buttons.last().unwrap();
            assert_eq!(last.0, Action::Close);
            assert_eq!(last.1.right() + look(scale).px(PADDING), bar.area.right());
            assert!(bar.buttons.windows(2).all(|b| b[0].1.right() < b[1].1.x));
        }
    }

    #[test]
    fn what_does_not_fit_goes_behind_more() {
        let bar = Bar::new(&ALL, &PINNED, Rect::new(0, 0, 400, 800), Side::Top, &look(1.0));
        assert!(bar.area.w <= 400 - 16);
        assert_eq!(bar.rest.len() + bar.buttons.len() - 3, ALL.len());
        let everything: Vec<&str> = ALL.iter().map(|t| t.id).collect();
        assert!(Bar::new(&ALL, &everything, Rect::new(0, 0, 4000, 800), Side::Top, &look(1.0)).rest.is_empty());
    }

    #[test]
    fn the_bar_can_be_at_every_edge() {
        let screen = Rect::new(100, 0, 1920, 1040);
        let bar = |side| Bar::new(&ALL, &PINNED, screen, side, &look(1.0));
        let (bottom, left, right) = (bar(Side::Bottom), bar(Side::Left), bar(Side::Right));
        assert_eq!(bottom.area.bottom(), 1040 - 18);
        assert_eq!((left.area.x, left.area.w, right.area.right()), (108, 44, 2020 - 8));
        assert_eq!((left.area.h, left.buttons.len()), (bottom.area.w, 16));
        assert!((left.area.y + left.area.h / 2 - 520).abs() <= 1);
        assert_eq!(left.buttons.last().unwrap().1.bottom() + 4, left.area.bottom());
        for bar in [bar(Side::Top), bottom, left, right] {
            assert!(bar.buttons.iter().all(|(_, place)| place.intersect(bar.area) == *place));
            let popup = bar.side.place(bar.side.across(bar.buttons[0].1, bar.area), (200, 100), 8, 8, screen);
            assert!(popup.intersect(bar.area).is_empty() && popup.intersect(screen) == popup, "{:?}", bar.side);
        }
        // What has no room goes behind "more" there too.
        assert!(Bar::new(&ALL, &PINNED, Rect::new(0, 0, 1920, 400), Side::Left, &look(1.0)).area.h <= 400 - 16);
    }
}
