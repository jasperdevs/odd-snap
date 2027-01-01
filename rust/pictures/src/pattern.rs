//! Finds text by its shape: the part of regular expressions that looking for private info needs, with the letters of every
//! language. The usual packages for it were more than a megabyte of the program.
//!
//! It knows letters, `.`, `\w \d \s \S`, sets, `(?:` and named groups, `|`, `? * + {n} {n,} {n,m}`, `^ $ \b`, one letter that
//! must not be before with `(?<!`, what must not follow with `(?!`, and `(?i)` at the start for both large and small letters. No
//! step is tried twice at the same place, so no text takes long.

use crate::letters::{DIGITS, WORDS};
use std::ops::Range;

/// What one letter can be.
#[derive(Clone, Debug)]
enum Letter {
    Is(char),
    Between(char, char),
    Word,
    Digit,
    Space,
    NoSpace,
    NoNewLine,
}

/// Any of these. In patterns that take both, the small letter is asked for too.
#[derive(Clone, Debug)]
struct Set {
    letters: Vec<Letter>,
    any_case: bool,
}

#[derive(Debug)]
enum Step {
    One(Set),
    /// Tries the first, and then the second.
    Either(usize, usize),
    Go(usize),
    /// A group with a name starts or ends.
    Keep(usize),
    Start,
    End,
    EdgeOfWord,
    NotBefore(Set),
    NotAfter(Vec<Step>),
    Found,
}

/// Where something was found, in bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub all: Range<usize>,
    /// The group with a name.
    pub kept: Option<Range<usize>>,
}

#[derive(Debug)]
pub struct Pattern(Vec<Step>);

fn is_digit(letter: char) -> bool {
    letter.is_ascii_digit() || (!letter.is_ascii() && DIGITS.iter().any(|zero| (*zero..zero + 10).contains(&(letter as u32))))
}

fn is_word(letter: char) -> bool {
    if letter.is_ascii() {
        return letter.is_ascii_alphanumeric() || letter == '_';
    }
    let next = WORDS.partition_point(|(first, _)| *first <= letter as u32);
    next > 0 && WORDS[next - 1].1 >= letter as u32
}

/// The small one of a letter. The long s is an s too.
fn small(letter: char) -> char {
    let mut small = letter.to_lowercase();
    match (letter, small.next(), small.next()) {
        ('\u{17F}', ..) => 's',
        (_, Some(one), None) => one,
        _ => letter,
    }
}

impl Set {
    fn has(&self, letter: char) -> bool {
        let any = |letter: char| {
            self.letters.iter().any(|one| match one {
                Letter::Is(one) => *one == letter,
                Letter::Between(from, to) => (*from..=*to).contains(&letter),
                Letter::Word => is_word(letter),
                Letter::Digit => is_digit(letter),
                Letter::Space => letter.is_whitespace(),
                Letter::NoSpace => !letter.is_whitespace(),
                Letter::NoNewLine => letter != '\n',
            })
        };
        any(letter) || (self.any_case && any(small(letter)))
    }
}

/// A letter that has a meaning in patterns, as itself.
pub fn escape(letter: char) -> String {
    if letter.is_ascii_punctuation() { format!("\\{letter}") } else { letter.into() }
}

struct Reader<'a> {
    rest: std::iter::Peekable<std::str::Chars<'a>>,
    any_case: bool,
}

type Steps = Result<Vec<Step>, String>;

/// Steps know each other by where they are in the whole pattern.
fn moved(steps: &[Step], by: usize) -> Vec<Step> {
    steps
        .iter()
        .map(|step| match step {
            Step::One(set) => Step::One(set.clone()),
            Step::Either(one, other) => Step::Either(one + by, other + by),
            Step::Go(to) => Step::Go(to + by),
            Step::Keep(side) => Step::Keep(*side),
            Step::Start => Step::Start,
            Step::End => Step::End,
            Step::EdgeOfWord => Step::EdgeOfWord,
            Step::NotBefore(set) => Step::NotBefore(set.clone()),
            Step::NotAfter(steps) => Step::NotAfter(moved(steps, 0)),
            Step::Found => Step::Found,
        })
        .collect()
}

