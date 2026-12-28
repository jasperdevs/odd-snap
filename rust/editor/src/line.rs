//! Text that is typed: on the picture, in a caption, or to search for something. It has the keys of a text box on each
//! system. The one who has it says how its letters are placed.

use crate::keys;
use crate::menu::{Entry, Menu};
use oddsnap_core::geometry::Point;
use oddsnap_core::key_names::Style;
use oddsnap_drawing::Modifiers;
use std::fmt;
use std::ops::Range;

/// As many as a text box of Windows takes.
const MOST: usize = 32767;
const UNDO: &str = "text-undo";
const CUT: &str = "text-cut";
const COPY: &str = "text-copy";
const PASTE: &str = "text-paste";
const SELECT_ALL: &str = "text-select-all";

/// Places are counted in characters.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    text: Vec<char>,
    caret: usize,
    /// Where the selection began. The same as the caret when nothing is selected.
    anchor: usize,
    /// Letters that are still being put together, for languages that need several keys for one, and the caret in them.
    composing: Option<(Vec<char>, usize)>,
    /// What is typed beyond this is not taken.
    most: usize,
    history: History,
}

#[derive(Clone, Default, PartialEq)]
struct History {
    past: Vec<State>,
    future: Vec<State>,
    /// Letters that are typed after each other are one step.
    is_typing: bool,
}

#[derive(Clone, PartialEq)]
struct State {
    text: Vec<char>,
    caret: usize,
    anchor: usize,
}

/// It changes nothing that is seen, and the rest of a line is compared by how it is written.
impl fmt::Debug for History {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        to.write_str("..")
    }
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

/// The row that the caret is in. A long text can have several.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub start: usize,
    /// The last place for the caret in it.
    pub end: usize,
    /// The next letter is on the left, as in Arabic and Hebrew.
    pub reads_left: bool,
}

/// Belongs to the letter before it, so the caret never stops in front of it.
pub(crate) fn joins(c: char) -> bool {
    matches!(c,
        '\u{300}'..='\u{36F}' | '\u{591}'..='\u{5BD}' | '\u{5BF}'..='\u{5C7}' | '\u{64B}'..='\u{65F}' | '\u{200D}' | '\u{20D0}'..='\u{20F0}'
        | '\u{FE00}'..='\u{FE0F}' | '\u{1F3FB}'..='\u{1F3FF}' | '\u{E0020}'..='\u{E007F}')
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Space,
    Letter,
    Sign,
}

impl Default for Line {
    fn default() -> Self {
        Self::new("")
    }
}

impl Line {
    /// The caret starts at the end.
    pub fn new(text: &str) -> Self {
        Self::limited(text, MOST)
    }

    pub fn limited(text: &str, most: usize) -> Self {
        let text: Vec<char> = text.chars().collect();
        Self { caret: text.len(), anchor: text.len(), text, composing: None, most, history: History::default() }
    }

    pub fn text(&self) -> String {
        self.text.iter().collect()
    }

    /// Another text from the app itself. That cannot be undone.
    pub fn set(&mut self, text: &str) {
        if self.composing.is_some() || self.text() != text {
            *self = Self::limited(text, self.most);
        }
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

    /// All of it as one row. `edges` are those of the text that is shown, and `reads_left` is for one without letters.
    pub fn row(&self, edges: &[(i32, i32)], reads_left: bool) -> Row {
        Row { start: 0, end: self.text.len(), reads_left: reads_left_at(edges, self.caret(), reads_left) }
    }

    // Changing it

    /// In place of what is selected. What is too much is not taken, so nothing at the end is lost.
    pub fn insert(&mut self, text: &str) {
        let is_typed = self.composing.take().is_some() || text.chars().filter(|c| !joins(*c)).count() == 1;
        // One line only, also when several are pasted.
        let new: Vec<char> = text.lines().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).collect();
        self.replace(new, is_typed);
    }

