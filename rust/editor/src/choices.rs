//! What is remembered from one drawing to the next: colors, lines, text and favorite fonts. The settings file has it in
//! "Annotation", with the names of `AnnotationPreferences.cs`.

use oddsnap_core::look::Color;
use oddsnap_drawing::drawings::WEIGHTS;
use oddsnap_drawing::{Style, TextBox};
use serde_json::{json, Map, Value};

pub const MOST_COLORS: usize = 6;

#[derive(Clone, Debug)]
pub struct Choices {
    /// How it starts. What was changed since is in `Drawings`.
    pub style: Style,
    pub colors: Vec<Color>,
    pub favorites: Vec<String>,
    pub shadow: bool,
    pub smooth: bool,
    pub lens: bool,
    /// With names a newer version may have added.
    before: Map<String, Value>,
    shadow_before: bool,
}

fn color(value: &Value) -> Option<Color> {
    let number = value.as_i64()? as u32;
    Some(Color::rgb((number >> 16) as u8, (number >> 8) as u8, number as u8))
}

/// As .NET writes it, which is mostly below 0.
fn number(color: Color) -> i32 {
    (0xFF00_0000 | u32::from(color.r) << 16 | u32::from(color.g) << 8 | u32::from(color.b)) as i32
}

fn size(value: &Value, low: f32, high: f32) -> Option<f32> {
    value.as_f64().map(|value| value as f32).filter(|value| value.is_finite()).map(|value| value.clamp(low, high))
}

impl Choices {
    /// `all` is everything in the settings file, and `fonts` are those of the system. What is missing or wrong stays as
    /// it is without settings.
    pub fn read(all: &Value, fonts: &[String]) -> Self {
        let own = &all["Annotation"];
        let mut style = Style::default();
        let on = |value: &Value, usual: bool| value.as_bool().unwrap_or(usual);
        style.color = color(&own["ToolColorArgb"]).unwrap_or(style.color);
        // One color was for everything before.
        style.text.color = color(&own["TextColorArgb"]).or_else(|| color(&own["ToolColorArgb"])).unwrap_or(style.text.color);
        style.weight = own["LineWeight"].as_f64().map(|weight| weight as f32).filter(|weight| WEIGHTS.contains(weight)).unwrap_or(style.weight);
        style.filled = on(&own["FillShapes"], style.filled);
        style.hand_drawn = on(&own["HandDrawn"], style.hand_drawn);

        let text = &mut style.text;
        let family = own["TextFontFamily"].as_str().filter(|name| !name.trim().is_empty());
        if let Some(family) = family.and_then(|name| fonts.iter().find(|font| font.to_lowercase() == name.to_lowercase())) {
            text.family = family.clone();
        }
        text.size = size(&own["TextFontSize"], 10.0, 120.0).unwrap_or(text.size);
        text.bold = on(&own["TextBold"], text.bold);
        text.italic = on(&own["TextItalic"], text.italic);
        text.outline = on(&own["TextStroke"], text.outline);
        text.shadow = on(&own["TextShadow"], text.shadow);
        text.background = on(&own["TextBackground"], text.background);
        text.outline_width = size(&own["TextStrokeWidth"], 1.0, 8.0).unwrap_or(text.outline_width);
        text.text_box = match own["TextBackgroundStyle"].as_i64() {
            Some(1) => TextBox::Dark,
            Some(2) => TextBox::Light,
            _ => TextBox::Fill,
        };

        let colors = match own["SavedColors"].as_array() {
            Some(colors) => colors.iter().filter_map(color).take(MOST_COLORS).collect(),
            // The first color starts out saved.
            None => vec![Style::default().color],
        };
        let mut favorites: Vec<String> = Vec::new();
        for font in own["FavoriteFonts"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|name| !name.trim().is_empty()) {
            if !favorites.iter().any(|known| same(known, font)) {
                favorites.push(font.to_owned());
            }
        }
        let shadow = on(&all["AnnotationStrokeShadow"], true);
        Self {
            style,
            colors,
            favorites,
            shadow,
            shadow_before: shadow,
            smooth: on(&all["SmoothFreehand"], true),
            lens: on(&all["ShowCaptureMagnifier"], true),
            before: own.as_object().cloned().unwrap_or_default(),
        }
    }

