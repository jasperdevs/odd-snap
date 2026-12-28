//! One line of text that is typed: on the picture, or to search for something. It has the keys of a text box in Windows.

use crate::keys;
use oddsnap_drawing::Modifiers;
use std::ops::Range;

/// Places are counted in characters.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    text: Vec<char>,
    caret: usize,
    /// Where the selection began. The same as the caret when nothing is selected.
    anchor: usize,
    /// Letters that are still being put together, for languages that need several keys for one, and the caret in them.
    composing: Option<(Vec<char>, usize)>,
}

/// What a key did.
#[derive(Clone, Debug, PartialEq)]
pub enum Did {
    Nothing,
    Moved,
    Changed,
    Copied(String),
    Cut(String),
    /// Wants the text of the clipboard. It goes to `insert`.
    Paste,
}

/// Belongs to the letter before it, so the caret never stops in front of it.
pub(crate) fn joins(c: char) -> bool {
    matches!(c,
        '\u{300}'..='\u{36F}' | '\u{591}'..='\u{5BD}' | '\u{5BF}'..='\u{5C7}' | '\u{64B}'..='\u{65F}' | '\u{200D}' | '\u{20D0}'..='\u{20F0}'
        | '\u{FE00}'..='\u{FE0F}' | '\u{1F3FB}'..='\u{1F3FF}' | '\u{E0020}'..='\u{E007F}')
}

impl Line {
    /// The caret starts at the end.
    pub fn new(text: &str) -> Self {
        let text: Vec<char> = text.chars().collect();
        Self { caret: text.len(), anchor: text.len(), text, composing: None }
    }

    pub fn text(&self) -> String {
        self.text.iter().collect()
    }

    /// Lets go of what is too much, at the end.
    pub fn limit(&mut self, most: usize) {
        self.text.truncate(most);
        (self.caret, self.anchor) = (self.caret.min(most), self.anchor.min(most));
    }

    /// With what is still being put together.
    pub fn shown(&self) -> String {
        let (before, after) = self.text.split_at(self.caret);
        let new = self.composing.iter().flat_map(|(new, _)| new);
        before.iter().chain(new).chain(after).collect()
    }

    /// In the text that is shown.
    pub fn caret(&self) -> usize {
        self.caret + self.composing.as_ref().map_or(0, |(_, at)| *at)
    }

    /// In the text that is shown.
    pub fn composed(&self) -> Range<usize> {
        self.caret..self.caret + self.composing.as_ref().map_or(0, |(new, _)| new.len())
    }

    pub fn selection(&self) -> Range<usize> {
        if self.composing.is_some() {
            return self.caret..self.caret;
        }
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    /// In place of what is selected.
    pub fn insert(&mut self, text: &str) {
        self.composing = None;
        let selection = self.selection();
        // One line only, also when several are pasted.
        let new: Vec<char> = text.lines().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).collect();
        self.caret = selection.start + new.len();
        self.anchor = self.caret;
        self.text.splice(selection, new);
    }

    /// `caret` is counted in characters of the new letters. Empty ends it.
    pub fn compose(&mut self, text: &str, caret: usize) {
        self.composing = None;
        let new: Vec<char> = text.chars().filter(|c| !c.is_control()).collect();
        if new.is_empty() {
            return;
        }
        if !self.selection().is_empty() {
            self.insert("");
        }
        let caret = caret.min(new.len());
        self.composing = Some((new, caret));
    }

    /// Keeps the letters that were being put together.
    pub fn finish_composing(&mut self) {
        if let Some((new, _)) = self.composing.take() {
            self.insert(&new.into_iter().collect::<String>());
        }
    }

    pub fn place(&mut self, at: usize, extends: bool) {
        self.finish_composing();
        self.caret = at.min(self.text.len());
        if !extends {
            self.anchor = self.caret;
        }
    }

    pub fn select_all(&mut self) {
        self.finish_composing();
        (self.anchor, self.caret) = (0, self.text.len());
    }

