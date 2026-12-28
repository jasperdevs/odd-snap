//! The frames a screenshot can get before it goes on its background, drawn like the windows people know.

use super::render::is_dark;
use super::style::Frame;
use crate::paint::{arc, area, blank, channel, circle, fill, fill_with, grow, line, line_width, moved, rectangle, rounded, rounded_line, with_alpha, Area, Figure, Inside, P};
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;

/// The colors of a window around a light or a dark screenshot.
struct Look {
    bar: u32,
    raised: u32,
    ink: u32,
    quiet: u32,
    line: u32,
}

const LIGHT: Look = Look { bar: 0xFFF3_F3F3, raised: 0xFFFF_FFFF, ink: 0xFF1C_1C1C, quiet: 0xFF6E_6E72, line: 0xFFDE_DEE2 };
const DARK: Look = Look { bar: 0xFF20_2020, raised: 0xFF32_3232, ink: 0xFFF0_F0F0, quiet: 0xFFA0_A0A4, line: 0xFF3C_3C3E };

/// How large one pixel of a normal window is on a screenshot of this size.
fn unit(width: i32, height: i32) -> f32 {
    (width.max(height) as f32 / 1000.0).clamp(0.9, 3.2)
}

/// Those that go around the finished shape instead of being part of the picture.
fn is_around(frame: Frame) -> bool {
    matches!(frame, Frame::None | Frame::Glass | Frame::Edge | Frame::Stack)
}

/// How much a frame adds on the left, at the top, on the right and at the bottom.
pub fn measure(width: i32, height: i32, frame: Frame) -> (i32, i32, i32, i32) {
    let bar = |size: f32| (0, (size * unit(width, height)).round_ties_even() as i32, 0, 0);
    match frame {
        Frame::Photo => {
            let edge = (width.max(height) as f32 * 0.035).clamp(10.0, 90.0).round_ties_even() as i32;
            (edge, edge, edge, edge * 4)
        }
        Frame::Browser => bar(76.0),
        Frame::Window | Frame::Dots => bar(32.0),
        _ => (0, 0, 0, 0),
    }
}

/// The screenshot with a title bar, browser bar or photo edge around it. None when it gets nothing of that.
pub fn add(source: &Image, frame: Frame) -> Option<Image> {
    if is_around(frame) {
        return None;
    }
    let (left, top, right, bottom) = measure(source.width, source.height, frame);
    let look = if is_dark(source) { DARK } else { LIGHT };
    let paper = match frame {
        Frame::Photo => 0xFFFA_F9F6,
        Frame::Browser => 0xFF00_0000 | [16, 8, 0].iter().fold(0, |all, s| all | ((channel(look.bar, *s) + channel(look.line, *s)) / 2) << s),
        _ => look.bar,
    };
    let mut result = blank(source.width + left + right, source.height + top + bottom, paper)?;
    let at = Rect::new(left, top, source.width, source.height);
    fill_with(&mut result, &[rectangle(area(at))], Inside::Odd, at, |x, y| source.pixels[((y - top) * source.width + x - left) as usize]);
    let unit = unit(source.width, source.height);
    let width = source.width as f32 / unit;
    let mut bar = Bar { to: &mut result, unit };
    match frame {
        Frame::Photo => bar.deepen(at),
        Frame::Window => bar.buttons(&look, width),
        Frame::Dots => bar.dots(),
        _ => bar.browser(&look, width),
    }
    Some(result)
}

/// Draws in the pixels of a normal window.
struct Bar<'a> {
    to: &'a mut Image,
    unit: f32,
}

