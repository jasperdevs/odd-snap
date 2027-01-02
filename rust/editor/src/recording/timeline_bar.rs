//! A strip of pictures with a handle at the start and end, the seams between parts, and a line for the current moment.
//! It goes from left to right in every language.

use crate::board::Cursor;
use crate::ink::{is_dark, secondary, Ink, Side};
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, Look};
use oddsnap_core::text::Style;
use oddsnap_pictures::scale;
use oddsnap_recording::timeline::Timeline;
use std::time::Duration;

const PICTURES: usize = 12;
/// How wide a picture for the strip has to be.
pub const PICTURE_WIDTH: i32 = 160;
const HANDLE: i32 = 14;
const LABEL: i32 = 18;
const SEAM_REACH: i32 = 6;
/// How far the line for the current moment reaches out.
const OVER: i32 = 4;
const CUT: Color = Color::argb(175, 0, 0, 0);
const WHITE: Color = Color::rgb(255, 255, 255);
const BLACK: Color = Color::rgb(0, 0, 0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grab {
    Start,
    End,
    Seam(usize),
    Position,
}

struct Held {
    what: Grab,
    /// From the middle of what is held to the pointer.
    offset: i32,
    has_changed: bool,
}

/// What a drag did.
pub struct Dragged {
    /// The timeline is another one now. The first time with the one before.
    pub changed: Option<Option<Timeline>>,
}

pub struct TimelineBar {
    pub area: Rect,
    pub timeline: Timeline,
    pub position: Duration,
    /// The part that Remove and Speed are about.
    pub selected: usize,
    pictures: [Option<Image>; PICTURES],
    /// All of them beside each other, as they are shown.
    strip: Option<Image>,
    held: Option<Held>,
}

pub fn format_time(time: Duration) -> String {
    let seconds = time.as_secs();
    match seconds / 3600 {
        0 => format!("{}:{:02}.{}", seconds / 60, seconds % 60, time.subsec_millis() / 100),
        hours => format!("{hours}:{:02}:{:02}", seconds / 60 % 60, seconds % 60),
    }
}

/// As people write it, like "1.25×".
pub fn format_speed(speed: f64, decimal: char) -> String {
    format!("{}\u{d7}", speed.to_string().replace('.', &decimal.to_string()))
}

fn slot_picture(slot: usize, count: usize) -> usize {
    (((slot as f64 + 0.5) / PICTURES as f64 * count as f64) as usize).min(count.saturating_sub(1))
}

/// Whether the strip shows this one of `count` pictures.
pub fn wants(index: usize, count: usize) -> bool {
    (0..PICTURES).any(|slot| slot_picture(slot, count) == index)
}

impl TimelineBar {
    pub fn new(duration: Duration) -> Self {
        Self {
            area: Rect::EMPTY,
            timeline: Timeline::whole(duration),
            position: Duration::ZERO,
            selected: 0,
            pictures: Default::default(),
            strip: None,
            held: None,
        }
    }

    pub fn set_timeline(&mut self, timeline: Timeline) {
        self.selected = self.selected.min(timeline.parts.len() - 1);
        self.timeline = timeline;
    }

    pub fn move_to(&mut self, time: Duration) {
        self.position = time.min(self.timeline.duration);
    }

    pub fn add_picture(&mut self, index: usize, count: usize, picture: Image) {
        for slot in (0..PICTURES).filter(|slot| slot_picture(*slot, count) == index) {
            self.pictures[slot] = Some(picture.clone());
        }
        self.strip = None;
    }

    /// Its size changed.
    pub fn place(&mut self, area: Rect) {
        self.area = area;
        self.strip = None;
    }

    /// With what reaches out of it.
    pub fn around(&self, look: &Look) -> Rect {
        self.area.grow(look.px(OVER) + 1)
    }

    fn strip_area(&self, look: &Look) -> Rect {
        let handle = look.px(HANDLE);
        Rect::new(self.area.x + handle, self.area.y, (self.area.w - handle * 2).max(1), (self.area.h - look.px(LABEL)).max(1))
    }

    fn x_of(&self, time: Duration, look: &Look) -> i32 {
        let strip = self.strip_area(look);
        let part = time.as_secs_f64() / self.timeline.duration.as_secs_f64().max(0.001);
        strip.x + (part * f64::from(strip.w)).round() as i32
    }

    fn time_at(&self, x: i32, look: &Look) -> Duration {
        let strip = self.strip_area(look);
        self.timeline.duration.mul_f64((f64::from(x - strip.x) / f64::from(strip.w)).clamp(0.0, 1.0))
    }

    // The mouse

    fn hit(&self, x: i32, look: &Look) -> Grab {
        let (start, end) = (self.x_of(self.timeline.start, look), self.x_of(self.timeline.end, look));
        let (reach, inside) = (look.px(HANDLE + 4), look.px(2));
        if (start - reach..=start + inside).contains(&x) {
            return Grab::Start;
        }
        if (end - inside..=end + reach).contains(&x) {
            return Grab::End;
        }
        let near = |i: &usize| (x - self.x_of(self.timeline.parts[*i].to, look)).abs() <= look.px(SEAM_REACH);
        (0..self.timeline.parts.len() - 1).find(near).map_or(Grab::Position, Grab::Seam)
    }

    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    pub fn cursor(&self, x: i32, look: &Look) -> Cursor {
        match self.held.as_ref().map_or_else(|| self.hit(x, look), |held| held.what) {
            Grab::Position => Cursor::Hand,
            _ => Cursor::Sideways,
        }
    }

    fn time_of(&self, what: Grab) -> Duration {
        match what {
            Grab::Start => self.timeline.start,
            Grab::End => self.timeline.end,
            Grab::Seam(i) => self.timeline.parts[i].to,
            Grab::Position => self.position,
        }
    }

    /// True when the position moved. Taking hold of a handle is not a change yet.
    pub fn press(&mut self, x: i32, look: &Look) -> bool {
        let what = self.hit(x, look);
        let offset = if what == Grab::Position { 0 } else { x - self.x_of(self.time_of(what), look) };
        self.held = Some(Held { what, offset, has_changed: false });
        if what != Grab::Position {
            return false;
        }
        let time = self.time_at(x, look);
        self.selected = self.timeline.index_at(time);
        self.move_to(time);
        true
    }

    /// None when nothing is held.
    pub fn drag(&mut self, x: i32, look: &Look) -> Option<Dragged> {
        let held = self.held.as_ref()?;
        let (what, had_changed) = (held.what, held.has_changed);
        let time = self.time_at(x - held.offset, look);
        let next = match what {
            Grab::Start => self.timeline.with_start(time),
            Grab::End => self.timeline.with_end(time),
            Grab::Seam(i) => self.timeline.move_seam(i, time),
            Grab::Position => {
                self.move_to(time);
                return Some(Dragged { changed: None });
            }
        };
        let changed = (next != self.timeline).then(|| {
            let before = std::mem::replace(&mut self.timeline, next);
            (!had_changed).then_some(before)
        });
        if let (Some(held), true) = (&mut self.held, changed.is_some()) {
            held.has_changed = true;
        }
        // The picture follows whatever is dragged, so you see where the cut is.
        self.move_to(self.time_of(what));
        Some(Dragged { changed })
    }

    pub fn release(&mut self) {
        self.held = None;
    }

    // Drawing

    fn make_strip(&self, area: Rect) -> Image {
        let mut strip = Image { pixels: vec![0; area.w as usize * area.h as usize], width: area.w, height: area.h };
        let edge = |slot: usize| (area.w as usize * slot / PICTURES) as i32;
        for (slot, picture) in self.pictures.iter().enumerate() {
            let Some(picture) = picture else { continue };
            let (left, wide) = (edge(slot), edge(slot + 1) - edge(slot));
            if wide < 1 {
                continue;
            }
            // Fills its place, and what does not fit is cut off.
            let (w, h) = (picture.width.max(1) as f32, picture.height.max(1) as f32);
            let scale = (wide as f32 / w).max(area.h as f32 / h);
            let (w, h) = (w * scale, h * scale);
            let made = scale::stretched(picture, ((wide as f32 - w) / 2.0, (area.h as f32 - h) / 2.0, w, h), wide, area.h);
            for y in 0..area.h as usize {
                let from = &made.pixels[y * wide as usize..][..wide as usize];
                strip.pixels[y * area.w as usize + left as usize..][..wide as usize].copy_from_slice(from);
            }
        }
        strip
    }

    pub fn draw(&mut self, ink: &mut Ink, decimal: char) {
        let look = *ink.look;
        let strip = self.strip_area(&look);
        let back = if is_dark(&look) { Color::argb(15, 255, 255, 255) } else { Color::argb(179, 255, 255, 255) };
        ink.to.fill(strip, back);
        if self.strip.is_none() {
            self.strip = Some(self.make_strip(strip));
        }
        if let Some(made) = &self.strip {
            super::put(ink.to, made, strip);
        }
        let (start, end) = (self.x_of(self.timeline.start, &look), self.x_of(self.timeline.end, &look));
        let (top, bottom) = (strip.y, strip.bottom());
        ink.to.fill(Rect::edges(strip.x, top, start, bottom), CUT);
        ink.to.fill(Rect::edges(end, top, strip.right(), bottom), CUT);
        let line = look.px(3);
        for y in [top, bottom - line] {
            ink.to.fill(Rect::new(start - 1, y, end - start + 2, line), look.accent);
        }
        self.draw_parts(ink, strip, (start, end), decimal);
        let handle = look.px(HANDLE);
        draw_handle(ink, Rect::new(start - handle, top, handle, strip.h), true);
        draw_handle(ink, Rect::new(end, top, handle, strip.h), false);

        let (now, half, over) = (self.x_of(self.position, &look) as f32, 2.0 * look.scale, look.px(OVER) as f32);
        let marker = (now - half, top as f32 - over, half * 2.0, strip.h as f32 + over * 2.0);
        ink.round(crate::ink::grown(marker, 0.5), half + 0.5, BLACK);
        ink.round(crate::ink::grown(marker, -0.5), half - 0.5, WHITE);
        self.draw_times(ink, bottom + look.px(3), (start - handle, end + handle));
    }

    fn draw_parts(&self, ink: &mut Ink, strip: Rect, (start, end): (i32, i32), decimal: char) {
        let look = *ink.look;
        let style = Style::bold(12.0 * look.scale);
        for (i, part) in self.timeline.parts.iter().enumerate() {
            let area = Rect::edges(self.x_of(part.from, &look).max(start), strip.y, self.x_of(part.to, &look).min(end), strip.bottom());
            if area.w < 1 {
                continue;
            }
            if part.removed {
                ink.to.fill(area, CUT);
                stripes(ink, area);
            } else if part.speed != 1.0 {
                let text = format_speed(part.speed, decimal);
                let (w, h) = ink.fonts.measure(&text, &style);
                let (w, h) = (w + look.px(7) * 2, h + look.px(2) * 2);
                let badge = Rect::new(area.x + (area.w - w) / 2, area.y + (area.h - h) / 2, w, h);
                if w <= area.w {
                    ink.to.fill_round(badge, h as f32 / 2.0, look.accent);
                    ink.text(&text, &style, badge, Side::Middle, look.on_accent);
                }
            }
            if self.timeline.parts.len() > 1 && i == self.selected {
                let (across, down, wide) = (look.px(4).min(area.w / 2), look.px(4), 2.0 * look.scale);
                let frame = Rect::new(area.x + across, area.y + down, area.w - across * 2, area.h - down * 2);
                ink.ring(crate::ink::floats(frame), 0.0, wide, WHITE);
            }
        }
        for part in &self.timeline.parts[..self.timeline.parts.len() - 1] {
            let x = self.x_of(part.to, &look);
            if x > start && x < end {
                let (outer, inner) = (look.px(5), look.px(3));
                ink.to.fill(Rect::new(x - outer / 2, strip.y, outer, strip.h), BLACK);
                ink.to.fill(Rect::new(x - inner / 2, strip.y, inner, strip.h), look.accent);
            }
        }
    }

    fn draw_times(&self, ink: &mut Ink, y: i32, (left, right): (i32, i32)) {
        let look = *ink.look;
        let style = Style::plain(12.0 * look.scale);
        let texts = [format_time(self.timeline.start), format_time(self.timeline.end)];
        let [(first, high), (last, _)] = [0, 1].map(|i: usize| ink.fonts.measure(&texts[i], &style));
        // Close handles push them apart.
        let missing = (first + last + look.px(8) - (right - left)).max(0);
        let from = (left - missing / 2).clamp(self.area.x, (self.area.right() - first - last - look.px(8)).max(self.area.x));
        let to = (from + first + look.px(8) + last).max(right);
        ink.text(&texts[0], &style, Rect::new(from, y, first, high), Side::Left, secondary(&look));
        ink.text(&texts[1], &style, Rect::new(to - last, y, last, high), Side::Left, secondary(&look));
    }
}

fn stripes(ink: &mut Ink, area: Rect) {
    let scale = ink.look.scale;
    let step = 8.0 * scale;
    ink.to.fill_round_with(area, 0.0, |x, y| {
        let along = ((x - area.x + y - area.y) as f32 + 1.0).rem_euclid(step);
        let away = along.min(step - along) * std::f32::consts::FRAC_1_SQRT_2;
        let cover = (0.75 * scale + 0.5 - away).clamp(0.0, 1.0);
        Color::argb((90.0 * cover) as u8, 255, 255, 255)
    });
}

/// Rounded on the outside only.
fn draw_handle(ink: &mut Ink, area: Rect, is_left: bool) {
    let look = *ink.look;
    let half = area.w / 2;
    ink.to.fill_round(area, 5.0 * look.scale, look.accent);
    ink.to.fill(Rect { x: if is_left { area.right() - half } else { area.x }, w: half, ..area }, look.accent);
    let (wide, high) = (look.px(2), look.px(16));
    ink.to.fill_round(Rect::new(area.x + (area.w - wide) / 2, area.y + (area.h - high) / 2, wide, high), look.scale, look.on_accent);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_speeds_are_written_as_in_csharp() {
        let time = |seconds| format_time(Duration::from_secs_f64(seconds));
        assert_eq!([time(0.0), time(65.99), time(3599.9), time(3600.0), time(37230.5)], ["0:00.0", "1:05.9", "59:59.9", "1:00:00", "10:20:30"]);
        assert_eq!([0.5, 1.25, 4.0].map(|speed| format_speed(speed, ',')), ["0,5\u{d7}", "1,25\u{d7}", "4\u{d7}"]);
    }

    #[test]
    fn a_strip_takes_twelve_pictures_from_all_over() {
        let shown = |count| (0..count).filter(|i| wants(*i, count)).collect::<Vec<_>>();
        assert_eq!(shown(1), [0]);
        assert_eq!(shown(12), (0..12).collect::<Vec<_>>());
        assert_eq!(shown(600), (0..12).map(|i| i * 50 + 25).collect::<Vec<_>>());
    }
}