    pub fn select_word(&mut self, at: usize) {
        self.finish_composing();
        let at = at.min(self.text.len());
        self.anchor = self.text[..at].iter().rposition(|c| c.is_whitespace()).map_or(0, |space| space + 1);
        self.caret = self.text[at..].iter().position(|c| c.is_whitespace()).map_or(self.text.len(), |space| at + space);
    }

    fn before(&self, whole_word: bool) -> usize {
        let mut at = self.caret;
        if whole_word {
            while at > 0 && self.text[at - 1].is_whitespace() {
                at -= 1;
            }
            while at > 0 && !self.text[at - 1].is_whitespace() {
                at -= 1;
            }
            return at;
        }
        at = at.saturating_sub(1);
        while at > 0 && (joins(self.text[at]) || self.text[at - 1] == '\u{200D}') {
            at -= 1;
        }
        at
    }

    fn after(&self, whole_word: bool) -> usize {
        let (mut at, end) = (self.caret, self.text.len());
        if whole_word {
            while at < end && !self.text[at].is_whitespace() {
                at += 1;
            }
            while at < end && self.text[at].is_whitespace() {
                at += 1;
            }
            return at;
        }
        at = (at + 1).min(end);
        while at < end && (joins(self.text[at]) || self.text[at - 1] == '\u{200D}') {
            at += 1;
        }
        at
    }

    fn go(&mut self, to: usize, extends: bool) -> Did {
        self.place(to, extends);
        Did::Moved
    }

    fn remove(&mut self, to: usize) -> Did {
        if self.selection().is_empty() {
            self.anchor = to;
        }
        if self.selection().is_empty() {
            return Did::Nothing;
        }
        self.insert("");
        Did::Changed
    }

    fn selected_text(&self) -> String {
        self.text[self.selection()].iter().collect()
    }

    pub fn key(&mut self, code: u32, held: Modifiers) -> Did {
        // The system has all keys while letters are put together.
        if self.composing.is_some() || held.alt {
            return Did::Nothing;
        }
        let selection = self.selection();
        match code {
            // Without Shift, a selection ends on the side the arrow points to.
            keys::LEFT if !held.shift && !held.ctrl && !selection.is_empty() => self.go(selection.start, false),
            keys::RIGHT if !held.shift && !held.ctrl && !selection.is_empty() => self.go(selection.end, false),
            keys::LEFT => self.go(self.before(held.ctrl), held.shift),
            keys::RIGHT => self.go(self.after(held.ctrl), held.shift),
            keys::HOME => self.go(0, held.shift),
            keys::END => self.go(self.text.len(), held.shift),
            keys::BACKSPACE => self.remove(self.before(held.ctrl)),
            keys::DELETE if held.shift => self.cut(),
            keys::DELETE => self.remove(self.after(held.ctrl)),
            keys::INSERT if held.shift => Did::Paste,
            keys::INSERT if held.ctrl => self.copy(),
            keys::A if held.ctrl => {
                self.select_all();
                Did::Moved
            }
            keys::C if held.ctrl => self.copy(),
            keys::X if held.ctrl => self.cut(),
            keys::V if held.ctrl => Did::Paste,
            _ => Did::Nothing,
        }
    }

    fn copy(&self) -> Did {
        if self.selection().is_empty() { Did::Nothing } else { Did::Copied(self.selected_text()) }
    }

    fn cut(&mut self) -> Did {
        if self.selection().is_empty() {
            return Did::Nothing;
        }
        let text = self.selected_text();
        self.insert("");
        Did::Cut(text)
    }
}

/// The place between letters that is closest. Works in both directions of writing.
pub fn closest(carets: &[i32], x: i32) -> usize {
    (0..carets.len()).min_by_key(|i| carets[*i].abs_diff(x)).unwrap_or(0)
}

