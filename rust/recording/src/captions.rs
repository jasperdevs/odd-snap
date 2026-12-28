//! Captions as files: one to draw them on a video, one to use elsewhere.

use crate::timeline::Timeline;
use crate::Size;
use oddsnap_core::text::{Fonts, Style};
use std::fmt::Write;
use std::time::Duration;

const FONT: &str = "Segoe UI Semibold";

/// A line of text and when it is said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caption {
    pub from: Duration,
    pub to: Duration,
    pub text: String,
}

/// How wide text is, which only the system knows.
pub trait Letters {
    fn font(&self) -> &str {
        FONT
    }

    /// In pixels, for a font of this many pixels.
    fn width(&mut self, text: &str, size: f32) -> f32;

    /// The height of a line of the font, for one of a single pixel. This is what the usual font has.
    fn line(&mut self) -> f32 {
        2724.0 / 2048.0
    }
}

/// Measures large, because the answers are whole pixels.
pub struct LettersOf<'a>(pub &'a mut dyn Fonts);

impl Letters for LettersOf<'_> {
    fn width(&mut self, text: &str, size: f32) -> f32 {
        let style = Style { family: Some(FONT.into()), ..Style::plain(200.0) };
        self.0.measure(text, &style).0 as f32 * size / 200.0
    }
}

/// Shifted by cuts and speed, without those that are gone.
pub fn for_result(captions: &[Caption], timeline: &Timeline) -> Vec<Caption> {
    captions
        .iter()
        .map(|c| Caption { from: timeline.to_result(c.from), to: timeline.to_result(c.to), text: c.text.trim().to_owned() })
        .filter(|c| !c.text.is_empty() && c.to.saturating_sub(c.from) >= Duration::from_millis(120))
        .collect()
}

pub fn to_srt(captions: &[Caption]) -> String {
    let time = |time: Duration| {
        let seconds = time.as_secs();
        format!("{:02}:{:02}:{:02},{:03}", seconds / 3600 % 24, seconds / 60 % 60, seconds % 60, time.subsec_millis())
    };
    (1..).zip(captions).map(|(i, c)| format!("{i}\n{} --> {}\n{}\n\n", time(c.from), time(c.to), c.text)).collect()
}

/// White text on a dark rounded box near the bottom, sized for the video.
pub fn to_ass(captions: &[Caption], video: Size, letters: &mut dyn Letters) -> String {
    // In units of the script, so the video may still be scaled afterwards.
    let size = font_size(video);
    // In these scripts a size is the height of the whole line of the font, not of the letters.
    let script_size = number(size * letters.line());
    let mut text = format!(
        "[Script Info]
ScriptType: v4.00+
PlayResX: {}
PlayResY: {}
WrapStyle: 2
ScaledBorderAndShadow: yes

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Box,Arial,20,&H38100F0F,&H0,&H0,&H0,0,0,0,0,100,100,0,0,1,0,0,7,0,0,0,1
Style: Text,{},{script_size},&H00FFFFFF,&H0,&H0,&H0,0,0,0,0,100,100,0,0,1,0,0,5,0,0,0,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
",
        video.w,
        video.h,
        letters.font()
    );
    let time = |time: Duration| {
        let seconds = time.as_secs();
        format!("{}:{:02}:{:02}.{:02}", seconds / 3600 % 24, seconds / 60 % 60, seconds % 60, time.subsec_millis() / 10)
    };
    for caption in captions {
        let layout = arrange(&caption.text, video, letters);
        let when = format!("{},{}", time(caption.from), time(caption.to));
        let _ = writeln!(text, "Dialogue: 0,{when},Box,,0,0,0,,{{\\an7\\pos(0,0)\\p1}}{}", rounded_box(&layout, size * 0.35));
        for (i, line) in layout.lines.iter().enumerate() {
            let (x, y) = (number(layout.x + layout.w / 2.0), number(layout.middle(i)));
            let _ = writeln!(text, "Dialogue: 1,{when},Text,,0,0,0,,{{\\an5\\pos({x},{y})}}{}", escape(line));
        }
    }
    text
}

/// How a caption is laid out on a picture. The preview uses the same.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub lines: Vec<String>,
    /// The box around it.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub font_size: f32,
    pub line_height: f32,
    pub padding: f32,
}

impl Layout {
    pub fn middle(&self, line: usize) -> f32 {
        self.y + self.padding + self.line_height * (line as f32 + 0.5)
    }
}

pub fn arrange(text: &str, video: Size, letters: &mut dyn Letters) -> Layout {
    let size = font_size(video);
    let (vw, vh) = (video.w as f32, video.h as f32);
    let (line_height, room) = (size * 1.3, vw * 0.86 - size * 1.4);
    let (mut lines, mut current) = (Vec::new(), String::new());
    for (word, space) in words(text) {
        let longer = if current.is_empty() { word.clone() } else { format!("{current}{space}{word}") };
        if !current.is_empty() && letters.width(&longer, size) > room {
            lines.push(std::mem::replace(&mut current, word));
        } else {
            current = longer;
        }
    }
    lines.push(current);
    let widest = lines.iter().map(|line| letters.width(line, size)).fold(0.0, f32::max);
    let padding = size * 0.32;
    let (w, h) = ((widest + size * 1.2).min(vw), lines.len() as f32 * line_height + padding * 2.0);
    Layout { lines, x: (vw - w) / 2.0, y: vh - h - vh * 0.055, w, h, font_size: size, line_height, padding }
}

