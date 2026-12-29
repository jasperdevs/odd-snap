//! Anything a person could do in the editor, in any order. Whatever it was: nothing breaks, the window shows what a full
//! repaint would, undoing everything brings back the picture as it was, and a saved drawing opens as it was saved.

use super::*;
use crate::anything::{tries, Dice, SOME_KEYS, WORDS};
use crate::pictures::Turn;

struct Person {
    on: Rig,
    dice: Dice,
    now: u64,
    at: (i32, i32),
    did: Vec<String>,
}

impl Person {
    fn new(seed: u64) -> Self {
        let mut dice = Dice::new(seed);
        let sizes = [(1, 1), (3, 200), (90, 60), (320, 200), (700, 500), (1500, 300)];
        let picture = picture(sizes[dice.below(6)].0, sizes[dice.below(6)].1);
        let mut on = Rig::open(Document::new(picture, Vec::new()), [(1000, 700), (480, 360), (640, 900)][dice.below(3)]);
        on.editor.set_crop_stays(dice.below(3) == 0);
        Self { on, dice, now: 5000, at: (0, 0), did: Vec::new() }
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.dice.below(n) == 0
    }

    fn between(&mut self, from: i32, to: i32) -> i32 {
        from + self.dice.below((to - from).max(1) as usize) as i32
    }

    fn held(&mut self) -> Modifiers {
        Modifiers { shift: self.one_in(5), ctrl: self.one_in(6), alt: self.one_in(20) }
    }

    fn somewhere(&mut self) -> (i32, i32) {
        let (w, h) = self.on.size;
        match self.dice.below(8) {
            0 => (self.between(-200, w + 200), self.between(-200, h + 200)),
            1..=2 => (self.at.0 + self.between(-12, 13), self.at.1 + self.between(-12, 13)),
            // The names of the parts are for screen readers, and there is one for all that can be pressed.
            3 => {
                let all = self.on.editor.readable();
                let place = all[self.dice.below(all.len())].1;
                (self.between(place.x, place.right()), self.between(place.y, place.bottom()))
            }
            _ => {
                let area = self.on.editor.room;
                (self.between(area.x, area.right()), self.between(area.y, area.bottom()))
            }
        }
    }

    fn mouse(&mut self, what: What, at: (i32, i32)) {
        self.at = at;
        self.now += self.dice.below(90) as u64;
        let mouse = Mouse { what, at: Point { x: at.0, y: at.1 }, held: self.held(), pen: self.one_in(12), now: self.now };
        self.did.push(format!("{mouse:?}"));
        let change = self.on.editor.mouse(mouse);
        self.follow(change);
    }

    fn follow(&mut self, change: Change) {
        self.on.follow(change);
        let Some(ask) = self.on.asked.take() else { return };
        self.did.push(format!("asked: {}", format!("{ask:?}").chars().take(60).collect::<String>()));
        let small = picture(self.between(1, 90), self.between(1, 90));
        let change = match ask {
            Ask::PasteText => {
                let text = WORDS[self.dice.below(WORDS.len())];
                self.on.editor.text(text)
            }
            Ask::Menu(menu) => {
                let entries: Vec<_> = menu.entries.iter().filter(|entry| entry.is_enabled).collect();
                if entries.is_empty() || self.one_in(4) {
                    return;
                }
                let id = entries[self.dice.below(entries.len())].id;
                self.did.push(format!("menu {id}"));
                self.on.editor.menu_chosen(id)
            }
            Ask::Save(saved) => {
                assert_eq!(saved.picture, self.on.editor.rendered(), "what is saved is what is there");
                self.opens_as_it_was(&saved.document, &saved.picture);
                self.on.editor.saved(false)
            }
            Ask::Size(w, h) => {
                let size = (self.between(1, 900), self.between(1, 700));
                let size = [None, Some((w, h)), Some(size)][self.dice.below(3)];
                self.did.push(format!("size {size:?}"));
                self.on.editor.size_chosen(size)
            }
            Ask::Background(question) => match self.dice.below(3) {
                0 => self.on.editor.background_chosen(None),
                1 => self.on.editor.background_removed(),
                _ => {
                    let (w, h) = (question.plain.width, question.plain.height);
                    let placement = Rect::new(self.between(0, 40), self.between(0, 40), w, h);
                    let picture = picture(w + 40, h + 40);
                    self.on.editor.background_chosen(Some(Background { picture, look: json!({ "Padding": 20 }), placement }))
                }
            },
            Ask::PasteOnTop | Ask::FileOnTop => self.on.editor.add_on_top(small),
            Ask::PasteBeside | Ask::FileBeside => self.on.editor.add_beside(small),
            Ask::Discard => self.on.editor.discard_chosen(false),
            Ask::CopyText(_) | Ask::Copy(_) | Ask::Print(_) | Ask::Pdf(_) | Ask::Pin(_) | Ask::Close | Ask::Restore => return,
        };
        self.follow(change);
    }