    fn replace(&mut self, mut new: Vec<char>, is_typed: bool) {
        let selection = self.selection();
        new.truncate((self.most + selection.len()).saturating_sub(self.text.len()));
        if new.is_empty() && selection.is_empty() {
            return;
        }
        // Other systems undo word by word. Windows undoes all that was typed in one go.
        let goes_on = is_typed && (keys::here() == Style::Windows || new != [' ']);
        self.remember(goes_on);
        self.caret = selection.start + new.len();
        self.anchor = self.caret;
        self.text.splice(selection, new);
    }

    fn state(&self) -> State {
        State { text: self.text.clone(), caret: self.caret, anchor: self.anchor }
    }

    fn remember(&mut self, is_typing: bool) {
        if !(is_typing && self.history.is_typing) {
            let state = self.state();
            self.history.past.push(state);
        }
        self.history.future.clear();
        self.history.is_typing = is_typing;
    }

    /// What is typed next is another step to undo.
    pub fn start_step(&mut self) {
        self.history.is_typing = false;
    }

    pub fn can_travel(&self, forward: bool) -> bool {
        !if forward { &self.history.future } else { &self.history.past }.is_empty()
    }

    fn travel(&mut self, forward: bool) -> Did {
        let now = self.state();
        let History { past, future, is_typing } = &mut self.history;
        *is_typing = false;
        let (from, to) = if forward { (future, past) } else { (past, future) };
        // The key is used all the same.
        let Some(state) = from.pop() else { return Did::Moved };
        to.push(now);
        (self.text, self.caret, self.anchor) = (state.text, state.caret, state.anchor);
        Did::Changed
    }

    /// `caret` is counted in characters of the new letters. Empty ends it.
    pub fn compose(&mut self, text: &str, caret: usize) {
        self.composing = None;
        let new: Vec<char> = text.chars().filter(|c| !c.is_control()).collect();
        if new.is_empty() {
            return;
        }
        // One step with the letters that come in its place.
        self.replace(Vec::new(), true);
        let caret = caret.min(new.len());
        self.composing = Some((new, caret));
    }

    /// Keeps the letters that were being put together.
    pub fn finish_composing(&mut self) {
        if let Some((new, _)) = self.composing.take() {
            self.replace(new, true);
        }
    }

    // The caret

    pub fn place(&mut self, at: usize, extends: bool) {
        self.finish_composing();
        self.start_step();
        let mut at = at.min(self.text.len());
        while self.is_inside_letter(at) {
            at += 1;
        }
        self.caret = at;
        if !extends {
            self.anchor = self.caret;
        }
    }

    fn select(&mut self, from: usize, to: usize) {
        self.place(from, false);
        self.place(to, true);
    }

    pub fn select_all(&mut self) {
        self.finish_composing();
        self.select(0, self.text.len());
    }

    pub fn select_word(&mut self, at: usize) {
        self.finish_composing();
        let mut at = at.min(self.text.len());
        // The place after a word still belongs to it.
        if at > 0 && self.text.get(at).is_none_or(|_| self.sort(at) == Sort::Space) {
            at -= 1;
        }
        if at == self.text.len() {
            return;
        }
        let sort = self.sort(at);
        let start = (0..at).rev().take_while(|i| self.sort(*i) == sort).last().unwrap_or(at);
        let end = (at..self.text.len()).find(|i| self.sort(*i) != sort).unwrap_or(self.text.len());
        self.select(start, end);
    }

    /// The same for text on a picture, where only spaces end a word.
    pub fn select_between_spaces(&mut self, at: usize) {
        self.finish_composing();
        let at = at.min(self.text.len());
        let start = self.text[..at].iter().rposition(|c| c.is_whitespace()).map_or(0, |space| space + 1);
        let end = self.text[at..].iter().position(|c| c.is_whitespace()).map_or(self.text.len(), |space| at + space);
        self.select(start, end);
    }

    fn is_inside_letter(&self, at: usize) -> bool {
        at > 0 && at < self.text.len() && (joins(self.text[at]) || self.text[at - 1] == '\u{200D}')
    }