/// Each with what belongs between it and the one before. Languages without spaces can break anywhere.
fn words(text: &str) -> Vec<(String, &'static str)> {
    let mut all = Vec::new();
    for word in text.split([' ', '\r', '\n', '\t']).filter(|word| !word.is_empty()) {
        if word.encode_utf16().count() <= 20 {
            all.push((word.to_owned(), " "));
            continue;
        }
        let mut space = " ";
        for letter in word.chars() {
            match all.last_mut() {
                // Marks and joined signs stay with the letter they belong to.
                Some((before, _)) if space.is_empty() && (joins(letter) || before.ends_with('\u{200D}')) => before.push(letter),
                _ => all.push((letter.to_string(), std::mem::take(&mut space))),
            }
        }
    }
    all
}

fn joins(letter: char) -> bool {
    matches!(u32::from(letter), 0x300..=0x36F | 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E | 0x200D | 0x20D0..=0x20FF
        | 0x3099..=0x309A | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F | 0x1F3FB..=0x1F3FF)
}

fn font_size(video: Size) -> f32 {
    (video.h as f32 * 0.05).min(video.w as f32 * 0.042).clamp(12.0, 96.0)
}

fn rounded_box(layout: &Layout, radius: f32) -> String {
    let radius = radius.min(layout.w.min(layout.h) / 2.0);
    let k = radius * 0.4477;
    let (left, top, right, bottom) = (layout.x, layout.y, layout.x + layout.w, layout.y + layout.h);
    let p = |x: f32, y: f32| format!("{} {}", number(x), number(y));
    format!(
        "m {} l {} b {} {} {} l {} b {} {} {} l {} b {} {} {} l {} b {} {} {}",
        p(left + radius, top),
        p(right - radius, top),
        p(right - k, top), p(right, top + k), p(right, top + radius),
        p(right, bottom - radius),
        p(right, bottom - k), p(right - k, bottom), p(right - radius, bottom),
        p(left + radius, bottom),
        p(left + k, bottom), p(left, bottom - k), p(left, bottom - radius),
        p(left, top + radius),
        p(left, top + k), p(left + k, top), p(left + radius, top),
    )
}

/// Braces start commands and backslashes line breaks, so they become look-alikes.
fn escape(text: &str) -> String {
    text.replace('\\', "⧵").replace('{', "❴").replace('}', "❵")
}

fn number(value: f32) -> String {
    crate::ffmpeg::number(f64::from(value), 2)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use oddsnap_core::text::Boxes;

    fn caption(from: f64, to: f64, text: &str) -> Caption {
        Caption { from: Duration::from_secs_f64(from), to: Duration::from_secs_f64(to), text: text.into() }
    }

    #[test]
    fn they_follow_the_cuts() {
        let s = Duration::from_secs;
        let timeline = Timeline::whole(s(20)).split_at(s(5)).split_at(s(15)).with_removed(1, true);
        let captions = [caption(1.0, 3.0, "one"), caption(6.0, 8.0, "gone"), caption(16.0, 18.0, " two "), caption(18.0, 19.0, "  ")];
        let result = for_result(&captions, &timeline);
        assert_eq!(result, [caption(1.0, 3.0, "one"), caption(6.0, 8.0, "two")]);
        assert_eq!(to_srt(&result), "1\n00:00:01,000 --> 00:00:03,000\none\n\n2\n00:00:06,000 --> 00:00:08,000\ntwo\n\n");
    }

    #[test]
    fn they_stay_inside_the_video() {
        for (text, w, h) in [
            ("A caption that is far too long to fit on one line of a small video, so it has to wrap", 640, 360),
            ("これはとても長い日本語の字幕で、空白がないので、どこでも改行できる必要があります。", 480, 852),
            ("Hi", 3840, 2160),
        ] {
            let layout = arrange(text, Size::new(w, h), &mut LettersOf(&mut Boxes));
            assert!(layout.x >= 0.0 && layout.x + layout.w <= w as f32 + 0.1 && layout.y > 0.0 && layout.y + layout.h < h as f32);
            assert_eq!(layout.lines.concat().replace(' ', ""), text.replace(' ', ""));
            assert_eq!(layout.lines.len() > 1, text != "Hi");
        }
    }

    #[test]
    fn text_cannot_run_commands() {
        let ass = to_ass(&[caption(0.0, 3661.239, r"{\b1}bold\N")], Size::new(640, 360), &mut LettersOf(&mut Boxes));
        assert!(!ass.contains(r"{\b1}") && ass.contains("❴⧵b1❵bold⧵N"));
        assert!(ass.contains("PlayResX: 640\n") && ass.contains("Style: Text,Segoe UI Semibold,23.94,"), "{ass}");
        assert!(ass.contains("Dialogue: 1,0:00:00.00,1:01:01.23,Text"), "{ass}");
    }
}