    fn opens_as_it_was(&mut self, document: &Document, picture: &Image) {
        let again = Rig::open(document.clone(), self.on.size);
        let found = again.editor.rendered();
        assert_eq!((found.width, found.height), (picture.width, picture.height), "the size of what was saved");
        let canvas = |editor: &crate::Editor| (editor.board.drawings.picture().width, editor.board.drawings.picture().height);
        if canvas(&again.editor) != canvas(&self.on.editor) {
            // Shown in another size, everything may be a pixel further.
            return;
        }
        // A square of a blur that is half black before is laid over the black after.
        let list = self.on.editor.board.drawings().list();
        let black = |drawing: &std::sync::Arc<oddsnap_drawing::Drawing>| matches!(drawing.kind, Kind::Blackout(_));
        if list.iter().position(|drawing| matches!(drawing.kind, Kind::Blur(_))).is_some_and(|i| list[i..].iter().any(black)) {
            return;
        }
        // Where highlights of one color lie on each other they do not get darker, but a picture of one does.
        if list.iter().filter(|drawing| matches!(drawing.kind, Kind::Highlight { .. })).count() > 1 && list.iter().any(black) {
            return;
        }
        let far = |a: u32, b: u32| a.to_le_bytes().iter().zip(b.to_le_bytes()).map(|(a, b)| a.abs_diff(b)).max().unwrap_or(0);
        let (mut off, mut most) = (Rect::EMPTY, 0);
        for (i, (a, b)) in found.pixels.iter().zip(&picture.pixels).enumerate().filter(|(_, (a, b))| far(**a, **b) > 3) {
            // A drawing that was partly blacked out is a picture then, and its soft edges are rounded once more.
            off = off.union(Rect::new(i as i32 % found.width, i as i32 / found.width, 1, 1));
            most = most.max(far(*a, *b));
        }
        if !off.is_empty() {
            let (before, after) = (self.on.editor.board.drawings().list(), again.editor.board.drawings().list());
            let other: Vec<_> = before.iter().zip(after).filter(|(a, b)| a != b).collect();
            panic!("{off:?} is not as it was saved, by up to {most}. {} and {} drawings, other ones: {other:?}\nall: {after:?}", before.len(), after.len());
        }
    }

    fn does_something(&mut self) {
        match self.dice.below(20) {
            0..=4 => {
                let (from, to) = (self.somewhere(), self.somewhere());
                let button = [LEFT, LEFT, LEFT, LEFT, LEFT, LEFT, MouseButton::Middle, MouseButton::Right][self.dice.below(8)];
                self.mouse(What::Move, from);
                self.mouse(What::Press(button, 1), from);
                for step in 1..=self.dice.below(6) as i32 {
                    self.mouse(What::Move, (from.0 + (to.0 - from.0) * step / 5, from.1 + (to.1 - from.1) * step / 5));
                    if self.one_in(12) {
                        self.key();
                    }
                }
                // Now and then it goes up where nobody sees it.
                if !self.one_in(25) {
                    self.mouse(What::Release(button), to);
                }
            }
            5..=7 => {
                let at = self.somewhere();
                let times = [1, 1, 1, 2, 3][self.dice.below(5)];
                let button = if self.one_in(6) { MouseButton::Right } else { LEFT };
                self.mouse(What::Move, at);
                for time in 1..=times {
                    self.mouse(What::Press(button, time), at);
                    self.mouse(What::Release(button), at);
                }
            }
            8..=11 => self.key(),
            12..=13 => {
                let tools: Vec<char> = "VARJLOTNMHXBSGEKUDCIWQ".chars().collect();
                let letter = tools[self.dice.below(tools.len())];
                self.press(u32::from(letter), NONE);
            }
            14..=15 => {
                let text = WORDS[self.dice.below(WORDS.len())];
                self.did.push(format!("text {text:?}"));
                let change = if self.one_in(5) { self.on.editor.compose(text, self.dice.below(3)) } else { self.on.editor.text(text) };
                self.follow(change);
            }
            16 => {
                let (at, up) = (self.somewhere(), self.one_in(2));
                self.mouse(What::Wheel(up), at);
            }
            17 => {
                self.now += self.dice.below(1500) as u64;
                self.did.push(format!("tick {}", self.now));
                let change = self.on.editor.tick(self.now);
                self.follow(change);
            }
            18 if self.one_in(3) => {
                let size = (self.between(200, 1200), self.between(200, 900));
                self.did.push(format!("window {size:?}"));
                self.on.size = size;
                self.on.window = vec![0; (size.0 * size.1) as usize];
                let change = self.on.editor.resize(size.0, size.1);
                self.follow(change);
            }
            18 => {
                let turn = [Turn::Left, Turn::Right, Turn::Sideways, Turn::UpsideDown][self.dice.below(4)];
                self.did.push("turn".into());
                let change = self.on.editor.turn(turn);
                self.follow(change);
            }
            _ => {
                let color = Color::argb(self.dice.below(256) as u8, self.dice.below(256) as u8, 9, 200);
                self.did.push(format!("color {color:?}, or the mouse is away"));
                if self.one_in(2) {
                    self.mouse(What::Leave, self.at);
                } else {
                    let change = self.on.editor.set_color(color, self.now);
                    self.follow(change);
                }
            }
        }
    }