    fn sort(&self, at: usize) -> Sort {
        let at = (0..=at).rev().find(|i| !self.is_inside_letter(*i)).unwrap_or(at);
        match self.text[at] {
            c if c.is_whitespace() => Sort::Space,
            c if c.is_alphanumeric() || c == '_' => Sort::Letter,
            _ => Sort::Sign,
        }
    }

    fn before(&self, whole_word: bool) -> usize {
        let mut at = self.caret;
        if whole_word {
            while at > 0 && self.sort(at - 1) == Sort::Space {
                at -= 1;
            }
            let sort = at.checked_sub(1).map(|last| self.sort(last));
            while at > 0 && Some(self.sort(at - 1)) == sort {
                at -= 1;
            }
            return at;
        }
        at = at.saturating_sub(1);
        while self.is_inside_letter(at) {
            at -= 1;
        }
        at
    }

    fn after(&self, whole_word: bool) -> usize {
        let (mut at, end) = (self.caret, self.text.len());
        if whole_word {
            let spaces = |mut at: usize| {
                while at < end && self.sort(at) == Sort::Space {
                    at += 1;
                }
                at
            };
            // On a Mac it stops after the word, elsewhere in front of the next one.
            let is_mac = keys::here() == Style::Mac;
            if is_mac {
                at = spaces(at);
            }
            if at < end && self.sort(at) != Sort::Space {
                let sort = self.sort(at);
                while at < end && self.sort(at) == sort {
                    at += 1;
                }
            }
            return if is_mac { at } else { spaces(at) };
        }
        at = (at + 1).min(end);
        while self.is_inside_letter(at) {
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
        // Undo puts the caret back where it was.
        self.replace(Vec::new(), false);
        Did::Changed
    }

    fn selected_text(&self) -> String {
        self.text[self.selection()].iter().collect()
    }

    // Keys and the menu

    /// Ctrl is Command on a Mac.
    pub fn key(&mut self, code: u32, held: Modifiers, row: Row) -> Did {
        let is_mac = keys::here() == Style::Mac;
        // The system has all keys while letters are put together.
        if self.composing.is_some() || held.alt && !is_mac {
            return Did::Nothing;
        }
        if let Some(forward) = keys::travels(code, held) {
            return self.travel(forward);
        }
        if held.ctrl && !held.alt {
            match code {
                keys::A => {
                    self.select_all();
                    return Did::Moved;
                }
                keys::C | keys::INSERT => return self.copy(),
                keys::X => return self.cut(),
                keys::V => return Did::Paste,
                _ => {}
            }
        }
        let (by_word, to_end) = if is_mac { (held.alt, held.ctrl) } else { (held.ctrl, false) };
        let code = match code {
            keys::LEFT if row.reads_left => keys::RIGHT,
            keys::RIGHT if row.reads_left => keys::LEFT,
            _ => code,
        };
        let (selection, end) = (self.selection(), self.text.len());
        // Without Shift, a selection ends on the side the arrow points to.
        let only_ends = !selection.is_empty() && !held.shift && !by_word && !to_end;
        match code {
            keys::LEFT if only_ends => self.go(selection.start, false),
            keys::RIGHT if only_ends => self.go(selection.end, false),
            keys::LEFT => self.go(if to_end { row.start } else { self.before(by_word) }, held.shift),
            keys::RIGHT => self.go(if to_end { row.end } else { self.after(by_word) }, held.shift),
            keys::UP if is_mac => self.go(0, held.shift),
            keys::DOWN if is_mac => self.go(end, held.shift),
            keys::HOME => self.go(if held.ctrl && !is_mac { 0 } else { row.start }, held.shift),
            keys::END => self.go(if held.ctrl && !is_mac { end } else { row.end }, held.shift),
            keys::BACKSPACE => self.remove(if to_end { row.start } else { self.before(by_word) }),
            keys::DELETE if held.shift && !is_mac => self.cut(),
            keys::DELETE => self.remove(self.after(by_word)),
            keys::INSERT if held.shift => Did::Paste,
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
        self.replace(Vec::new(), false);
        Did::Cut(text)
    }

    /// For the right button. What is selected stays when it is pressed in there.
    pub fn point_at(&mut self, at: usize) {
        self.finish_composing();
        let selection = self.selection();
        if at < selection.start || at > selection.end {
            self.place(at, false);
        }
    }

    pub fn menu(&self, at: Point, words: &dyn Fn(&str) -> String) -> Menu {
        let is_selected = !self.selection().is_empty();
        let entry = |id, label, shortcut, is_enabled, starts_group| Entry { is_enabled, starts_group, ..Entry::new(id, words(label), shortcut) };
        let entries = vec![
            entry(UNDO, "Undo", "Ctrl+Z", self.can_travel(false), false),
            entry(CUT, "Cut", "Ctrl+X", is_selected, true),
            entry(COPY, "Copy", "Ctrl+C", is_selected, false),
            // Only the caller knows what is in the clipboard.
            entry(PASTE, "Paste", "Ctrl+V", true, false),
            entry(SELECT_ALL, "Select all", "Ctrl+A", !self.text.is_empty(), true),
        ];
        Menu { at, is_above: false, entries }
    }

    /// None when it is from another menu.
    pub fn menu_chosen(&mut self, id: &str) -> Option<Did> {
        if !is_of_text(id) {
            return None;
        }
        self.finish_composing();
        Some(match id {
            UNDO => self.travel(false),
            CUT => self.cut(),
            COPY => self.copy(),
            PASTE => Did::Paste,
            _ => {
                self.select_all();
                Did::Moved
            }
        })
    }
}

/// Whether this was chosen from the menu of a text.
pub fn is_of_text(id: &str) -> bool {
    [UNDO, CUT, COPY, PASTE, SELECT_ALL].contains(&id)
}

/// The direction of the letter before the caret, or of the next one at the start.
pub fn reads_left_at(edges: &[(i32, i32)], caret: usize, otherwise: bool) -> bool {
    let (before, after) = edges.split_at(caret.min(edges.len()));
    // A mark on another letter can have no width.
    before.iter().rev().chain(after).find(|(from, to)| from != to).map_or(otherwise, |(from, to)| from > to)
}

/// Where the caret is before each letter and after the last one. It is beside the letter before it, which matters where
/// the direction changes.
pub fn carets(edges: &[(i32, i32)]) -> Vec<i32> {
    std::iter::once(edges.first().map_or(0, |first| first.0)).chain(edges.iter().map(|edge| edge.1)).collect()
}

/// The place between letters that a click means: on the closer side of the letter that is there.
pub fn closest(edges: &[(i32, i32)], x: i32) -> usize {
    let away = |(from, to): (i32, i32)| (from.min(to) - x).max(x - from.max(to)).max(0);
    let Some(at) = (0..edges.len()).min_by_key(|i| away(edges[*i])) else { return 0 };
    let (from, to) = edges[at];
    if x.abs_diff(to) < x.abs_diff(from) { at + 1 } else { at }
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
    const ALT: Modifiers = Modifiers { alt: true, ..NONE };

    /// With one row that is read from the left.
    fn press(line: &mut Line, code: u32, held: Modifiers) -> Did {
        let row = line.row(&[], false);
        line.key(code, held, row)
    }

    fn write(line: &mut Line, text: &str) {
        text.chars().for_each(|letter| line.insert(&letter.to_string()));
    }

    #[test]
    fn typing_replaces_what_is_selected() {
        let mut line = Line::new("one two three");
        assert_eq!(press(&mut line, keys::LEFT, CTRL), Did::Moved);
        assert_eq!(line.caret(), 8);
        press(&mut line, keys::LEFT, Modifiers { shift: true, ..CTRL });
        assert_eq!(press(&mut line, keys::C, CTRL), Did::Copied("two ".into()));
        line.insert("2\r\n");
        assert_eq!(line.text(), "one 2three");
        line.select_word(1);
        assert_eq!(line.selection(), 0..3);
        assert_eq!(press(&mut line, keys::X, CTRL), Did::Cut("one".into()));
        assert_eq!(press(&mut line, keys::DELETE, CTRL), Did::Changed);
        assert_eq!(line.text(), "2three");
        line.insert("a\nb");
        assert_eq!(line.text(), "a b2three");
        assert_eq!(press(&mut line, keys::V, CTRL), Did::Paste);
        line.select_all();
        assert_eq!(press(&mut line, keys::RIGHT, NONE), Did::Moved);
        assert_eq!((line.caret(), line.selection().is_empty()), (9, true));
        press(&mut line, keys::HOME, SHIFT);
        assert_eq!(press(&mut line, keys::BACKSPACE, NONE), Did::Changed);
        assert_eq!((line.text().as_str(), press(&mut line, keys::BACKSPACE, NONE)), ("", Did::Nothing));
    }

    #[test]
    fn letters_can_be_put_together() {
        let mut line = Line::new("ab");
        press(&mut line, keys::LEFT, NONE);
        line.compose("ni", 2);
        assert_eq!((line.shown().as_str(), line.text().as_str(), line.caret(), line.composed()), ("anib", "ab", 3, 1..3));
        assert_eq!(press(&mut line, keys::BACKSPACE, NONE), Did::Nothing);
        line.insert("你");
        assert_eq!((line.shown().as_str(), line.caret()), ("a你b", 2));
        line.compose("x", 1);
        line.compose("", 0);
        assert_eq!(line.shown(), "a你b");
        line.compose("好", 1);
        line.place(0, false);
        assert_eq!(line.text(), "a你好b");
        // What was selected and what came in its place are one step.
        line.select_all();
        line.compose("ni", 2);
        line.insert("你们");
        press(&mut line, keys::Z, CTRL);
        assert_eq!((line.text().as_str(), line.selection()), ("a你好b", 0..4));
    }

    #[test]
    fn a_letter_made_of_several_is_one() {
        let family = "👨\u{200D}👩\u{200D}👧";
        for text in ["e\u{301}", "👍🏽", family, "שָׁ"] {
            let mut line = Line::new(&format!("a{text}"));
            press(&mut line, keys::LEFT, NONE);
            assert_eq!(line.caret(), 1, "{text}");
            press(&mut line, keys::RIGHT, NONE);
            // A click cannot get in between either.
            line.place(2, false);
            press(&mut line, keys::BACKSPACE, NONE);
            assert_eq!(line.text(), "a", "{text}");
        }
    }

    #[test]
    fn typed_words_are_undone_and_done_again() {
        for (style, steps) in [(Style::Linux, &["one ", "one", "a"][..]), (Style::Mac, &["one ", "one", "a"]), (Style::Windows, &["a"])] {
            let _keys = keys::pretend(style);
            let mut line = Line::new("a");
            line.select_all();
            write(&mut line, "one two");
            for text in steps {
                assert_eq!(press(&mut line, keys::Z, CTRL), Did::Changed);
                assert_eq!(line.text(), *text, "{style:?}");
            }
            assert_eq!(line.selection(), 0..1);
            // Nothing is left, but nobody else gets the key.
            assert_eq!((line.can_travel(false), press(&mut line, keys::Z, CTRL)), (false, Did::Moved));
            for _ in steps {
                press(&mut line, keys::Z, Modifiers { shift: true, ..CTRL });
            }
            assert_eq!((line.text().as_str(), line.can_travel(true)), ("one two", false));
            press(&mut line, keys::Z, CTRL);
            let again = press(&mut line, keys::Y, CTRL);
            assert_eq!(again, if style == Style::Mac { Did::Nothing } else { Did::Changed });
        }
    }

    #[test]
    fn pasting_deleting_and_moving_are_steps_of_their_own() {
        let mut line = Line::limited("", 8);
        write(&mut line, "ab");
        line.insert("pasted");
        // Full, so this changes nothing and is no step.
        write(&mut line, "x");
        press(&mut line, keys::BACKSPACE, NONE);
        press(&mut line, keys::LEFT, NONE);
        write(&mut line, "c");
        assert_eq!(line.text(), "abpastce");
        let mut undone = Vec::new();
        while line.can_travel(false) {
            press(&mut line, keys::Z, CTRL);
            undone.push(line.text());
        }
        assert_eq!(undone, ["abpaste", "abpasted", "ab", ""]);
        press(&mut line, keys::Z, Modifiers { shift: true, ..CTRL });
        // Something new ends what could be done again.
        write(&mut line, "c");
        assert!(!line.can_travel(true));
        // The app put this in, not the user.
        line.set("abc");
        assert!(line.can_travel(false));
        line.set("other");
        assert!(!line.can_travel(false));
    }

    #[test]
    fn too_much_is_cut_from_what_is_new() {
        let mut line = Line::limited("12345", 6);
        line.place(1, false);
        line.insert("abc");
        assert_eq!((line.text().as_str(), line.caret()), ("1a2345", 2));
        line.select_all();
        line.insert("1234567");
        assert_eq!(line.text(), "123456");
    }

    #[test]
    fn a_mac_has_its_own_keys() {
        let _keys = keys::pretend(Style::Mac);
        let mut line = Line::new("one, two  three");
        let mut stops = |code: u32, held: Modifiers, count: usize| (0..count).map(|_| (press(&mut line, code, held), line.caret()).1).collect::<Vec<_>>();
        assert_eq!(stops(keys::LEFT, ALT, 5), [10, 5, 3, 0, 0]);
        assert_eq!(stops(keys::RIGHT, ALT, 5), [3, 4, 8, 15, 15]);
        assert_eq!((stops(keys::LEFT, CTRL, 1), stops(keys::RIGHT, CTRL, 1)), (vec![0], vec![15]));
        assert_eq!((stops(keys::UP, NONE, 1), stops(keys::DOWN, CTRL, 1)), (vec![0], vec![15]));
        press(&mut line, keys::BACKSPACE, ALT);
        assert_eq!(line.text(), "one, two  ");
        press(&mut line, keys::LEFT, Modifiers { shift: true, ..ALT });
        assert_eq!(line.selection(), 5..10);
        press(&mut line, keys::LEFT, NONE);
        press(&mut line, keys::BACKSPACE, CTRL);
        assert_eq!((line.text().as_str(), press(&mut line, keys::BACKSPACE, CTRL)), ("two  ", Did::Nothing));
        press(&mut line, keys::DELETE, ALT);
        assert_eq!(line.text(), "  ");
        // Option writes other letters, and Shift with Delete does not cut.
        assert_eq!((press(&mut line, keys::C, ALT), press(&mut line, keys::DELETE, SHIFT)), (Did::Nothing, Did::Changed));
    }

    #[test]
    fn a_long_text_has_rows() {
        let row = Row { start: 4, end: 7, reads_left: false };
        let at = |code, held| {
            let mut line = Line::new("one two three");
            line.place(6, false);
            line.key(code, held, row);
            (line.text().len(), line.caret())
        };
        let _keys = keys::pretend(Style::Mac);
        assert_eq!([at(keys::LEFT, CTRL), at(keys::RIGHT, CTRL), at(keys::HOME, CTRL), at(keys::BACKSPACE, CTRL)], [(13, 4), (13, 7), (13, 4), (11, 4)]);
        for style in [Style::Windows, Style::Linux] {
            let _keys = keys::pretend(style);
            assert_eq!([at(keys::HOME, NONE), at(keys::END, NONE), at(keys::HOME, CTRL), at(keys::END, CTRL)], [(13, 4), (13, 7), (13, 0), (13, 13)]);
            assert_eq!(at(keys::LEFT, ALT), (13, 6));
        }
    }

    #[test]
    fn a_double_click_selects_a_word() {
        let selected = |text: &str, at: usize| {
            let mut line = Line::new(text);
            line.select_word(at);
            line.selected_text()
        };
        assert_eq!([0, 3, 4, 6, 9].map(|at| selected("one, two", at)), ["one", ",", ",", "two", "two"]);
        assert_eq!((selected("one two", 3), selected("", 0), selected("cafe\u{301}s", 1)), ("one".into(), String::new(), "cafe\u{301}s".into()));
        let mut line = Line::new("don't go");
        line.select_between_spaces(1);
        assert_eq!(line.selected_text(), "don't");
    }

    #[test]
    fn the_menu_has_what_is_possible() {
        let mut line = Line::default();
        let enabled = |line: &Line| line.menu(Point::default(), &str::to_owned).entries.iter().filter(|entry| entry.is_enabled).map(|entry| entry.label.clone()).collect::<Vec<_>>();
        assert_eq!(enabled(&line), ["Paste"]);
        line.insert("words");
        assert_eq!(enabled(&line), ["Undo", "Paste", "Select all"]);
        assert_eq!(line.menu_chosen(SELECT_ALL), Some(Did::Moved));
        assert_eq!(enabled(&line), ["Undo", "Cut", "Copy", "Paste", "Select all"]);
        // Inside of the selection it stays.
        line.point_at(2);
        assert_eq!(line.menu_chosen(COPY), Some(Did::Copied("words".into())));
        assert_eq!(line.menu_chosen(CUT), Some(Did::Cut("words".into())));
        assert_eq!((line.menu_chosen(UNDO), line.text().as_str()), (Some(Did::Changed), "words"));
        assert_eq!((line.menu_chosen(PASTE), line.menu_chosen("copy")), (Some(Did::Paste), None));
        line.place(1, false);
        line.point_at(3);
        assert_eq!((line.caret(), line.selection()), (3, 3..3));
    }

    #[test]
    fn clicks_and_selections_work_from_the_right_too() {
        let hebrew = [(30, 20), (20, 10), (10, 0)];
        assert_eq!((closest(&hebrew, 40), closest(&hebrew, 18), closest(&hebrew, -5), closest(&[], 5)), (0, 1, 3, 0));
        assert_eq!((carets(&hebrew), carets(&[])), (vec![30, 20, 10, 0], vec![0]));
        assert_eq!(parts(&hebrew, 0..2), [(10, 30)]);
        // Two letters from the left, then three from the right.
        let mixed = [(0, 10), (10, 20), (50, 40), (40, 30), (30, 20)];
        assert_eq!([2, 12, 19, 22, 38, 48, 60].map(|x| closest(&mixed, x)), [0, 1, 2, 5, 3, 2, 2]);
        assert_eq!(parts(&mixed, 0..2), [(0, 20)]);
        assert_eq!(parts(&mixed, 1..3), [(10, 20), (40, 50)]);
        assert_eq!(parts(&mixed, 0..0), []);
    }

    #[test]
    fn arrows_follow_the_reading_direction() {
        let mixed = [(0, 10), (10, 20), (50, 40), (40, 30), (30, 20)];
        for style in [Style::Windows, Style::Linux, Style::Mac] {
            let _keys = keys::pretend(style);
            let mut line = Line::new("abשלו");
            let mut press = |code: u32, held: Modifiers| {
                let row = line.row(&mixed, false);
                line.key(code, held, row);
                (line.caret(), line.selection())
            };
            // From the end, which is in the middle of what is seen, to the right.
            assert_eq!([press(keys::RIGHT, NONE).0, press(keys::RIGHT, NONE).0, press(keys::LEFT, NONE).0], [4, 3, 4]);
            assert_eq!(press(keys::RIGHT, SHIFT), (3, 3..4));
            // The left end of what is selected is its last letter.
            assert_eq!(press(keys::LEFT, NONE), (4, 4..4));
            press(keys::HOME, NONE);
            assert_eq!([press(keys::RIGHT, NONE).0, press(keys::RIGHT, NONE).0, press(keys::RIGHT, NONE).0], [1, 2, 3]);
            // To the left end of a row in Hebrew.
            if style == Style::Mac {
                assert_eq!((press(keys::LEFT, CTRL).0, press(keys::RIGHT, CTRL).0), (5, 0));
            }
        }
        // Without letters the language of the app says it. A mark without a width says nothing.
        assert!(reads_left_at(&[], 0, true) && !reads_left_at(&[], 0, false));
        assert!(reads_left_at(&[(20, 10), (10, 10)], 2, false));
    }
}
