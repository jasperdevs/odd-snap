//! Mouse clicks and pressed keys in a recording, as data. What shows them is told by the system, and drawn elsewhere.

use crate::clock::Clock;
use crate::Size;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::look::Color;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const ALT: u32 = 1;
pub const CONTROL: u32 = 2;
pub const SHIFT: u32 = 4;
pub const WINDOWS: u32 = 8;

const CLICK_TIME: Duration = Duration::from_millis(450);
const KEY_TIME: Duration = Duration::from_millis(1500);
const KEY_FADE: Duration = Duration::from_millis(250);
const LEFT: Color = Color::rgb(255, 200, 0);
const OTHER: Color = Color::rgb(60, 150, 255);
const MOST_TYPED: usize = 28;

/// Which pressed keys are shown, in the order of the settings file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keys {
    /// Never what is typed, like a password.
    Shortcuts,
    All,
}

struct Click {
    at: Point,
    left: bool,
    time: Duration,
    held: bool,
}

struct Seen {
    clicks: Vec<Click>,
    keys: PressedKeys,
    last_key: Option<Duration>,
}

pub struct InputOverlay {
    pub clicks: bool,
    pub keys: Option<Keys>,
    clock: Arc<dyn Clock>,
    seen: Mutex<Seen>,
}

impl InputOverlay {
    pub fn new(clicks: bool, keys: Option<Keys>, clock: Arc<dyn Clock>) -> Self {
        let seen = Seen { clicks: Vec::new(), keys: PressedKeys::new(keys.unwrap_or(Keys::Shortcuts)), last_key: None };
        Self { clicks, keys, clock, seen: Mutex::new(seen) }
    }

    pub fn click(&self, at: Point, left: bool) {
        if self.clicks {
            let now = self.clock.now();
            let clicks = &mut self.seen.lock().unwrap().clicks;
            clicks.retain(|click| click.held || now.saturating_sub(click.time) <= CLICK_TIME);
            clicks.push(Click { at, left, time: now, held: true });
        }
    }

    pub fn release(&self) {
        self.seen.lock().unwrap().clicks.iter_mut().for_each(|click| click.held = false);
    }

    /// `key` is a number of Windows, and `typed` the text it types.
    pub fn press(&self, modifiers: u32, key: u32, typed: Option<&str>) {
        let Some(keys) = self.keys else { return };
        let now = self.clock.now();
        let mut seen = self.seen.lock().unwrap();
        let fresh = seen.last_key.is_none_or(|last| now.saturating_sub(last) > KEY_TIME);
        if seen.keys.add(modifiers, key, typed.filter(|_| keys == Keys::All), fresh) {
            seen.last_key = Some(now);
        }
    }

    /// What there is to show now, if anything. `area` is the recorded part of the screen, and `pointer` where the mouse
    /// is: a button that is held moves with it.
    pub fn observe(&self, area: Rect, pointer: Option<Point>) -> Option<Moment> {
        let now = self.clock.now();
        let seen = self.seen.lock().unwrap();
        let clicks: Vec<_> = seen
            .clicks
            .iter()
            .map(|click| (click, now.saturating_sub(click.time)))
            .filter(|(click, age)| click.held || *age < CLICK_TIME)
            .map(|(click, age)| {
                let at = pointer.filter(|_| click.held).unwrap_or(click.at);
                ClickMark {
                    at: Point { x: at.x - area.x, y: at.y - area.y },
                    left: click.left,
                    held: click.held,
                    progress: (age.as_secs_f32() / CLICK_TIME.as_secs_f32()).min(1.0),
                }
            })
            .collect();
        let age = seen.last_key.map(|last| now.saturating_sub(last)).filter(|age| *age < KEY_TIME);
        if clicks.is_empty() && age.is_none() {
            return None;
        }
        let opacity = age.map_or(0.0, |age| ((KEY_TIME - age).as_secs_f32() / KEY_FADE.as_secs_f32()).min(1.0));
        let keys = if age.is_some() { seen.keys.text() } else { String::new() };
        Some(Moment { picture: Size::new(area.w, area.h), clicks, keys, keys_opacity: opacity })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClickMark {
    /// In the picture.
    pub at: Point,
    pub left: bool,
    pub held: bool,
    /// From 0 to 1.
    pub progress: f32,
}

/// What there is to show at one moment, in the picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub picture: Size,
    pub clicks: Vec<ClickMark>,
    pub keys: String,
    pub keys_opacity: f32,
}

/// A disc, or a ring when it has a width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub at: Point,
    pub radius: f32,
    pub width: Option<f32>,
    pub color: Color,
    /// Up to 255.
    pub opacity: u8,
}