fn add(all: &mut Vec<Step>, steps: &[Step]) {
    all.extend(moved(steps, all.len()));
}

impl Reader<'_> {
    fn takes(&mut self, letter: char) -> bool {
        self.rest.next_if_eq(&letter).is_some()
    }

    fn must(&mut self, letter: char) -> Result<(), String> {
        if self.takes(letter) { Ok(()) } else { Err(format!("{letter} is missing in the pattern")) }
    }

    fn set(&self, letters: Vec<Letter>) -> Set {
        Set { letters, any_case: self.any_case }
    }

    /// What is between two `|`, or all of them.
    fn choices(&mut self) -> Steps {
        let one = self.sequence()?;
        if !self.takes('|') {
            return Ok(one);
        }
        let other = self.choices()?;
        let mut all = vec![Step::Either(1, one.len() + 2)];
        add(&mut all, &one);
        all.push(Step::Go(one.len() + 2 + other.len()));
        add(&mut all, &other);
        Ok(all)
    }

    fn sequence(&mut self) -> Steps {
        let mut all = Vec::new();
        while self.rest.peek().is_some_and(|next| !matches!(next, '|' | ')')) {
            let one = self.one()?;
            let (least, most) = self.times()?;
            for _ in 0..least {
                add(&mut all, &one);
            }
            match most {
                None => {
                    let start = all.len();
                    all.push(Step::Either(start + 1, start + one.len() + 2));
                    add(&mut all, &one);
                    all.push(Step::Go(start));
                }
                Some(most) => {
                    let end = all.len() + (most - least) * (one.len() + 1);
                    for _ in least..most {
                        all.push(Step::Either(all.len() + 1, end));
                        add(&mut all, &one);
                    }
                }
            }
        }
        Ok(all)
    }

    fn times(&mut self) -> Result<(usize, Option<usize>), String> {
        let found = match self.rest.peek() {
            Some('?') => (0, Some(1)),
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('{') => {
                self.rest.next();
                let least = self.number()?;
                let most = if !self.takes(',') {
                    Some(least)
                } else if self.rest.peek() == Some(&'}') {
                    None
                } else {
                    Some(self.number()?)
                };
                self.must('}')?;
                return if most.is_none_or(|most| most >= least) { Ok((least, most)) } else { Err("more at least than at most".into()) };
            }
            _ => return Ok((1, Some(1))),
        };
        self.rest.next();
        Ok(found)
    }

    fn number(&mut self) -> Result<usize, String> {
        let digits: String = std::iter::from_fn(|| self.rest.next_if(char::is_ascii_digit)).collect();
        digits.parse().map_err(|_| "a number is missing in the pattern".into())
    }

    fn one(&mut self) -> Steps {
        let Some(letter) = self.rest.next() else { return Err("the pattern ends too soon".into()) };
        Ok(vec![match letter {
            '(' => return self.group(),
            '[' => Step::One(self.between()?),
            '.' => Step::One(self.set(vec![Letter::NoNewLine])),
            '^' => Step::Start,
            '$' => Step::End,
            '\\' if self.takes('b') => Step::EdgeOfWord,
            '\\' => {
                let letter = self.special()?;
                Step::One(self.set(vec![letter]))
            }
            letter => Step::One(self.set(vec![Letter::Is(letter)])),
        }])
    }

    /// After a `\`.
    fn special(&mut self) -> Result<Letter, String> {
        match self.rest.next() {
            Some('w') => Ok(Letter::Word),
            Some('d') => Ok(Letter::Digit),
            Some('s') => Ok(Letter::Space),
            Some('S') => Ok(Letter::NoSpace),
            Some(letter) if !letter.is_ascii_alphanumeric() => Ok(Letter::Is(letter)),
            other => Err(format!("\\{other:?} has no meaning in the pattern")),
        }
    }

    /// After a `[`.
    fn between(&mut self) -> Result<Set, String> {
        let mut letters = Vec::new();
        loop {
            let from = match self.rest.next() {
                None | Some('^') => return Err("a set of letters is wrong".into()),
                Some(']') => return Ok(self.set(letters)),
                Some('\\') => self.special()?,
                Some(letter) => Letter::Is(letter),
            };
            let mut ahead = self.rest.clone();
            let is_range = ahead.next() == Some('-') && ahead.next().is_some_and(|to| to != ']');
            letters.push(match from {
                Letter::Is(from) if is_range => {
                    self.rest.next();
                    match self.rest.next() {
                        Some(to) if to != '\\' && from <= to => Letter::Between(from, to),
                        _ => return Err("a set of letters is wrong".into()),
                    }
                }
                from => from,
            });
        }
    }

    /// After a `(`.
    fn group(&mut self) -> Steps {
        self.must('?')?;
        let steps = match self.rest.next() {
            Some(':') => self.choices()?,
            Some('!') => vec![Step::NotAfter({
                let mut steps = self.choices()?;
                steps.push(Step::Found);
                steps
            })],
            Some('<') if self.takes('!') => match self.choices()?.pop() {
                Some(Step::One(set)) => vec![Step::NotBefore(set)],
                _ => return Err("only one letter can be before".into()),
            },
            Some('<') => {
                while self.rest.next_if(char::is_ascii_alphabetic).is_some() {}
                self.must('>')?;
                let inside = self.choices()?;
                let mut steps = vec![Step::Keep(0)];
                add(&mut steps, &inside);
                steps.push(Step::Keep(1));
                steps
            }
            _ => return Err("a group has no meaning in the pattern".into()),
        };
        self.must(')')?;
        Ok(steps)
    }
}