    /// The settings to write, by name. `style` is how it is now.
    pub fn write(&self, style: &Style) -> Vec<(&'static str, Value)> {
        let text = &style.text;
        let mut favorites = self.favorites.clone();
        favorites.sort_by_key(|name| name.to_uppercase());
        let text_box = match text.text_box {
            TextBox::Fill => 0,
            TextBox::Dark => 1,
            TextBox::Light => 2,
            TextBox::Other(other) => other,
        };
        let now = json!({
            "ToolColorArgb": number(style.color),
            "TextColorArgb": number(text.color),
            "LineWeight": style.weight,
            "FillShapes": style.filled,
            "HandDrawn": style.hand_drawn,
            "TextFontFamily": text.family,
            "TextFontSize": text.size,
            "TextBold": text.bold,
            "TextItalic": text.italic,
            "TextStroke": text.outline,
            "TextShadow": text.shadow,
            "TextBackground": text.background,
            "TextStrokeWidth": text.outline_width,
            "TextBackgroundStyle": text_box,
            "SavedColors": self.colors.iter().map(|color| number(*color)).collect::<Vec<_>>(),
            "FavoriteFonts": favorites,
        });
        let mut own = self.before.clone();
        own.extend(now.as_object().cloned().unwrap_or_default());
        let mut all = vec![("Annotation", Value::from(own))];
        // Another window may have changed it meanwhile, so it is only written when it was changed here.
        if self.shadow != self.shadow_before {
            all.push(("AnnotationStrokeShadow", self.shadow.into()));
        }
        all
    }

    /// The newest is first.
    pub fn save_color(&mut self, color: Color) {
        self.colors.retain(|known| *known != color);
        self.colors.insert(0, color);
        self.colors.truncate(MOST_COLORS);
    }

    pub fn is_favorite(&self, font: &str) -> bool {
        self.favorites.iter().any(|known| same(known, font))
    }

    pub fn toggle_favorite(&mut self, font: &str) {
        if self.is_favorite(font) {
            self.favorites.retain(|known| !same(known, font));
        } else {
            self.favorites.push(font.to_owned());
        }
    }
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fonts() -> Vec<String> {
        vec!["Arial".into(), "Segoe UI".into()]
    }

    #[test]
    fn text_and_shapes_remember_their_own_colors() {
        let mut choices = Choices::read(&json!({}), &fonts());
        choices.style.color = Color::rgb(1, 2, 3);
        choices.style.text.color = Color::rgb(200, 100, 50);
        let written = choices.write(&choices.style);
        assert_eq!(written.len(), 1);
        assert_eq!(written[0].1["ToolColorArgb"], json!(-16711165));
        let again = Choices::read(&json!({ "Annotation": written[0].1 }), &fonts());
        assert_eq!(again.style, choices.style);
        assert_eq!(again.colors, [Color::rgb(255, 0, 0)]);
    }

    #[test]
    fn text_starts_with_the_color_it_had_before() {
        let choices = Choices::read(&json!({ "Annotation": { "ToolColorArgb": -16776961 } }), &fonts());
        assert_eq!((choices.style.color, choices.style.text.color), (Color::rgb(0, 0, 255), Color::rgb(0, 0, 255)));
    }

    #[test]
    fn what_is_wrong_is_left_out_and_what_is_new_is_kept() {
        let all = json!({ "AnnotationStrokeShadow": false, "Annotation": {
            "LineWeight": 0.7, "TextFontFamily": "gone", "TextFontSize": 900, "TextStrokeWidth": "x", "TextBackgroundStyle": 9,
            "SavedColors": [1, 2, 3, 4, 5, 6, 7, 8], "FavoriteFonts": ["arial", "Arial", " ", 4], "New": 5 } });
        let mut choices = Choices::read(&all, &fonts());
        let style = choices.style.clone();
        assert_eq!((style.weight, style.text.family.as_str(), style.text.size, style.text.outline_width), (1.0, "Segoe UI", 120.0, 2.0));
        assert_eq!((choices.colors.len(), choices.favorites.len(), style.text.text_box), (6, 1, TextBox::Fill));
        assert!(!choices.shadow);
        choices.shadow = true;
        choices.toggle_favorite("ARIAL");
        choices.toggle_favorite("b");
        choices.toggle_favorite("A");
        let written = choices.write(&style);
        assert_eq!(written[0].1["New"], 5);
        assert_eq!(written[0].1["FavoriteFonts"], json!(["A", "b"]));
        assert_eq!(written[1], ("AnnotationStrokeShadow", json!(true)));
    }

    #[test]
    fn a_saved_color_is_first_and_only_once() {
        let mut choices = Choices::read(&json!({}), &fonts());
        for shade in 0..8 {
            choices.save_color(Color::rgb(shade, 0, 0));
        }
        choices.save_color(Color::rgb(5, 0, 0));
        assert_eq!(choices.colors.iter().map(|color| color.r).collect::<Vec<_>>(), [5, 7, 6, 4, 3, 2]);
    }
}
