//! Colors and sizes of what OddSnap draws itself. They are those of `Theme.cs`, `Look.Windows.cs` and `UiChrome.cs`.

/// Not multiplied by its alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub a: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { a: 255, r, g, b }
    }

    pub const fn argb(a: u8, r: u8, g: u8, b: u8) -> Self {
        Self { a, r, g, b }
    }
}

/// Whose colors they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Windows,
    Mac,
    /// Of GNOME, for everything on Linux.
    Gnome,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub surface: Color,
    pub hover: Color,
    /// A button on a picture, which cannot be see-through.
    pub button: Color,
    pub button_hovered: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub on_accent: Color,
    /// The user has a contrast theme. What is a different shade otherwise gets a line around it then.
    pub has_contrast: bool,
    /// 1 at 96 dots per inch, 1.5 at 150%.
    pub scale: f32,
}

impl Look {
    pub fn new(dark: bool, accent: Color, scale: f32) -> Self {
        let ink = if dark { 255 } else { 0 };
        let on_accent = if dark { Color::rgb(0, 0, 0) } else { Color::rgb(255, 255, 255) };
        Self {
            surface: if dark { Color::rgb(44, 44, 44) } else { Color::rgb(243, 243, 243) },
            hover: Color::argb(if dark { 15 } else { 9 }, ink, ink, ink),
            button: if dark { Color::rgb(44, 44, 44) } else { Color::rgb(243, 243, 243) },
            button_hovered: if dark { Color::rgb(40, 40, 40) } else { Color::rgb(249, 249, 249) },
            text: if dark { Color::rgb(255, 255, 255) } else { Color::rgb(24, 24, 24) },
            muted: Color::argb(if dark { 135 } else { 114 }, ink, ink, ink),
            accent: readable(accent, on_accent, if dark { 255 } else { 0 }),
            on_accent,
            has_contrast: false,
            scale,
        }
    }

    /// `accent`: None when the user chose none.
    pub fn of(style: Style, dark: bool, accent: Option<Color>, scale: f32) -> Self {
        let (surface, button, button_hovered, usual) = match (style, dark) {
            (Style::Windows, _) => {
                let usual = if dark { Color::rgb(76, 194, 255) } else { Color::rgb(0, 95, 184) };
                return Self::new(dark, accent.unwrap_or(usual), scale);
            }
            (Style::Mac, true) => (Color::rgb(42, 42, 44), Color::rgb(46, 46, 46), Color::rgb(50, 50, 50), Color::rgb(0, 122, 255)),
            (Style::Mac, false) => (Color::rgb(246, 246, 246), Color::rgb(246, 246, 246), Color::rgb(255, 255, 255), Color::rgb(0, 122, 255)),
            (Style::Gnome, true) => (Color::rgb(48, 48, 52), Color::rgb(54, 54, 58), Color::rgb(46, 46, 50), Color::rgb(53, 132, 228)),
            (Style::Gnome, false) => (Color::rgb(250, 250, 251), Color::rgb(255, 255, 255), Color::rgb(255, 255, 255), Color::rgb(53, 132, 228)),
        };
        // As these systems do it: the accent stays as it was chosen, and what is on it changes.
        let accent = accent.unwrap_or(usual);
        Self { surface, button, button_hovered, accent, on_accent: on(accent), ..Self::new(dark, accent, scale) }
    }

    /// For a menu on GNOME, which is lighter than other surfaces.
    pub fn of_gnome_menu(&self) -> Self {
        let surface = if self.is_dark() { Color::rgb(54, 54, 58) } else { Color::rgb(255, 255, 255) };
        Self { surface, hover: self.ink(26, 26), ..*self }
    }

    /// Only the colors of a contrast theme: of windows, of what is chosen, and of what is on those.
    pub fn of_contrast_theme(window: Color, text: Color, chosen: Color, on_chosen: Color, scale: f32) -> Self {
        Self {
            surface: window,
            hover: window,
            button: window,
            button_hovered: window,
            text,
            muted: text,
            accent: chosen,
            on_accent: on_chosen,
            has_contrast: true,
            scale,
        }
    }

    pub fn is_dark(&self) -> bool {
        contrast(self.surface, Color::rgb(255, 255, 255)) > contrast(self.surface, Color::rgb(0, 0, 0))
    }

    /// For text that is less important, but still has to be read.
    pub fn quiet(&self) -> Color {
        if self.has_contrast { self.text } else { self.ink(197, 158) }
    }

    /// White on dark, or black on light, as strong as said for each.
    pub fn ink(&self, on_dark: u8, on_light: u8) -> Color {
        if self.is_dark() { Color::argb(on_dark, 255, 255, 255) } else { Color::argb(on_light, 0, 0, 0) }
    }

    pub fn px(&self, size: i32) -> i32 {
        ((size as f32 * self.scale).round() as i32).max(1)
    }
}

