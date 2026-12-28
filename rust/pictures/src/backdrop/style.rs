//! How a background can look, as it is kept in the settings and in saved drawings.

use super::render::PRESETS;
use super::waves;
use serde_json::{json, Value};

macro_rules! choices {
    ($(#[$about:meta])* $name:ident: $($choice:ident),+) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub enum $name {
            #[default]
            $($choice),+
        }

        impl $name {
            /// As the settings keep it. One from a newer version is the first.
            pub fn from_number(number: i64) -> Self {
                [$(Self::$choice),+].into_iter().find(|choice| *choice as i64 == number).unwrap_or_default()
            }
        }
    };
}

choices! {
    /// What a screenshot gets before it goes on its background. A thin see-through edge, a title bar with the buttons of
    /// Windows or with three dots, a browser, an instant photo, a white edge, or more cards behind it.
    Frame: None, Glass, Window, Dots, Browser, Photo, Edge, Stack
}
choices! {
    /// Of the whole picture, with its background.
    Shape: Auto, Square, Landscape4x3, Widescreen16x9, Portrait4x5, Portrait9x16
}
choices! {
    /// In the middle, or against an edge.
    Placement: Center, Top, Bottom, Left, Right
}

/// Sizes are relative, so a look fits small and large screenshots.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    /// One of the names below, or of a blend, a color or waves.
    pub background: String,
    pub image_path: Option<String>,
    /// Like "#FF8800, #2266CC".
    pub own_color_list: Option<String>,
    pub frame: Frame,
    pub shape: Shape,
    pub placement: Placement,
    /// Gives what is in the screenshot the same space on every side.
    pub even_margins: bool,
    /// In percent of the longer edge.
    pub padding: f64,
    /// In thousandths of the longer edge.
    pub corners: f64,
    /// 0 is none, 100 is strong.
    pub shadow: f64,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            background: Self::BLUE.into(),
            image_path: None,
            own_color_list: None,
            frame: Frame::None,
            shape: Shape::Auto,
            placement: Placement::Center,
            even_margins: false,
            padding: 7.0,
            corners: 10.0,
            shadow: 50.0,
        }
    }
}

impl Style {
    pub const WALLPAPER: &str = "wallpaper";
    pub const BLUR: &str = "blur";
    pub const TRANSPARENT: &str = "none";
    pub const OWN_IMAGE: &str = "image";
    pub const OWN_COLORS: &str = "colors";
    /// Colors that go with the screenshot.
    pub const MATCH: &str = "match";
    // Those of OddSnap: a selected area with dark around it. The names are from before, so saved looks keep working.
    pub const BLUE: &str = "hills";
    pub const SUNSET: &str = "hills-sunset";
    pub const NIGHT: &str = "hills-night";

    pub fn of(background: &str) -> Self {
        Self { background: background.into(), ..Self::default() }
    }

    /// Whether [`super::render`] needs a picture from a file: the one at `image_path`, or the wallpaper.
    pub fn needs_picture(&self) -> bool {
        matches!(self.background.as_str(), Self::OWN_IMAGE | Self::WALLPAPER)
    }

    /// From the "Backdrop" of the settings, or the "Look" of a saved drawing. What is missing is as usual.
    pub fn from_json(value: &Value) -> Self {
        let usual = Self::default();
        let text = |name: &str| value[name].as_str().map(str::to_owned);
        let number = |name: &str| value[name].as_i64().unwrap_or(0);
        let amount = |name: &str, usual: f64| value[name].as_f64().unwrap_or(usual);
        Self {
            background: text("Background").unwrap_or(usual.background),
            image_path: text("ImagePath"),
            own_color_list: text("OwnColorList"),
            frame: Frame::from_number(number("Frame")),
            shape: Shape::from_number(number("Shape")),
            placement: Placement::from_number(number("Placement")),
            even_margins: value["EvenMargins"].as_bool().unwrap_or(false),
            padding: amount("Padding", usual.padding),
            corners: amount("Corners", usual.corners),
            shadow: amount("Shadow", usual.shadow),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "Background": self.background,
            "ImagePath": self.image_path,
            "OwnColorList": self.own_color_list,
            "Frame": self.frame as i64,
            "Shape": self.shape as i64,
            "Placement": self.placement as i64,
            "EvenMargins": self.even_margins,
            "Padding": self.padding,
            "Corners": self.corners,
            "Shadow": self.shadow,
        })
    }
}