/// From where to where a selection reaches. Text in two directions can need several parts.
pub fn parts(edges: &[(i32, i32)], selection: Range<usize>) -> Vec<(i32, i32)> {
    let mut parts: Vec<(i32, i32)> = Vec::new();
    for (a, b) in edges.iter().skip(selection.start).take(selection.len()) {
        let (left, right) = (*a.min(b), *a.max(b));
        match parts.last_mut() {
            Some(last) if last.0 <= right && left <= last.1 => *last = (last.0.min(left), last.1.max(right)),
            _ => parts.push((left, right)),
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Modifiers = Modifiers { shift: false, ctrl: false, alt: false };
    const SHIFT: Modifiers = Modifiers { shift: true, ..NONE };
    const CTRL: Modifiers = Modifiers { ctrl: true, ..NONE };

    #[test]
    fn typing_replaces_what_is_selected() {
        let mut line = Line::new("one two three");
        assert_eq!(line.key(keys::LEFT, CTRL), Did::Moved);
        assert_eq!(line.caret(), 8);
        line.key(keys::LEFT, Modifiers { shift: true, ..CTRL });
        assert_eq!(line.key(keys::C, CTRL), Did::Copied("two ".into()));
        line.insert("2\r\n");
        assert_eq!(line.text(), "one 2three");
        line.select_word(1);
        assert_eq!(line.selection(), 0..3);
        assert_eq!(line.key(keys::X, CTRL), Did::Cut("one".into()));
        assert_eq!(line.key(keys::DELETE, CTRL), Did::Changed);
        assert_eq!(line.text(), "2three");
        line.insert("a\nb");
        assert_eq!(line.text(), "a b2three");
        assert_eq!(line.key(keys::V, CTRL), Did::Paste);
        line.select_all();
        assert_eq!(line.key(keys::RIGHT, NONE), Did::Moved);
        assert_eq!((line.caret(), line.selection().is_empty()), (9, true));
        line.key(keys::HOME, SHIFT);
        assert_eq!(line.key(keys::BACKSPACE, NONE), Did::Changed);
        assert_eq!((line.text().as_str(), line.key(keys::BACKSPACE, NONE)), ("", Did::Nothing));
    }

    #[test]
    fn letters_can_be_put_together() {
        let mut line = Line::new("ab");
        line.key(keys::LEFT, NONE);
        line.compose("ni", 2);
        assert_eq!((line.shown().as_str(), line.text().as_str(), line.caret(), line.composed()), ("anib", "ab", 3, 1..3));
        assert_eq!(line.key(keys::BACKSPACE, NONE), Did::Nothing);
        line.insert("你");
        assert_eq!((line.shown().as_str(), line.caret()), ("a你b", 2));
        line.compose("x", 1);
        line.compose("", 0);
        assert_eq!(line.shown(), "a你b");
        line.compose("好", 1);
        line.place(0, false);
        assert_eq!(line.text(), "a你好b");
    }

    #[test]
    fn a_letter_made_of_several_is_one() {
        let family = "👨\u{200D}👩\u{200D}👧";
        for text in ["e\u{301}", "👍🏽", family, "שָׁ"] {
            let mut line = Line::new(&format!("a{text}"));
            line.key(keys::LEFT, NONE);
            assert_eq!(line.caret(), 1, "{text}");
            line.key(keys::RIGHT, NONE);
            line.key(keys::BACKSPACE, NONE);
            assert_eq!(line.text(), "a", "{text}");
        }
    }

    #[test]
    fn clicks_and_selections_work_from_the_right_too() {
        let hebrew = [30, 20, 10, 0];
        assert_eq!((closest(&hebrew, 40), closest(&hebrew, 18), closest(&hebrew, -5)), (0, 1, 3));
        assert_eq!(parts(&[(30, 20), (20, 10), (10, 0)], 0..2), [(10, 30)]);
        // Two letters from the left, then three from the right.
        let mixed = [(0, 10), (10, 20), (50, 40), (40, 30), (30, 20)];
        assert_eq!(parts(&mixed, 0..2), [(0, 20)]);
        assert_eq!(parts(&mixed, 1..3), [(10, 20), (40, 50)]);
        assert_eq!(parts(&mixed, 0..0), []);
    }
}