/// The dark box with white text at the bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub radius: f32,
    pub color: Color,
    pub opacity: u8,
    /// The size of the text in it, and where that starts.
    pub text_size: f32,
    pub text_x: f32,
    pub text_y: f32,
    pub text_opacity: u8,
}

impl Moment {
    /// Large enough to read when a large recording is watched in a small player.
    pub fn scale(&self) -> f32 {
        (self.picture.w.min(self.picture.h) as f32 / 900.0).clamp(0.8, 2.2)
    }

    /// Everything that `paint` can cover.
    pub fn areas(&self) -> Vec<Rect> {
        let reach = (40.0 * self.scale()).ceil() as i32;
        let mut areas: Vec<_> = self.clicks.iter().map(|click| Rect::new(click.at.x - reach, click.at.y - reach, reach * 2, reach * 2)).collect();
        if !self.keys.is_empty() {
            let height = (120.0 * self.scale()).ceil() as i32;
            areas.push(Rect::new(0, self.picture.h - height, self.picture.w, height));
        }
        areas
    }

    pub fn circles(&self) -> Vec<Circle> {
        let scale = self.scale();
        let mut circles = Vec::new();
        for click in &self.clicks {
            let color = if click.left { LEFT } else { OTHER };
            if click.held {
                circles.push(Circle { at: click.at, radius: 17.0 * scale, width: None, color, opacity: 110 });
            }
            if click.progress < 1.0 {
                let left = 1.0 - click.progress;
                let radius = (12.0 + 22.0 * (1.0 - left * left)) * scale;
                circles.push(Circle { at: click.at, radius, width: Some(4.0 * scale), color, opacity: (230.0 * left) as u8 });
            }
        }
        circles
    }

    /// In pixels, for the font of `key_box`. Segoe UI Semibold, or what the system has like it.
    pub fn text_size(&self) -> f32 {
        26.0 * self.scale()
    }

    /// `text` is how large the keys are in `text_size`, and `corner` how round surfaces are.
    pub fn key_box(&self, text: (f32, f32), corner: f32) -> Option<KeyBox> {
        if self.keys.is_empty() {
            return None;
        }
        let scale = self.scale();
        let (pad_x, pad_y) = (18.0 * scale, 9.0 * scale);
        let (w, h) = (text.0 + pad_x * 2.0, text.1 + pad_y * 2.0);
        // A narrow recording shrinks the text instead of cutting it off.
        let fit = ((self.picture.w as f32 - 16.0) / w).clamp(0.0, 1.0);
        let (middle, y) = (self.picture.w as f32 / 2.0, self.picture.h as f32 - 28.0 * scale - h * fit);
        Some(KeyBox {
            x: middle - w * fit / 2.0,
            y,
            w: w * fit,
            h: h * fit,
            radius: corner * scale * fit,
            color: Color::rgb(24, 24, 24),
            opacity: (225.0 * self.keys_opacity) as u8,
            text_size: self.text_size() * fit,
            text_x: middle - text.0 * fit / 2.0,
            text_y: y + pad_y * fit,
            text_opacity: (255.0 * self.keys_opacity) as u8,
        })
    }
}

/// Decides which key presses are shown, and how.
struct PressedKeys {
    keys: Keys,
    shown: String,
    typing: bool,
    times: u32,
}

impl PressedKeys {
    fn new(keys: Keys) -> Self {
        Self { keys, shown: String::new(), typing: false, times: 0 }
    }

    fn text(&self) -> String {
        if self.times > 1 { format!("{} ×{}", self.shown, self.times) } else { self.shown.clone() }
    }

