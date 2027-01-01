//! Anything a person could do in a window, in any order, to find what nobody thought of. The same number does the same
//! again. For hours of it: `ODDSNAP_TRIES=5000 cargo test --profile trial -p oddsnap-editor any_order`, and for one
//! `ODDSNAP_SEED=13 ODDSNAP_TRIES=1`.

use crate::board::{Mouse, MouseButton, What};
use crate::keys;
use crate::pane::{Pane, Reaction, Want};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::look::{Color, Look};
use oddsnap_drawing::Modifiers;
use std::panic::{catch_unwind, AssertUnwindSafe};

pub(crate) const SOME_KEYS: [u32; 30] = [
    keys::BACKSPACE, keys::TAB, keys::ENTER, keys::ESCAPE, keys::SPACE, keys::END, keys::HOME, keys::LEFT, keys::UP, keys::RIGHT, keys::DOWN, keys::INSERT,
    keys::DELETE, keys::ZERO, keys::A, keys::B, keys::C, keys::D, keys::P, keys::R, keys::S, keys::V, keys::X, keys::Y, keys::Z, keys::MENU, keys::F10, keys::PLUS,
    keys::MINUS, keys::Z,
];
pub(crate) const WORDS: [&str; 8] = ["a", "word", "two lines\nof it", "שלום", "\u{1F600}", " ", "", "a very long line that goes on and on and does not fit into the picture at all"];

pub(crate) struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed << 20)
    }

    pub fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ self.0 >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ mixed >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((mixed ^ mixed >> 31) % n as u64) as usize
    }

    pub fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    pub fn between(&mut self, from: i32, to: i32) -> i32 {
        from + self.below((to - from).max(1) as usize) as i32
    }

    pub fn one_of<'a, T>(&mut self, all: &'a [T]) -> &'a T {
        &all[self.below(all.len())]
    }
}

/// Does `play` with many numbers, and says what was done before something went wrong.
pub(crate) fn tries<T>(usual: u64, make: impl Fn(u64) -> T, did: impl Fn(&T) -> &Vec<String>, play: impl Fn(&mut T)) {
    let ask = |name: &str| std::env::var(name).ok().and_then(|number| number.parse::<u64>().ok());
    let (first, count) = (ask("ODDSNAP_SEED").unwrap_or(1), ask("ODDSNAP_TRIES").unwrap_or(usual));
    let mut bad = Vec::new();
    for seed in first..first + count {
        let mut one = make(seed);
        if catch_unwind(AssertUnwindSafe(|| play(&mut one))).is_err() {
            let did = did(&one);
            println!("seed {seed}, the last of {} things:\n  {}", did.len(), did[did.len().saturating_sub(25)..].join("\n  "));
            bad.push(seed);
            if bad.len() == 12 {
                break;
            }
        }
    }
    assert!(bad.is_empty(), "wrong with seeds {bad:?}");
}

/// What the app says to what the window asks.
type Answer<'a, P> = &'a mut dyn FnMut(&mut P, <P as Pane>::Ask, &mut Dice) -> Reaction<<P as Pane>::Ask>;

/// Somebody at a window, whatever is in it.
pub(crate) struct User<P: Pane> {
    pub pane: P,
    pub dice: Dice,
    pub did: Vec<String>,
    size: (i32, i32),
    window: Vec<u32>,
    times: u32,
    now: u64,
    at: Point,
}