    fn key(&mut self) {
        let (code, held) = (SOME_KEYS[self.dice.below(SOME_KEYS.len())], self.held());
        self.press(code, held);
    }

    fn press(&mut self, code: u32, held: Modifiers) {
        self.now += 40;
        self.did.push(format!("key {code:#x} {held:?}"));
        let change = self.on.editor.key(code, held, self.now);
        self.follow(change);
        if !self.one_in(20) {
            self.on.editor.key_up(code);
        }
    }

    fn is_shown_right(&mut self) {
        let all = self.on.everything();
        // The caret of a text gets lighter and darker in small steps.
        let differs = |a: u32, b: u32| a != b && a.to_le_bytes().iter().zip(b.to_le_bytes()).any(|(a, b)| a.abs_diff(b) > 9);
        let wrong = all.iter().zip(&self.on.window).position(|(a, b)| differs(*a, *b));
        let at = |i: usize| Point { x: i as i32 % self.on.size.0, y: i as i32 / self.on.size.0 };
        let all = all.iter().zip(&self.on.window).enumerate().filter(|(_, (a, b))| differs(**a, **b));
        let part = all.fold(Rect::EMPTY, |part, (i, _)| part.union(Rect::new(at(i).x, at(i).y, 1, 1)));
        assert_eq!(wrong.map(at), None, "a pixel of the window is not as after a full repaint, nor others in {part:?}");
    }

    /// Everything undone, and everything done again.
    fn goes_back(&mut self, first: &Image) {
        self.did.push("all undone".into());
        self.on.editor.finish();
        self.on.follow_board(crate::board::Change::default());
        let last = self.on.editor.rendered();
        let mut count = 0;
        while self.on.editor.board.drawings.can_undo() {
            let change = self.on.editor.board.undo(false);
            self.on.follow_board(change);
            count += 1;
            assert!(count < 10_000, "undo has no end");
        }
        assert!(self.on.editor.rendered() == *first, "after undoing {count} steps it is not the picture of the start");
        for _ in 0..count {
            let change = self.on.editor.board.undo(true);
            self.on.follow_board(change);
        }
        assert!(self.on.editor.rendered() == last, "after doing {count} steps again it is not what it was");
    }
}

impl Rig {
    fn follow_board(&mut self, change: crate::board::Change) {
        let change = self.editor.settle(change, None);
        self.follow(change);
    }
}

#[test]
fn anything_in_any_order() {
    tries(4, Person::new, |person| &person.did, |person| {
        let began = person.on.editor.rendered();
        for step in 1..=120 {
            person.does_something();
            // `ODDSNAP_EVERY` says after which one it went wrong.
            if step % 6 == 0 || std::env::var_os("ODDSNAP_EVERY").is_some() {
                person.is_shown_right();
            }
            if step % 60 == 0 {
                person.goes_back(&began);
                person.is_shown_right();
            }
        }
    });
}