    /// `fresh` is when the last key is no longer on the screen. False if this one is not shown.
    fn add(&mut self, modifiers: u32, key: u32, typed: Option<&str>, fresh: bool) -> bool {
        // A modifier or lock key by itself.
        if matches!(key, 0x10..=0x12 | 0x14 | 0x5B | 0x5C | 0x90 | 0x91 | 0xA0..=0xA5) {
            return false;
        }
        // AltGr counts as Ctrl+Alt, but types a character.
        let shortcut = modifiers & (CONTROL | ALT | WINDOWS) != 0 && typed.is_none();
        let named = matches!(key, 0x08 | 0x09 | 0x0D | 0x1B | 0x21..=0x28 | 0x2C..=0x2E | 0x70..=0x87);
        if shortcut || named {
            let name = shortcut_name(modifiers, key);
            self.times = if !fresh && !self.typing && name == self.shown { self.times + 1 } else { 1 };
            self.shown = name;
            self.typing = false;
            return true;
        }
        let Some(typed) = typed.filter(|_| self.keys == Keys::All) else { return false };
        if fresh || !self.typing {
            self.shown.clear();
        }
        self.shown += typed;
        let more = self.shown.chars().count().saturating_sub(MOST_TYPED);
        self.shown = self.shown.chars().skip(more).collect();
        self.typing = true;
        self.times = 1;
        true
    }
}