impl Bar<'_> {
    fn fill(&mut self, figures: &[Figure], inside: Inside, color: u32) {
        let figures: Vec<Figure> = figures.iter().map(|f| moved(f, self.unit, 0.0, 0.0)).collect();
        fill(self.to, &figures, inside, color);
    }

    fn line(&mut self, points: &[P], width: f32, color: u32) {
        self.fill(&line(points, line_width(width * self.unit) / self.unit, true), Inside::Any, color);
    }

    fn rounded(&mut self, area: Area, radius: f32, color: u32) {
        self.fill(&[rounded(area, radius)], Inside::Odd, color);
    }

    /// The picture lies a little deeper than the paper.
    fn deepen(&mut self, picture: Rect) {
        let width = self.unit.max(1.0).round() as i32;
        let outer = picture.grow(width);
        for part in outer.around(picture) {
            fill(self.to, &[rectangle(area(part))], Inside::Odd, 0x2800_0000);
        }
    }

    /// Minimize, maximize and close, as Windows 11 draws them.
    fn buttons(&mut self, look: &Look, width: f32) {
        const STEP: f32 = 46.0;
        const HALF: f32 = 5.0;
        const Y: f32 = 16.0;
        let x = width - STEP / 2.0;
        self.line(&[(x - HALF, Y - HALF), (x + HALF, Y + HALF)], 1.0, look.ink);
        self.line(&[(x + HALF, Y - HALF), (x - HALF, Y + HALF)], 1.0, look.ink);
        // Narrower screenshots keep the close button at least.
        if width < STEP * 3.0 {
            return;
        }
        self.fill(&rounded_line((x - STEP - HALF, Y - HALF, HALF * 2.0, HALF * 2.0), 1.5, 1.0), Inside::Odd, look.ink);
        self.line(&[(x - STEP * 2.0 - HALF, Y), (x - STEP * 2.0 + HALF, Y)], 1.0, look.ink);
    }

    fn dots(&mut self) {
        for (x, color) in [(20.0, 0xFFFF_5F57), (40.0, 0xFFFE_BC2E), (60.0, 0xFF28_C840)] {
            self.fill(&[circle((x, 16.0), 6.0)], Inside::Odd, color);
        }
    }

    /// One tab, and below it the buttons and the address.
    fn browser(&mut self, look: &Look, width: f32) {
        const TAB_TOP: f32 = 8.0;
        const ROW_TOP: f32 = 36.0;
        const ROW_HEIGHT: f32 = 40.0;
        const MIDDLE: f32 = ROW_TOP + ROW_HEIGHT / 2.0;
        self.buttons(look, width);
        self.fill(&[rectangle((0.0, ROW_TOP, width, ROW_HEIGHT))], Inside::Odd, look.bar);

        let tab = (width - 160.0).min(220.0);
        if tab > 60.0 {
            // The tab runs into the row below it, so only its top is round.
            let mut shape = arc((16.0, TAB_TOP + 8.0), (8.0, 8.0), 180.0, 90.0);
            shape.extend(arc((tab, TAB_TOP + 8.0), (8.0, 8.0), 270.0, 90.0));
            shape.extend([(8.0 + tab, ROW_TOP), (8.0, ROW_TOP)]);
            self.fill(&[shape], Inside::Odd, look.bar);
            self.fill(&[circle((27.0, 22.0), 7.0)], Inside::Odd, look.quiet);
            self.rounded((42.0, 19.0, (tab * 0.42).max(8.0), 6.0), 3.0, with_alpha(120, look.quiet));
            let x = tab - 10.0;
            self.line(&[(x - 3.5, 18.5), (x + 3.5, 25.5)], 1.1, look.quiet);
            self.line(&[(x + 3.5, 18.5), (x - 3.5, 25.5)], 1.1, look.quiet);
        }

        self.arrow(24.0, MIDDLE, -1.0, look.ink);
        self.arrow(58.0, MIDDLE, 1.0, with_alpha(110, look.quiet));
        self.line(&arc((92.0, MIDDLE), (6.0, 6.0), -20.0, -300.0), 1.4, look.ink);
        self.line(&[(98.5, MIDDLE - 6.5), (98.5, MIDDLE - 2.0), (94.0, MIDDLE - 2.0)], 1.4, look.ink);

        let (left, field) = (116.0, width - 116.0 - 16.0);
        if field < 40.0 {
            return;
        }
        self.rounded((left, ROW_TOP + 6.0, field, ROW_HEIGHT - 12.0), 14.0, look.raised);
        self.rounded((left + 13.0, MIDDLE - 1.5, 10.0, 7.5), 1.5, look.quiet);
        self.fill(&line(&arc((left + 18.0, MIDDLE - 2.0), (3.0, 4.0), 180.0, 180.0), 1.4, false), Inside::Any, look.quiet);
        if field > 100.0 {
            self.rounded((left + 32.0, MIDDLE - 3.0, (field * 0.4).min(150.0), 6.0), 3.0, with_alpha(110, look.quiet));
        }
    }

    /// Two lines, so where they meet a see-through one is darker, as in the C# app.
    fn arrow(&mut self, x: f32, y: f32, direction: f32, color: u32) {
        self.line(&[(x - 6.0, y), (x + 6.0, y)], 1.4, color);
        self.line(&[(x + direction * 1.5, y - 4.5), (x + direction * 6.0, y), (x + direction * 1.5, y + 4.5)], 1.4, color);
    }
}

/// What goes behind the screenshot, once it is known where that ends up.
pub fn paint_around(to: &mut Image, frame: Frame, picture: Rect, radius: f32, unit: f32) {
    let area = area(picture);
    match frame {
        Frame::Glass => {
            let (edge, width) = ((9.0 * unit).max(3.0), unit.max(1.0));
            fill(to, &[rounded(grow(area, edge), radius + edge)], Inside::Odd, 0x50FF_FFFF);
            fill(to, &rounded_line(grow(area, edge - width / 2.0), radius + edge - width / 2.0, width), Inside::Odd, 0x6EFF_FFFF);
        }
        Frame::Edge => {
            let edge = (12.0 * unit).max(4.0);
            fill(to, &[rounded(grow(area, edge), radius + edge)], Inside::Odd, 0xFFFF_FFFF);
        }
        Frame::Stack => {
            for (i, color) in [(2.0, 0x50FF_FFFF), (1.0, 0x96FF_FFFF)] {
                let (inset, lift) = (area.2 * 0.045 * i, (17.0 * unit).max(4.0) * i);
                // Only what sticks out: a see-through screenshot must not show the cards behind it.
                let below = if i == 1.0 { area.1 + radius } else { area.1 - lift / 2.0 };
                let clip = Rect::edges(picture.x, (area.1 - lift - 1.0).round() as i32, picture.right(), below.round() as i32);
                let card = rounded((area.0 + inset, area.1 - lift, area.2 - inset * 2.0, lift * 2.0 + radius), radius);
                fill_with(to, &[card], Inside::Odd, clip, |_, _| color);
            }
        }
        _ => {}
    }
}