/// A text, and what was tried in it.
struct Text {
    letters: Vec<char>,
    /// Where each one starts, and the end.
    places: Vec<usize>,
}

/// To go on with when something did not fit.
enum Later {
    Try(usize, usize),
    /// What was kept before.
    Put(usize, usize),
}

const NOWHERE: usize = usize::MAX;

impl Text {
    fn is_word(&self, at: usize) -> bool {
        self.letters.get(at).is_some_and(|letter| is_word(*letter))
    }

    /// Where it ends when it starts here. `tried` has a bit for every step at every place.
    fn end(&self, steps: &[Step], from: usize, tried: &mut [u64], kept: &mut [usize; 2]) -> Option<usize> {
        let mut later = vec![Later::Try(0, from)];
        while let Some(next) = later.pop() {
            let (mut step, mut at) = match next {
                Later::Try(step, at) => (step, at),
                Later::Put(side, place) => {
                    kept[side] = place;
                    continue;
                }
            };
            loop {
                let bit = at * steps.len() + step;
                if tried[bit / 64] >> (bit % 64) & 1 == 1 {
                    break;
                }
                tried[bit / 64] |= 1 << (bit % 64);
                let fits = match &steps[step] {
                    Step::Found => return Some(at),
                    Step::Go(to) => {
                        step = *to;
                        continue;
                    }
                    Step::Either(one, other) => {
                        later.push(Later::Try(*other, at));
                        step = *one;
                        continue;
                    }
                    Step::Keep(side) => {
                        later.push(Later::Put(*side, kept[*side]));
                        kept[*side] = at;
                        true
                    }
                    Step::One(set) => {
                        at += 1;
                        self.letters.get(at - 1).is_some_and(|letter| set.has(*letter))
                    }
                    Step::Start => at == 0,
                    Step::End => at == self.letters.len(),
                    Step::EdgeOfWord => (at > 0 && self.is_word(at - 1)) != self.is_word(at),
                    Step::NotBefore(set) => at == 0 || !set.has(self.letters[at - 1]),
                    Step::NotAfter(inside) => self.end(inside, at, &mut self.nothing_tried(inside), &mut [NOWHERE; 2]).is_none(),
                };
                if !fits {
                    break;
                }
                step += 1;
            }
        }
        None
    }

    fn nothing_tried(&self, steps: &[Step]) -> Vec<u64> {
        vec![0; (self.letters.len() + 1) * steps.len() / 64 + 1]
    }
}

impl Pattern {
    pub fn new(pattern: &str) -> Result<Self, String> {
        let (any_case, pattern) = pattern.strip_prefix("(?i)").map_or((false, pattern), |rest| (true, rest));
        let mut reader = Reader { rest: pattern.chars().peekable(), any_case };
        let mut steps = reader.choices()?;
        if reader.rest.next().is_some() {
            return Err("the pattern has a ) too many".into());
        }
        steps.push(Step::Found);
        Ok(Self(steps))
    }