/// Like "Ctrl + Shift + S". On a Mac, what Ctrl does elsewhere is Cmd, and signs stand next to each other.
fn shortcut_name(modifiers: u32, key: u32) -> String {
    let key = key_name(key);
    let held = |list: [(u32, &'static str); 4]| list.into_iter().filter(|(bit, _)| modifiers & bit != 0).map(|(_, name)| name);
    if cfg!(target_os = "macos") {
        return held([(WINDOWS, "⌃"), (ALT, "⌥"), (SHIFT, "⇧"), (CONTROL, "⌘")]).collect::<String>() + &key;
    }
    let windows = if cfg!(target_os = "linux") { "Super" } else { "Win" };
    let names = held([(WINDOWS, windows), (CONTROL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift")]);
    names.map(str::to_owned).chain([key]).collect::<Vec<_>>().join(" + ")
}

/// The names that the C# app shows.
fn key_name(key: u32) -> String {
    let name = match key {
        0x30..=0x39 | 0x41..=0x5A => return char::from(key as u8).to_string(),
        0x60..=0x69 => return format!("NumPad{}", key - 0x60),
        0x70..=0x87 => return format!("F{}", key - 0x6F),
        0x03 => "Cancel",
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0C => "Clear",
        0x0D => "Enter",
        0x13 => "Pause",
        0x1B => "Esc",
        0x20 => "Space",
        0x21 => "Page Up",
        0x22 => "Page Down",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "Left",
        0x26 => "Up",
        0x27 => "Right",
        0x28 => "Down",
        0x29 => "Select",
        0x2A => "Print",
        0x2B => "Execute",
        0x2C => "PrintScreen",
        0x2D => "Insert",
        0x2E => "Delete",
        0x2F => "Help",
        0x5D => "Apps",
        0x5F => "Sleep",
        0x6A => "Multiply",
        0x6B => "Add",
        0x6C => "Separator",
        0x6D => "Subtract",
        0x6E => "Decimal",
        0x6F => "Divide",
        0xA6 => "BrowserBack",
        0xA7 => "BrowserForward",
        0xA8 => "BrowserRefresh",
        0xA9 => "BrowserStop",
        0xAA => "BrowserSearch",
        0xAB => "BrowserFavorites",
        0xAC => "BrowserHome",
        0xAD => "VolumeMute",
        0xAE => "VolumeDown",
        0xAF => "VolumeUp",
        0xB0 => "MediaNextTrack",
        0xB1 => "MediaPreviousTrack",
        0xB2 => "MediaStop",
        0xB3 => "MediaPlayPause",
        0xB4 => "LaunchMail",
        0xB5 => "SelectMedia",
        0xB6 => "LaunchApplication1",
        0xB7 => "LaunchApplication2",
        0xBA => ";",
        0xBB => "=",
        0xBC => ",",
        0xBD => "-",
        0xBE => ".",
        0xBF => "/",
        0xC0 => "`",
        0xDB => "[",
        0xDC => "\\",
        0xDD => "]",
        0xDE => "'",
        0xDF => "Oem8",
        0xE2 => "OemBackslash",
        _ => "None",
    };
    name.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::TestClock;

    const S: u32 = 0x53;

    #[test]
    fn shortcuts_only_never_shows_typed_text() {
        let mut keys = PressedKeys::new(Keys::Shortcuts);
        assert!(!keys.add(0, S, None, true));
        assert!(!keys.add(SHIFT, S, Some("S"), true)); // a capital letter in a password
        assert_eq!(keys.text(), "");
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn shows_shortcuts_and_counts_repeats() {
        let mut keys = PressedKeys::new(Keys::Shortcuts);
        assert!(!keys.add(0, 0x10, None, true));
        assert!(keys.add(CONTROL | SHIFT, S, None, true));
        assert_eq!(keys.text(), "Ctrl + Shift + S");
        keys.add(CONTROL | SHIFT, S, None, false);
        assert_eq!(keys.text(), "Ctrl + Shift + S ×2");
        keys.add(0, 0x0D, None, false);
        assert_eq!(keys.text(), "Enter");
    }

    #[test]
    fn all_keys_collects_typed_text_until_it_is_gone() {
        let mut keys = PressedKeys::new(Keys::All);
        keys.add(0, 0x48, Some("h"), true);
        keys.add(0, 0x49, Some("i"), false);
        assert_eq!(keys.text(), "hi");
        keys.add(CONTROL | ALT, 0x45, Some("€"), false); // AltGr+E
        assert_eq!(keys.text(), "hi€");
        keys.add(0, 0x48, Some("x"), true);
        assert_eq!(keys.text(), "x");
        for _ in 0..60 {
            keys.add(0, 0x41, Some("a"), false);
        }
        assert_eq!(keys.text(), "a".repeat(28));
    }

    #[test]
    fn clicks_grow_and_fade_and_follow_the_mouse_while_held() {
        let clock = Arc::new(TestClock::default());
        let overlay = InputOverlay::new(true, Some(Keys::Shortcuts), clock.clone());
        let (area, at) = (Rect::new(100, 50, 1920, 900), Point { x: 300, y: 250 });
        assert_eq!(overlay.observe(area, None), None);
        overlay.click(at, true);
        clock.sleep(CLICK_TIME * 2);
        let moment = overlay.observe(area, Some(Point { x: 310, y: 250 })).unwrap();
        assert_eq!(moment.clicks[0].at, Point { x: 210, y: 200 });
        assert_eq!(moment.circles(), [Circle { at: Point { x: 210, y: 200 }, radius: 17.0, width: None, color: LEFT, opacity: 110 }]);
        overlay.release();
        assert_eq!(overlay.observe(area, None), None);
        overlay.click(at, false);
        overlay.release();
        clock.sleep(CLICK_TIME / 2);
        let ring = overlay.observe(area, None).unwrap().circles()[0];
        assert_eq!((ring.radius, ring.width, ring.color, ring.opacity), (28.5, Some(4.0), OTHER, 115));
    }

    #[test]
    fn keys_fade_and_fit_into_narrow_recordings() {
        let clock = Arc::new(TestClock::default());
        let overlay = InputOverlay::new(false, Some(Keys::Shortcuts), clock.clone());
        overlay.click(Point::default(), true); // not asked for
        overlay.press(0, 0x0D, None);
        let see = |w| overlay.observe(Rect::new(0, 0, w, 900), None);
        let moment = see(1600).unwrap();
        assert_eq!((moment.clicks.len(), moment.keys.as_str(), moment.keys_opacity), (0, "Enter", 1.0));
        let place = moment.key_box((64.0, 34.0), 8.0).unwrap();
        assert_eq!((place.x, place.y, place.w, place.h), (750.0, 820.0, 100.0, 52.0));
        let narrow = see(66).unwrap().key_box((164.0, 34.0), 8.0).unwrap();
        assert!(narrow.x >= 0.0 && narrow.w <= 50.0 && narrow.text_size < 6.0);
        clock.sleep(KEY_TIME - KEY_FADE / 2);
        assert_eq!(see(1600).unwrap().keys_opacity, 0.5);
        clock.sleep(KEY_FADE);
        assert_eq!(see(1600), None);
    }
}