/// Remembers a look that was put on one screenshot. It does not replace the one that every screenshot gets, unless that
/// was asked for. `on` and `usual` are "AddBackdrop" and "Backdrop" of the settings.
pub fn remember(on: &mut bool, usual: &mut Style, look: Style, for_every: bool, was_for_every: bool) {
    if for_every || was_for_every {
        *on = for_every;
    } else if *on {
        return;
    }
    *usual = look;
}

pub const OWN_COLORS_AT_FIRST: &str = "#FF8A5C, #7A5CFF";

/// Every background in the order they are offered, with its text. The wallpaper only where it can be read.
pub fn backgrounds() -> Vec<(&'static str, String)> {
    let mut all: Vec<(&str, String)> = [
        (Style::MATCH, "Match the screenshot"),
        (Style::BLUR, "Blurred screenshot"),
        (Style::BLUE, "OddSnap blue"),
        (Style::SUNSET, "OddSnap sunset"),
        (Style::NIGHT, "OddSnap night"),
    ]
    .map(|(name, text)| (name, text.to_owned()))
    .to_vec();
    all.extend(waves::ALL.iter().map(|(name, _)| (*name, "Waves".to_owned())));
    all.extend(PRESETS.iter().map(|(name, _)| (*name, name[..1].to_ascii_uppercase() + &name[1..])));
    let last = [
        (Style::WALLPAPER, "Desktop wallpaper"),
        (Style::TRANSPARENT, "No background"),
        (Style::OWN_COLORS, "Your own colors"),
        (Style::OWN_IMAGE, "Choose a picture..."),
    ];
    all.extend(last.map(|(name, text)| (name, text.to_owned())));
    all
}

pub const FRAMES: [(Frame, &str); 8] = [
    (Frame::None, "None"),
    (Frame::Glass, "Glass edge"),
    (Frame::Edge, "White edge"),
    (Frame::Stack, "Stack"),
    (Frame::Window, "Windows window"),
    (Frame::Dots, "Window with dots"),
    (Frame::Browser, "Browser"),
    (Frame::Photo, "Instant photo"),
];

pub const SHAPES: [(Shape, &str); 6] = [
    (Shape::Auto, "Same as the screenshot"),
    (Shape::Square, "Square"),
    (Shape::Widescreen16x9, "Wide, 16:9"),
    (Shape::Landscape4x3, "Wide, 4:3"),
    (Shape::Portrait4x5, "Tall, 4:5"),
    (Shape::Portrait9x16, "Tall, 9:16"),
];

pub const PLACEMENTS: [(Placement, &str); 5] = [
    (Placement::Center, "Center"),
    (Placement::Top, "Top"),
    (Placement::Bottom, "Bottom"),
    (Placement::Left, "Left"),
    (Placement::Right, "Right"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_replaces_the_look_of_every_screenshot_when_asked() {
        // On before, asked for, was asked for, on after, look replaced.
        for (on, every, was, on_after, replaced) in [
            (false, true, false, true, true),
            (true, false, true, false, true),
            (true, false, false, true, false),
            (false, false, false, false, true),
        ] {
            let (mut now, mut usual) = (on, Style::of(Style::NIGHT));
            remember(&mut now, &mut usual, Style::of(Style::SUNSET), every, was);
            assert_eq!((now, usual.background == Style::SUNSET), (on_after, replaced));
        }
    }

    #[test]
    fn a_look_comes_back_as_it_was() {
        let look = Style {
            image_path: Some("C:\\a.png".into()),
            frame: Frame::Stack,
            shape: Shape::Portrait9x16,
            placement: Placement::Right,
            even_margins: true,
            padding: 3.5,
            ..Style::of("peach")
        };
        assert_eq!(Style::from_json(&look.to_json()), look);
        assert_eq!(look.to_json()["Frame"], 7);
        assert_eq!(Style::from_json(&json!({"Frame": 99, "Corners": 4})), Style { corners: 4.0, ..Style::default() });
        assert_eq!(Style::from_json(&Value::Null), Style::default());
    }

    #[test]
    fn every_choice_is_offered_once() {
        assert_eq!(backgrounds().len(), 5 + 6 + 19 + 4);
        assert!((0..8).all(|i| FRAMES.iter().filter(|f| f.0 as i64 == i).count() == 1));
        assert!((0..6).all(|i| SHAPES.iter().filter(|f| f.0 as i64 == i).count() == 1));
        assert!((0..5).all(|i| PLACEMENTS.iter().filter(|f| f.0 as i64 == i).count() == 1));
    }
}