    pub fn is_in(&self, text: &str) -> bool {
        self.find(text).next().is_some()
    }

    /// All of them from left to right, none inside of another.
    pub fn find(&self, text: &str) -> impl Iterator<Item = Found> + use<'_> {
        let steps = &self.0;
        let places = text.char_indices().map(|(at, _)| at).chain([text.len()]).collect();
        let text = Text { letters: text.chars().collect(), places };
        let (mut from, mut last) = (0, NOWHERE);
        std::iter::from_fn(move || loop {
            // What did not fit from one place does not fit from the next ones either.
            let mut tried = text.nothing_tried(steps);
            let mut kept = [NOWHERE; 2];
            let (start, end) = (from..=text.letters.len()).find_map(|start| Some((start, text.end(steps, start, &mut tried, &mut kept)?)))?;
            from = if start == end { end + 1 } else { end };
            // Nothing right after something is not one more.
            if start == end && last == end {
                continue;
            }
            last = end;
            let range = |from: usize, to: usize| text.places[from]..text.places[to];
            return Some(Found { all: range(start, end), kept: (kept[1] != NOWHERE).then(|| range(kept[0], kept[1])) });
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::private;

    /// What `fancy-regex` finds.
    fn theirs(pattern: &str, text: &str) -> Vec<Found> {
        let pattern = fancy_regex::Regex::new(pattern).unwrap();
        let found = pattern.captures_iter(text).map(Result::unwrap);
        found.map(|one| Found { all: one.get(0).unwrap().range(), kept: one.get(1).map(|part| part.range()) }).collect()
    }

    fn compare(pattern: &str, text: &str) -> usize {
        let ours: Vec<Found> = Pattern::new(pattern).unwrap().find(text).collect();
        assert_eq!(ours, theirs(pattern, text), "{pattern} in {text:?}");
        ours.len()
    }

    /// The same numbers every time.
    struct Chance(u64);

    impl Chance {
        fn below(&mut self, most: usize) -> usize {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) as usize % most
        }
    }

    const PIECES: [&str; 66] = [
        "a", "b", "z", "A", "Z", "K", "k", "ß", "é", "ж", "漢", "\u{301}", "ſ", "\u{212A}", "٣", "0", "1", "12", "123", "1234", "555", "192.168.1.20",
        " ", " ", " ", "-", "-", "_", ".", ".", ",", ":", "=", "/", "\\", "+", "(", ")", "–", "@", "©", "(a)", "(A)", "%", "sk-", "ghp_", "AKIA", "eyJ",
        "password", "PIN code", "Passwort: ", "contraseña", "token = ", "phone:", "DE44", "GB29 NWBK 6016", "2024-01-02", "abcdEFGH1234ijklMNOP5678", "me @mail", ".com",
        "\n", "\u{a0}", "\u{200d}", "²", "½", "x9Y",
    ];

    fn made(chance: &mut Chance, most: usize) -> String {
        (0..chance.below(most)).map(|_| PIECES[chance.below(PIECES.len())]).collect()
    }

    const PRIVATE: [&str; 10] = [
        "sam.w+a@mail-box.co.uk", "sk-a1B2c3D4e5F6g7", "AKIAIOSFODNN7EXAMPLE", "API key: x9Yz 123 456", "abcdEFGH1234ijklMNOP5678qrst", "DE44 5001 0517 5407 3249 31",
        "+1 (555) 010-9999", "203.0.113.77", "078-05-1120", "2024-01-02 12:30",
    ];

    /// Something private, often with a mistake in it or something around it.
    fn nearly(chance: &mut Chance) -> String {
        let mut text: Vec<char> = PRIVATE[chance.below(PRIVATE.len())].chars().collect();
        for _ in 0..chance.below(3) {
            let (at, piece) = (chance.below(text.len()), PIECES[chance.below(PIECES.len())]);
            text.splice(at..at + chance.below(2), piece.chars());
        }
        let around = |chance: &mut Chance| if chance.below(2) == 0 { String::new() } else { made(chance, 3) };
        around(chance) + &String::from_iter(text) + &around(chance)
    }

    #[test]
    fn finds_the_same_as_the_usual_package() {
        let mut chance = Chance(7);
        for pattern in private::PATTERNS {
            let found: usize = (0..2500).map(|_| compare(pattern, &made(&mut chance, 14))).sum();
            let nearly: usize = (0..1500).map(|_| compare(pattern, &nearly(&mut chance))).sum();
            // Otherwise this compares nothing with nothing.
            assert!(found + nearly > 10, "{pattern} was found {found} and {nearly} times");
        }
    }

    #[test]
    fn finds_what_people_hide_the_same() {
        let mut chance = Chance(11);
        for _ in 0..1500 {
            let keyword = made(&mut chance, 5) + ["", "", "*"][chance.below(3)];
            let pattern = crate::hide::shape(&keyword);
            let text = made(&mut chance, 12) + &keyword.replace('*', "xy") + &made(&mut chance, 6);
            compare(&pattern, &text);
            compare(&pattern, &text.to_lowercase());
        }
    }

    #[test]
    fn small_patterns_work_too() {
        for pattern in [r"", r"a*", r"\S*", r"(?:a|ab)(?:c|bcd)?", r"(?:a*)*b", r"a{2}", r"a{0,2}b", r"\b", r"^a|b$", r"[a-c-]+", r"(?<x>a+)|b"] {
            for text in ["", "a", "aaa", "abcd abc b", "caab", "é a", "- a-b"] {
                compare(pattern, text);
            }
        }
        for wrong in ["(", ")", "a)", "[a", "(?:a", r"\q", "a{2", "a{3,2}", "(?<!ab*)c"] {
            assert!(Pattern::new(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn every_letter_is_what_it_is_for_the_usual_package() {
        let is = |pattern: &str| fancy_regex::Regex::new(pattern).unwrap();
        let (word, digit, space) = (is(r"^\w$"), is(r"^\d$"), is(r"^\s$"));
        for letter in '\0'..=char::MAX {
            let text = letter.to_string();
            let all = [&word, &digit, &space].map(|pattern| pattern.is_match(&text).unwrap());
            assert_eq!(all, [is_word(letter), is_digit(letter), letter.is_whitespace()], "{letter:?}");
        }
        let any_case = is("(?i)^[a-z]$");
        for letter in '\0'..=char::MAX {
            let set = Set { letters: vec![Letter::Between('a', 'z')], any_case: true };
            assert_eq!(any_case.is_match(&letter.to_string()).unwrap(), set.has(letter), "{letter:?}");
        }
    }

    #[test]
    #[ignore = "only to measure"]
    fn a_page_of_text() {
        let line = "Meeting with Anna on 2024-05-06 at 10:30, call +49 30 1234567 or write to anna@example.com. Build 1.2.3.4 is done.";
        let began = std::time::Instant::now();
        let compiled: Vec<Pattern> = private::PATTERNS.iter().map(|pattern| Pattern::new(pattern).unwrap()).collect();
        let (ready, mut ours) = (began.elapsed(), 0);
        for _ in 0..100 {
            ours += compiled.iter().map(|pattern| pattern.find(line).count()).sum::<usize>();
        }
        println!("ready after {ready:?}, 100 lines after {:?}", began.elapsed());
        let began = std::time::Instant::now();
        let compiled: Vec<_> = private::PATTERNS.iter().map(|pattern| fancy_regex::Regex::new(pattern).unwrap()).collect();
        let (ready, mut theirs) = (began.elapsed(), 0);
        for _ in 0..100 {
            theirs += compiled.iter().map(|pattern| pattern.captures_iter(line).count()).sum::<usize>();
        }
        println!("fancy-regex: ready after {ready:?}, 100 lines after {:?}", began.elapsed());
        assert_eq!(ours, theirs);
    }

    #[test]
    fn a_hard_text_takes_no_time() {
        let began = std::time::Instant::now();
        let text = "a".repeat(3000);
        assert_eq!(Pattern::new(r"(?:a*a*)*b").unwrap().find(&text).count(), 0);
        assert!(private::find(&(text + "@")).is_empty());
        assert!(began.elapsed().as_secs() < 5);
    }
}