impl<P: Pane> User<P>
where
    P::Ask: std::fmt::Debug,
{
    pub fn new(seed: u64, make: impl FnOnce(&mut Dice) -> P) -> Self {
        let mut dice = Dice::new(seed);
        let mut pane = make(&mut dice);
        let size = pane.opening_size();
        pane.resize(size.0, size.1);
        let mut window = vec![0; (size.0 * size.1) as usize];
        pane.draw(&mut window, Rect::new(0, 0, size.0, size.1));
        Self { pane, dice, did: Vec::new(), size, window, times: 0, now: 1000, at: Point::default() }
    }

    fn held(&mut self) -> Modifiers {
        Modifiers { shift: self.dice.one_in(4), ctrl: self.dice.one_in(5), alt: self.dice.one_in(20) }
    }

    fn somewhere(&mut self) -> Point {
        let (w, h) = self.size;
        let all: Vec<Rect> = self.pane.readable().into_iter().map(|part| part.place).filter(|place| !place.is_empty()).collect();
        match self.dice.below(8) {
            0 => Point { x: self.dice.between(-60, w + 60), y: self.dice.between(-60, h + 60) },
            1 => Point { x: self.at.x + self.dice.between(-9, 10), y: self.at.y + self.dice.between(-9, 10) },
            2..=6 if !all.is_empty() => {
                let place = *self.dice.one_of(&all);
                Point { x: self.dice.between(place.x, place.right()), y: self.dice.between(place.y, place.bottom()) }
            }
            _ => Point { x: self.dice.between(0, w), y: self.dice.between(0, h) },
        }
    }

    /// Draws what changed, and compares it with everything drawn again.
    fn follow(&mut self, reaction: Reaction<P::Ask>) -> Option<Want<P::Ask>> {
        self.pane.draw(&mut self.window, reaction.redraw);
        // After drawing in another window it starts anew, so mostly it only goes on.
        self.times += 1;
        if !self.times.is_multiple_of(4) {
            return reaction.want;
        }
        let mut all = vec![0; self.window.len()];
        self.pane.draw(&mut all, Rect::new(0, 0, self.size.0, self.size.1));
        let mut wrong = Rect::EMPTY;
        for i in (0..all.len()).filter(|i| all[*i] != self.window[*i]) {
            wrong = wrong.union(Rect::new(i as i32 % self.size.0, i as i32 / self.size.0, 1, 1));
        }
        if !wrong.is_empty() {
            let parts: Vec<_> = self.pane.readable().into_iter().filter(|part| !part.place.intersect(wrong).is_empty()).collect();
            panic!("{wrong:?} is not as after a full repaint, only {:?} was drawn again. There: {parts:?}", reaction.redraw);
        }
        reaction.want
    }

    fn mouse(&mut self, what: What, at: Point, answer: Answer<P>) {
        self.now += self.dice.below(60) as u64;
        self.at = at;
        let mouse = Mouse { what, at, held: self.held(), pen: self.dice.one_in(15), now: self.now };
        self.did.push(format!("{mouse:?}"));
        let reaction = self.pane.mouse(mouse);
        self.goes_on(reaction, answer);
    }

    fn key(&mut self, answer: Answer<P>) {
        let (code, held) = (*self.dice.one_of(&SOME_KEYS), self.held());
        self.now += 30;
        self.did.push(format!("key {code:#x} {held:?}"));
        let reaction = self.pane.key(code, held, self.now);
        self.goes_on(reaction, answer);
        if !self.dice.one_in(20) {
            let reaction = self.pane.key_up(code);
            self.goes_on(reaction, answer);
        }
    }

    fn goes_on(&mut self, reaction: Reaction<P::Ask>, answer: Answer<P>) {
        let Some(want) = self.follow(reaction) else { return };
        self.did.push(format!("wants: {}", format!("{want:?}").chars().take(70).collect::<String>()));
        let next = match want {
            Want::CopyText(_) => return,
            Want::PasteText => {
                let text = self.dice.one_of(&WORDS);
                self.pane.text(text)
            }
            Want::Menu(menu) => {
                let ids: Vec<_> = menu.entries.iter().filter(|entry| entry.is_enabled).map(|entry| entry.id).collect();
                if ids.is_empty() || self.dice.one_in(4) {
                    return;
                }
                let id = *self.dice.one_of(&ids);
                self.did.push(format!("menu {id}"));
                self.pane.menu_chosen(id)
            }
            Want::Own(ask) => answer(&mut self.pane, ask, &mut self.dice),
        };
        self.goes_on(next, answer);
    }

    /// Something that the app says by itself.
    pub fn hears(&mut self, act: impl FnOnce(&mut P) -> Reaction<P::Ask>) {
        let reaction = act(&mut self.pane);
        self.follow(reaction);
    }

    /// `answer` is what the app says to what the window asks.
    pub fn does_something(&mut self, answer: Answer<P>) {
        let reaction = match self.dice.below(20) {
            0..=4 => {
                let (from, to) = (self.somewhere(), self.somewhere());
                let button = *self.dice.one_of(&[MouseButton::Left, MouseButton::Left, MouseButton::Left, MouseButton::Left, MouseButton::Right, MouseButton::Middle]);
                self.mouse(What::Move, from, answer);
                self.mouse(What::Press(button, 1), from, answer);
                for step in 1..=self.dice.below(6) as i32 {
                    let at = Point { x: from.x + (to.x - from.x) * step / 5, y: from.y + (to.y - from.y) * step / 5 };
                    self.mouse(What::Move, at, answer);
                    if self.dice.one_in(12) {
                        self.key(answer);
                    }
                }
                if !self.dice.one_in(25) {
                    self.mouse(What::Release(button), to, answer);
                }
                return;
            }
            5..=9 => {
                let (at, button) = (self.somewhere(), if self.dice.one_in(6) { MouseButton::Right } else { MouseButton::Left });
                self.mouse(What::Move, at, answer);
                for time in 1..=*self.dice.one_of(&[1, 1, 1, 2, 3]) {
                    self.mouse(What::Press(button, time), at, answer);
                    self.mouse(What::Release(button), at, answer);
                }
                return;
            }
            10..=13 => return self.key(answer),
            14 => {
                let text = *self.dice.one_of(&["1", "250", "0", "99999999999", "-3", "1.5", "word", "\u{5D0}\u{5D1}", ""]);
                self.did.push(format!("text {text:?}"));
                if self.dice.one_in(5) { self.pane.compose(text, self.dice.below(3)) } else { self.pane.text(text) }
            }
            15 => {
                let (at, up) = (self.somewhere(), self.dice.one_in(2));
                return self.mouse(What::Wheel(up), at, answer);
            }
            16..=17 => {
                self.now += self.dice.below(1500) as u64;
                self.did.push(format!("tick {}", self.now));
                self.pane.tick(self.now)
            }
            18 => match self.dice.below(4) {
                0 => return self.mouse(What::Leave, self.at, answer),
                1 => {
                    let is_focused = self.dice.one_in(2);
                    self.did.push(format!("focused {is_focused}"));
                    self.pane.focused(is_focused)
                }
                2 => {
                    let look = Look::new(self.dice.one_in(2), Color::rgb(200, 90, 30), 1.0);
                    self.did.push("other colors".into());
                    self.pane.set_look(look, self.dice.one_in(3))
                }
                _ => {
                    self.did.push("closes".into());
                    self.pane.close()
                }
            },
            _ => {
                let Some((w, h)) = self.pane.smallest() else { return };
                let size = (w + self.dice.between(0, 500), h + self.dice.between(0, 400));
                self.did.push(format!("window {size:?}"));
                self.size = size;
                self.window = vec![0; (size.0 * size.1) as usize];
                self.pane.resize(size.0, size.1)
            }
        };
        self.goes_on(reaction, answer);
    }
}