pub const SURFACE_RADIUS: i32 = 8;
pub const CONTROL_RADIUS: i32 = 4;
/// How dark it gets around a selection.
pub const DIM: Color = Color::argb(110, 0, 0, 0);
pub const FRAME_LINE: Color = Color::rgb(255, 255, 255);
pub const FRAME_EDGE: Color = Color::argb(120, 0, 0, 0);

/// White, or black that lets some of the color through, whichever can be read better on it.
fn on(color: Color) -> Color {
    let light = f64::from(color.r) * 0.299 + f64::from(color.g) * 0.587 + f64::from(color.b) * 0.114;
    let part = |channel: u8| (f64::from(channel) * 0.15).round() as u8;
    if light > 165.0 { Color::rgb(part(color.r), part(color.g), part(color.b)) } else { Color::rgb(255, 255, 255) }
}

/// The accent color of Windows as OddSnap uses it, with black on it when it is dark, and else white.
pub fn readable_accent(accent: Color, dark: bool) -> Color {
    let ink = if dark { 0 } else { 255 };
    readable(accent, Color::rgb(ink, ink, ink), 255 - ink)
}

/// What is on a very dark or very pale accent could not be read, so such a one gets moved towards white or black just
/// far enough. Ordinary accents stay as they are.
fn readable(accent: Color, on: Color, towards: u8) -> Color {
    let mix = |from: u8, step: u8| {
        (f64::from(from) + (f64::from(towards) - f64::from(from)) * f64::from(step) / 20.0).round_ties_even() as u8
    };
    (0..=20)
        .map(|step| Color::rgb(mix(accent.r, step), mix(accent.g, step), mix(accent.b, step)))
        .find(|color| contrast(*color, on) >= 5.0)
        .unwrap_or(accent)
}

/// From 1, the same, to 21, black on white.
pub fn contrast(a: Color, b: Color) -> f64 {
    let linear = |channel: u8| {
        let value = f64::from(channel) / 255.0;
        if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
    };
    let light = |c: Color| 0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b) + 0.05;
    light(a).max(light(b)) / light(a).min(light(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_on_the_accent_can_be_read() {
        let (blue, light_blue) = (Color::rgb(0, 95, 184), Color::rgb(76, 194, 255));
        assert_eq!((readable_accent(blue, false), readable_accent(light_blue, true)), (blue, light_blue));
        assert!(contrast(readable_accent(Color::rgb(250, 245, 200), false), Color::rgb(255, 255, 255)) >= 5.0);
        assert!(contrast(readable_accent(Color::rgb(12, 10, 40), true), Color::rgb(0, 0, 0)) >= 5.0);
    }

    #[test]
    fn a_contrast_theme_uses_only_its_own_colors() {
        let (window, text) = (Color::rgb(32, 32, 32), Color::rgb(0, 255, 0));
        let look = Look::of_contrast_theme(window, text, Color::rgb(142, 227, 240), Color::rgb(38, 59, 80), 1.5);
        assert!(look.is_dark() && look.has_contrast);
        assert_eq!((look.quiet(), look.muted, look.hover, look.px(2)), (text, text, window, 3));
        let ordinary = Look::new(false, Color::rgb(0, 95, 184), 1.0);
        assert!(!ordinary.is_dark() && !ordinary.has_contrast);
        assert_eq!(ordinary.quiet(), Color::argb(158, 0, 0, 0));
    }

    #[test]
    fn every_system_has_its_own_colors() {
        for dark in [true, false] {
            let usual = if dark { Color::rgb(76, 194, 255) } else { Color::rgb(0, 95, 184) };
            assert_eq!(Look::of(Style::Windows, dark, None, 1.5), Look::new(dark, usual, 1.5));
            for style in [Style::Mac, Style::Gnome] {
                let look = Look::of(style, dark, None, 1.0);
                assert_eq!(look.is_dark(), dark);
                assert_eq!(look.of_gnome_menu().is_dark(), dark);
                assert_ne!(look.surface, Look::new(dark, usual, 1.0).surface);
                assert_eq!(look.on_accent, Color::rgb(255, 255, 255));
            }
        }
        let yellow = Color::rgb(255, 204, 0);
        let look = Look::of(Style::Mac, false, Some(yellow), 1.0);
        assert_eq!((look.accent, look.on_accent), (yellow, Color::rgb(38, 31, 0)));
    }

    #[test]
    fn icons_can_be_read_on_every_accent() {
        for dark in [true, false] {
            for accent in [Color::rgb(10, 10, 10), Color::rgb(90, 90, 90), Color::rgb(250, 250, 240), Color::rgb(0, 0, 160)] {
                let look = Look::new(dark, accent, 1.0);
                assert!(contrast(look.accent, look.on_accent) >= 5.0, "{dark} {accent:?}");
            }
        }
        let ordinary = Color::rgb(76, 194, 255);
        assert_eq!(Look::new(true, ordinary, 1.0).accent, ordinary);
    }
}
