//! The box for the file name pattern: its tags go in and out as a whole, and an example of the name is under it. Places
//! in the text are counted in UTF-16, like the text boxes of Windows do.

use crate::content::FILE_NAME_TAGS;
use oddsnap_core::file_name::{format, Facts, Time};
use oddsnap_languages::{Arg, Texts};
use std::ops::Range;

/// What is under the box.
pub fn name_example(template: &str, texts: &Texts) -> String {
    let time = Time { year: 2026, month: 4, day: 5, hour: 14, minute: 30, second: 52, millisecond: 627 };
    let name = format(template, &Facts { time, random: "a3f1", width: 1920, height: 1080, process: "game" });
    texts.format("Preview: {0}.png", &[Arg::Text(&name)])
}

/// Puts the tag in the place of what is selected. Gives the new text and where the cursor is then.
pub fn put_tag(text: &str, selected: Range<usize>, tag: &str) -> (String, usize) {
    let mut text: Vec<u16> = text.encode_utf16().collect();
    let start = selected.start.min(text.len());
    let end = selected.end.clamp(start, text.len());
    let before = start.checked_sub(1).and_then(|at| char::from_u32(text[at].into()).or(Some('x')));
    let needs_line = before.is_some_and(|c| !c.is_whitespace() && !matches!(c, '_' | '-' | '.' | '('));
    let new: Vec<u16> = if needs_line { "-" } else { "" }.encode_utf16().chain(tag.encode_utf16()).collect();
    let cursor = start + new.len();
    text.splice(start..end, new);
    (String::from_utf16_lossy(&text), cursor)
}

/// Without the tag that ends at the cursor, or that starts there. None when there is no tag.
pub fn without_tag(text: &str, cursor: usize, is_before: bool) -> Option<(String, usize)> {
    let mut text: Vec<u16> = text.encode_utf16().collect();
    let place = FILE_NAME_TAGS.iter().find_map(|(tag, _)| {
        let start = if is_before { cursor.checked_sub(tag.len())? } else { cursor };
        let place = start..start + tag.len();
        String::from_utf16_lossy(text.get(place.clone())?).eq_ignore_ascii_case(tag).then_some(place)
    })?;
    let start = place.start;
    text.drain(place);
    Some((String::from_utf16_lossy(&text), start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_gets_a_line_before_it_when_it_needs_one() {
        assert_eq!(put_tag("", 0..0, "{w}"), ("{w}".into(), 3));
        assert_eq!(put_tag("{w}", 3..3, "{h}"), ("{w}-{h}".into(), 7));
        assert_eq!(put_tag("a_bc", 2..4, "{h}"), ("a_{h}".into(), 5));
        assert_eq!(put_tag("\u{1f600}", 2..2, "{h}"), ("\u{1f600}-{h}".into(), 6));
        assert_eq!(put_tag("a (", 9..12, "{h}"), ("a ({h}".into(), 6));
    }

    #[test]
    fn a_tag_goes_as_a_whole() {
        assert_eq!(without_tag("a-{Year}-b", 8, true), Some(("a--b".into(), 2)));
        assert_eq!(without_tag("a-{year}-b", 2, false), Some(("a--b".into(), 2)));
        assert_eq!(without_tag("a-{year}-b", 7, true), None);
        assert_eq!(without_tag("a", 0, true), None);
    }

    #[test]
    fn the_example_is_the_one_of_the_c_sharp_app() {
        let texts = Texts::new("en", "en");
        assert_eq!(name_example("{datetime}_{process}_{w}x{h}_{rand}", &texts), "Preview: 20260405_143052_game_1920x1080_a3f1.png");
        assert_eq!(name_example(" ", &texts), "Preview: 2026-04-05-14-30-52-a3f1.png");
    }
}
