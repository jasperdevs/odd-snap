//! The capture screen with drawing on it. The board is only made once something is drawn, so a capture without
//! drawings starts as fast as before.

use crate::board::{Board, Change as Drawn, Cursor, Mouse, MouseButton, Options, What, Wish};
use crate::last_window::LastWindow;
use crate::{keys, toolset};
use oddsnap_core::bar::{Action, Bar};
use oddsnap_core::capture::{self, CaptureScreen, Key, Looks, Outcome};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::icons::IconCache;
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, Look};
use oddsnap_core::readable::{name_and_key, Readable};
use oddsnap_core::region::Region;
use oddsnap_core::tools::{Kind, ALL};
use oddsnap_drawing::{Document, Modifiers};
use serde_json::Value;
use std::sync::Arc;

/// What is needed for drawing, once it starts.
pub type Make = Box<dyn Fn() -> Options>;

#[derive(Clone, Debug, Default, PartialEq)]
#[must_use = "something would not be drawn again"]
pub struct Step {
    pub redraw: Rect,
    /// The capture is over.
    pub outcome: Option<Outcome>,
    pub want: Option<Want>,
    /// False for a key that means nothing here. After one that does, its letter is not typed.
    pub taken: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    CopyText(String),
    /// Give the text of the clipboard to `text`.
    PasteText,
}

impl From<capture::Change> for Step {
    fn from(change: capture::Change) -> Self {
        Self { redraw: change.redraw, outcome: change.outcome, want: None, taken: true }
    }
}

impl Step {
    fn and(mut self, other: Self) -> Self {
        self.redraw = self.redraw.union(other.redraw);
        self.outcome = self.outcome.or(other.outcome);
        self.want = self.want.or(other.want);
        self.taken |= other.taken;
        self
    }
}

pub struct CaptureBoard {
    screen: CaptureScreen,
    /// The screen as it was, without drawings.
    frozen: Arc<Image>,
    board: Option<Board>,
    make: Make,
    look: Look,
    seed: i32,
    right_is_down: bool,
    /// What the last `draw` left in which window.
    shown: Option<Looks>,
    window: LastWindow,
    /// What changed since then and was not drawn.
    due: Region,
    drawn: Region,
}

impl CaptureBoard {
    /// `color` is the one that was chosen last. The bar shows it before anything is drawn.
    pub fn new(mut screen: CaptureScreen, frozen: Image, look: Look, seed: i32, color: Color, make: Make) -> Self {
        let _ = screen.set_color(color);
        Self { screen, frozen: Arc::new(frozen), board: None, make, look, seed, right_is_down: false, shown: None, window: LastWindow::default(), due: Region::default(), drawn: Region::default() }
    }

    pub fn screen(&self) -> &CaptureScreen {
        &self.screen
    }

    /// For what has nothing to do with drawing.
    pub fn with_screen(&mut self, act: impl FnOnce(&mut CaptureScreen) -> capture::Change) -> Step {
        act(&mut self.screen).into()
    }

    /// The windows below, once they are known.
    pub fn set_windows(&mut self, windows: Vec<capture::Window>) {
        self.screen.set_windows(windows);
    }

    pub fn bar(&self) -> &Bar {
        self.screen.bar()
    }

    /// The screen with everything that is drawn on it.
    pub fn picture(&self) -> &Image {
        self.board.as_ref().map_or(&self.frozen, Board::picture)
    }

    /// Without drawings.
    pub fn frozen(&self) -> &Image {
        &self.frozen
    }

    /// The part with its drawings apart. None when nothing was drawn there.
    pub fn document(&self, part: Rect) -> Option<Document> {
        let board = self.board.as_ref()?;
        board.with_fonts(|fonts| board.drawings.document_of(part, &board.view, fonts))
    }

    /// The settings to write when it is over.
    pub fn settings(&self) -> Vec<(&'static str, Value)> {
        self.board.as_ref().map(Board::settings).unwrap_or_default()
    }

    /// Before the picture is used. What is still typed belongs to it.
    pub fn finish(&mut self) {
        if let Some(board) = &mut self.board {
            let _ = board.finish();
        }
    }

    /// When it is the same window as the last time, only what really changed in `clip` is drawn. `drawn` says what that
    /// was.
    pub fn draw(&mut self, to: &mut [u32], icons: &mut IconCache, clip: Rect) {
        let clip = clip.intersect(Rect::new(0, 0, self.frozen.width, self.frozen.height));
        let of_board = self.board.as_mut().map(Board::take_due).unwrap_or_default();
        self.drawn = match &self.shown {
            Some(before) if self.window.is(to) => {
                let mut due = std::mem::take(&mut self.due);
                due.add_all(&self.screen.changed_since(before));
                due.add_all(&of_board);
                // What nobody asked for yet has to wait.
                if clip.union(due.bounds()) != clip {
                    self.due = due.clone();
                }
                // Whoever wants all of it, without such a change, has a new window at the same place.
                let all = Rect::new(0, 0, self.frozen.width, self.frozen.height);
                if clip == all && due.bounds() != all { clip.into() } else { due.within(clip) }
            }
            _ => {
                self.due = Region::default();
                clip.into()
            }
        };
        self.shown = Some(self.screen.looks());
        let rows = self.drawn.rows();
        let picture = self.board.as_ref().map_or(&*self.frozen, Board::picture);
        self.screen.draw_rows(&picture.pixels, to, icons, &rows);
        if let Some(board) = &mut self.board {
            board.draw(to, self.frozen.width, self.frozen.height, &rows);
        }
        self.screen.draw_menu(to, icons, &rows);
        self.window.keep(to);
    }

    /// What `draw` changed last.
    pub fn drawn(&self) -> &Region {
        &self.drawn
    }

    /// The buttons that can be used now, for a screen reader.
    pub fn readable(&self) -> Vec<Readable> {
        let one = |(name, place, is_on): (String, Rect, bool)| {
            let (name, shortcut) = name_and_key(&name);
            Readable { name: name.to_owned(), shortcut: shortcut.to_owned(), place, is_on, ..Readable::default() }
        };
        let of_text = self.board.as_ref().map(Board::readable).unwrap_or_default();
        self.screen.readable().into_iter().chain(of_text.into_iter().map(one)).collect()
    }

    pub fn cursor(&self) -> Cursor {
        let drawn = self.board.as_ref().filter(|_| !self.screen.is_choosing() && !self.screen.has_menu()).and_then(Board::cursor);
        drawn.unwrap_or(match self.screen.cursor() {
            capture::Cursor::Cross => Cursor::Cross,
            capture::Cursor::Arrow => Cursor::Arrow,
            capture::Cursor::Hand => Cursor::Hand,
            capture::Cursor::Move => Cursor::Move,
            capture::Cursor::Sideways => Cursor::Sideways,
            capture::Cursor::UpAndDown => Cursor::UpAndDown,
            capture::Cursor::Falling => Cursor::Falling,
            capture::Cursor::Rising => Cursor::Rising,
        })
    }

    // Drawing

    fn board(&mut self) -> &mut Board {
        let (frozen, look, seed) = (&self.frozen, self.look, self.seed);
        let (screen, tool) = (&self.screen, self.screen.tool());
        let make = &self.make;
        self.board.get_or_insert_with(|| {
            let mut board = Board::new(frozen.clone(), Rect::new(0, 0, frozen.width, frozen.height), look, make(), seed);
            // Nothing is drawn on it yet.
            let _ = place_bar(&mut board, screen);
            let _ = board.choose_tool(tool);
            board
        })
    }

    /// The bar shows the tool and the color of the board.
    fn follow(&mut self, change: Drawn) -> Step {
        let mut step = Step { redraw: change.redraw, taken: change.taken, ..Step::default() };
        match change.wish {
            Some(Wish::Cancel) => return step.and(self.cancel()),
            Some(Wish::CopyText(text)) => step.want = Some(Want::CopyText(text)),
            Some(Wish::PasteText) => step.want = Some(Want::PasteText),
            // The tool is shown below, and there are only menus in the editor.
            Some(Wish::Tool(_) | Wish::Menu(_) | Wish::PictureMenu(_)) | None => {}
        }
        let Some((tool, color)) = self.board.as_ref().map(|board| (board.tool(), board.color())) else { return step };
        if tool != self.screen.tool() {
            step = step.and(self.screen.choose_tool(tool).into());
        }
        let colored = self.screen.set_color(color);
        step.redraw = step.redraw.union(colored.redraw);
        step
    }

    fn on_board(&mut self, act: impl FnOnce(&mut Board) -> Drawn) -> Step {
        match self.board.as_mut().map(act) {
            Some(change) => self.follow(change),
            None => Step::default(),
        }
    }

    /// From a menu or a shortcut.
    pub fn choose_tool(&mut self, id: &str) -> Step {
        let step = Step::from(self.screen.choose_tool(id));
        // It stays while something is dragged.
        if step.outcome.is_some() || self.screen.tool() != id {
            return step;
        }
        step.and(self.show_tool(id))
    }

    fn show_tool(&mut self, id: &str) -> Step {
        let draws = ALL.iter().any(|tool| tool.id == id && tool.kind == Kind::Drawing);
        if draws {
            // The first time it is chosen by being made.
            if self.board.is_none() {
                let change = self.board().tick(0);
                let all = Rect::new(0, 0, self.frozen.width, self.frozen.height);
                return self.follow(Drawn { redraw: all, ..change });
            }
        }
        self.on_board(|board| board.choose_tool(id))
    }

    pub fn cancel(&mut self) -> Step {
        self.screen.cancel().into()
    }

    // The mouse

    /// Something else got it in the middle of a drag.
    pub fn let_go(&mut self) -> Step {
        self.right_is_down = false;
        let draws = self.board.is_some() && !self.screen.is_choosing() && !self.screen.has_menu();
        match self.screen.pointer().filter(|_| draws) {
            Some(at) => {
                let step = self.on_board(|board| board.mouse(Mouse { what: What::Release(MouseButton::Left), at, held: Modifiers::default(), pen: false, now: 0 }));
                // It can have been a button of the bar.
                step.and(self.screen.let_go().into())
            }
            None => self.screen.let_go().into(),
        }
    }

    pub fn mouse(&mut self, mouse: Mouse) -> Step {
        let shifted = Step { taken: false, ..self.screen.set_shift(mouse.held.shift).into() };
        shifted.and(self.pointed(mouse))
    }

    fn pointed(&mut self, mouse: Mouse) -> Step {
        let p = mouse.at;
        // While the menu is open, nothing else gets the mouse.
        let has_menu = self.screen.has_menu();
        let draws = self.board.is_some() && !self.screen.is_choosing() && !has_menu;
        match mouse.what {
            What::Move => {
                let before = self.screen.bar().area;
                let mut step = Step::from(self.screen.pointer_moved(p));
                if self.screen.bar().area != before {
                    let screen = &self.screen;
                    let is_other = screen.look().scale != self.look.scale;
                    self.look = screen.look();
                    if let Some(change) = self.board.as_mut().filter(|_| is_other).map(|board| board.set_look(screen.look())) {
                        step = step.and(self.follow(change));
                    }
                    let screen = &self.screen;
                    if let Some(change) = self.board.as_mut().map(|board| place_bar(board, screen)) {
                        step = step.and(self.follow(change));
                    }
                }
                if draws { step.and(self.on_board(|board| board.mouse(mouse))) } else { step }
            }
            What::Press(MouseButton::Left, clicks) => {
                if draws && !self.screen.is_over_bar(p) {
                    let step = self.on_board(|board| board.mouse(mouse));
                    if step.taken {
                        return step;
                    }
                    return step.and(self.press(p, clicks));
                }
                self.press(p, clicks)
            }
            What::Release(MouseButton::Left) => {
                let step = if draws { self.on_board(|board| board.mouse(mouse)) } else { Step::default() };
                let step = step.and(self.screen.pointer_released(p).into());
                self.act_on_button(step)
            }
            // It chooses there as well, when it is let go.
            What::Press(MouseButton::Right, _) if self.screen.is_over_menu(p) => Step::default(),
            What::Release(MouseButton::Right) if has_menu => {
                let step = self.screen.pointer_released(p).into();
                self.act_on_button(step)
            }
            What::Press(MouseButton::Right, _) if has_menu => self.screen.close_menu().into(),
            What::Press(MouseButton::Right, _) if draws => self.on_board(|board| board.mouse(mouse)),
            What::Press(MouseButton::Right, _) => {
                self.right_is_down = self.screen.right_button_cancels();
                Step::default()
            }
            What::Release(MouseButton::Right) if std::mem::take(&mut self.right_is_down) => self.cancel(),
            What::Release(MouseButton::Right) if draws => self.on_board(|board| board.mouse(mouse)),
            What::Wheel(away) => {
                let step = if draws { self.on_board(|board| board.mouse(mouse)) } else { Step::default() };
                if step.taken { step } else { step.and(self.screen.wheel(away, p).into()) }
            }
            What::Leave => {
                let step = Step::from(self.screen.pointer_left());
                if draws { step.and(self.on_board(|board| board.mouse(mouse))) } else { step }
            }
            _ => Step::default(),
        }
    }

    /// Does what was chosen on the bar or in its menu.
    fn act_on_button(&mut self, step: Step) -> Step {
        if step.outcome.is_some() {
            return step;
        }
        match self.screen.take_pressed() {
            Some(Action::Tool(tool)) => step.and(self.show_tool(tool.id)),
            Some(Action::Color) => {
                self.board();
                step.and(self.on_board(Board::toggle_colors))
            }
            // Only one thing is open at a time.
            Some(Action::More) => step.and(self.on_board(Board::close_popups)),
            _ => step,
        }
    }

    fn press(&mut self, p: Point, clicks: u32) -> Step {
        if clicks == 2 { self.screen.pointer_pressed_twice(p) } else { self.screen.pointer_pressed(p) }.into()
    }

    // Keys and letters

    pub fn key(&mut self, code: u32, held: Modifiers, now: u64) -> Step {
        if code == keys::ESCAPE {
            return self.cancel();
        }
        let shifted = Step { taken: false, ..self.screen.set_shift(held.shift).into() };
        shifted.and(self.pressed_key(code, held, now))
    }

    fn pressed_key(&mut self, code: u32, held: Modifiers, now: u64) -> Step {
        let has_menu = self.screen.has_menu();
        // The board can look different after a key that it does not take.
        let mut before = Step::default();
        // An area that is being changed is taken or not, and no letter is a tool then.
        if !self.screen.has_prompt() && !self.screen.is_adjusting() {
            let step = match &self.board {
                Some(_) if !self.screen.is_choosing() && !has_menu => self.on_board(|board| board.key(code, held, now)),
                _ => {
                    let options = (self.make)();
                    match toolset::find(&options.tools, &options.shortcuts, code, held, false) {
                        Some(tool) => self.choose_tool(tool.id),
                        None => Step::default(),
                    }
                }
            };
            if step.taken || self.wants_text() && !has_menu {
                return step;
            }
            before = step;
        }
        let key = match code {
            keys::ENTER => Key::Enter,
            keys::LEFT => Key::Left,
            keys::UP => Key::Up,
            keys::RIGHT => Key::Right,
            keys::DOWN => Key::Down,
            keys::TAB => Key::Tab,
            keys::HOME if has_menu => Key::Home,
            keys::END if has_menu => Key::End,
            keys::SPACE if has_menu => Key::Space,
            _ => return Step { taken: has_menu, ..before },
        };
        let step = before.and(self.screen.key(key).into());
        if has_menu { self.act_on_button(step) } else { step }
    }

    /// Letters go somewhere now.
    pub fn wants_text(&self) -> bool {
        self.board.as_ref().is_some_and(Board::wants_text)
    }

    pub fn caret_area(&self) -> Option<Rect> {
        self.board.as_ref()?.caret_area()
    }

    pub fn text(&mut self, text: &str) -> Step {
        self.on_board(|board| board.text(text))
    }

    pub fn compose(&mut self, text: &str, caret: usize) -> Step {
        self.on_board(|board| board.compose(text, caret))
    }

    pub fn tick(&mut self, now: u64) -> Step {
        self.on_board(|board| board.tick(now))
    }

    pub fn next_tick(&self) -> Option<u64> {
        self.board.as_ref()?.next_tick()
    }
}

/// Where the popups of the board open.
fn place_bar(board: &mut Board, screen: &CaptureScreen) -> Drawn {
    let bar = screen.bar();
    let color = bar.buttons.iter().find(|(action, _)| *action == Action::Color).map_or(Rect::EMPTY, |(_, place)| *place);
    board.set_bar(bar.area, bar.side, color, screen.work())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anything::{tries, Dice, SOME_KEYS, WORDS};
    use crate::tests::{look, options};
    use oddsnap_core::bar::Side;
    use oddsnap_core::capture::CenterShape;
    use oddsnap_core::tools::PINNED;
    use oddsnap_drawing::Kind as Drawing;

    const NONE: Modifiers = Modifiers { shift: false, ctrl: false, alt: false };
    const CTRL: Modifiers = Modifiers { ctrl: true, ..NONE };

    struct Rig {
        capture: CaptureBoard,
        shown: Vec<u32>,
        icons: IconCache,
        now: u64,
        times: u32,
    }

    impl Rig {
        fn new() -> Self {
            let (width, height) = (1200, 700);
            let pixels = (0..width * height).map(|i| 0xFF00_0000 | (i % width) as u32 | ((i / width) as u32) << 8).collect();
            let all = Rect::new(0, 0, width, height);
            let own = options(false);
            let bar = Bar::new(&ALL, &PINNED, all, oddsnap_core::bar::Side::Top, &look(true));
            let how = capture::Options { magnifier: false, guides: false, center_shape: CenterShape::Free, monitors: vec![all], works: vec![], looks: vec![], origin: Point { x: 0, y: 0 }, right_to_left: false, adjust: None, prompt: None };
            let screen = CaptureScreen::new(width, height, bar, look(true), how, own.fonts.clone());
            let make = Box::new(|| options(false));
            let mut on = Self {
                capture: CaptureBoard::new(screen, Image { pixels, width, height }, look(true), 1, Color::rgb(0, 0, 255), make),
                shown: vec![0; (width * height) as usize],
                icons: IconCache::default(),
                now: 0,
                times: 0,
            };
            on.show(Step { redraw: all, ..Step::default() });
            on
        }

        /// What a window would do, and that nothing was forgotten.
        fn show(&mut self, step: Step) -> Step {
            if step.outcome.is_some() {
                return step;
            }
            if !step.redraw.is_empty() {
                self.capture.draw(&mut self.shown, &mut self.icons, step.redraw);
            }
            // After drawing in another window it starts anew, so mostly it only goes on.
            self.times += 1;
            if !self.times.is_multiple_of(4) {
                return step;
            }
            let mut all = vec![0; self.shown.len()];
            self.capture.draw(&mut all, &mut self.icons, Rect::new(0, 0, 1200, 700));
            let mut wrong = Rect::EMPTY;
            // The caret of a text gets lighter and darker in small steps.
            let differs = |a: u32, b: u32| a != b && a.to_le_bytes().iter().zip(b.to_le_bytes()).any(|(a, b)| a.abs_diff(b) > 9);
            for i in (0..all.len()).filter(|i| differs(all[*i], self.shown[*i])) {
                wrong = wrong.union(Rect::new(i as i32 % 1200, i as i32 / 1200, 1, 1));
            }
            assert!(wrong.is_empty(), "{wrong:?} was not drawn again, only {:?}. {}, {:?}, choosing {}", step.redraw, self.capture.screen.tool(), self.capture.board.is_some(), self.capture.screen.is_choosing());
            step
        }

        fn mouse(&mut self, what: What, x: i32, y: i32) -> Step {
            self.now += 1000;
            let step = self.capture.mouse(Mouse { what, at: Point { x, y }, held: NONE, pen: false, now: self.now });
            self.show(step)
        }

        fn drag(&mut self, from: (i32, i32), to: (i32, i32)) -> Step {
            self.mouse(What::Move, from.0, from.1);
            self.mouse(What::Press(MouseButton::Left, 1), from.0, from.1);
            self.mouse(What::Move, (from.0 + to.0) / 2, (from.1 + to.1) / 2);
            self.mouse(What::Move, to.0, to.1);
            self.mouse(What::Release(MouseButton::Left), to.0, to.1)
        }

        fn click(&mut self, action: impl Fn(&Action) -> bool) -> Step {
            let button = self.capture.bar().buttons.iter().find(|(one, _)| action(one)).unwrap().1;
            self.drag((button.x + 5, button.y + 5), (button.x + 6, button.y + 6))
        }

        fn key(&mut self, code: u32, held: Modifiers) -> Step {
            self.now += 1000;
            let step = self.capture.key(code, held, self.now);
            self.show(step)
        }

        fn count(&self) -> usize {
            self.capture.board.as_ref().map_or(0, |board| board.drawings().list().len())
        }
    }

    #[test]
    fn a_plain_capture_needs_no_board() {
        let mut on = Rig::new();
        let step = on.drag((100, 200), (400, 500));
        assert_eq!(step.outcome, Some(Outcome::Area(Rect::new(100, 200, 300, 300))));
        assert!(on.capture.board.is_none() && on.capture.settings().is_empty());
        assert_eq!(on.capture.document(Rect::new(0, 0, 1200, 700)), None);
    }

    #[test]
    fn the_bar_shows_the_last_color_before_anything_is_drawn() {
        let on = Rig::new();
        let place = on.capture.bar().buttons.iter().find(|(action, _)| *action == Action::Color).unwrap().1;
        assert!(on.capture.board.is_none());
        let middle = (place.y + place.h / 2) * 1200 + place.x + place.w / 2;
        assert_eq!(on.shown[middle as usize] & 0xFF_FFFF, 0x0000FF);
    }

    #[test]
    fn what_is_drawn_is_in_the_capture_and_can_be_changed_later() {
        let mut on = Rig::new();
        on.click(|action| matches!(action, Action::Tool(tool) if tool.id == "rectShape"));
        assert_eq!(on.capture.screen().tool(), "rectShape");
        assert_eq!(on.drag((200, 200), (300, 300)).outcome, None);
        assert_eq!(on.count(), 1);
        // Enter goes back to choosing an area.
        assert!(on.key(keys::ENTER, NONE).taken);
        assert_eq!(on.capture.screen().tool(), "rect");
        let step = on.drag((150, 150), (500, 450));
        let area = Rect::new(150, 150, 350, 300);
        assert_eq!(step.outcome, Some(Outcome::Area(area)));
        on.capture.finish();
        assert!(on.capture.picture() != on.capture.frozen());
        let document = on.capture.document(area).unwrap();
        assert_eq!((document.picture.image.width, document.drawings.len()), (350, 1));
        assert!(matches!(document.drawings[0].kind, Drawing::Rectangle { .. }), "{:?}", document.drawings[0].kind);
        assert_eq!(on.capture.document(Rect::new(700, 500, 100, 100)), None);
        assert!(!on.capture.settings().is_empty());
    }

    #[test]
    fn letters_choose_tools_and_are_typed_in_a_text() {
        let mut on = Rig::new();
        assert!(!on.key(u32::from('C'), NONE).taken);
        assert!(on.capture.board.is_none());
        assert!(on.key(u32::from('T'), NONE).taken);
        assert_eq!(on.capture.screen().tool(), "text");
        on.mouse(What::Move, 400, 300);
        on.mouse(What::Press(MouseButton::Left, 1), 400, 300);
        on.mouse(What::Release(MouseButton::Left), 400, 300);
        assert!(on.capture.wants_text() && on.capture.caret_area().is_some());
        // Now it is a letter.
        assert!(!on.key(u32::from('A'), NONE).taken);
        let step = on.capture.text("A");
        on.show(step);
        assert_eq!(on.capture.screen().tool(), "text");
        on.key(keys::ENTER, NONE);
        assert_eq!(on.count(), 1);
        assert!(on.key(keys::Z, CTRL).taken);
        assert_eq!(on.count(), 0);
        assert_eq!(on.key(keys::ESCAPE, NONE).outcome, Some(Outcome::Cancelled));
    }

    #[test]
    fn the_color_button_opens_the_colors_and_the_right_button_cancels() {
        let mut on = Rig::new();
        on.click(|action| *action == Action::Color);
        let popup = on.capture.board.as_ref().unwrap().popup_area();
        assert!(!popup.is_empty());
        // Beside it, it only closes, and an area can be chosen right away.
        let step = on.drag((100, 600), (300, 690));
        assert_eq!(step.outcome, Some(Outcome::Area(Rect::new(100, 600, 200, 90))));

        for draws in [false, true] {
            let mut on = Rig::new();
            if draws {
                on.key(u32::from('A'), NONE);
            }
            assert_eq!(on.mouse(What::Press(MouseButton::Right, 1), 600, 600).outcome, None);
            assert_eq!(on.mouse(What::Release(MouseButton::Right), 600, 600).outcome, Some(Outcome::Cancelled));
        }
    }

    #[test]
    fn the_menu_gets_the_keyboard_and_the_mouse_first() {
        let mut on = Rig::new();
        on.click(|action| *action == Action::Color);
        on.click(|action| *action == Action::More);
        let board = on.capture.board.as_ref().unwrap();
        assert!(on.capture.screen().has_menu() && board.popup_area().is_empty());
        // A letter chooses its tool, and one without a tool does nothing.
        assert!(on.key(u32::from('Q'), NONE).taken && on.capture.screen().has_menu());
        on.key(u32::from('L'), NONE);
        assert_eq!((on.capture.screen().tool(), on.capture.screen().has_menu()), ("line", false));
        // With a tool that draws, a click beside it draws nothing.
        on.click(|action| *action == Action::More);
        on.drag((600, 600), (700, 650));
        assert_eq!((on.count(), on.capture.screen().has_menu()), (0, false));
        // The right button closes it as well, and does not end the capture.
        on.click(|action| *action == Action::More);
        on.mouse(What::Press(MouseButton::Right, 1), 600, 600);
        assert_eq!(on.mouse(What::Release(MouseButton::Right), 600, 600).outcome, None);
        assert!(!on.capture.screen().has_menu());
        // On a row it chooses.
        on.click(|action| *action == Action::More);
        let row = on.capture.readable().into_iter().find(|button| button.name == "Circle").expect("it is not on the bar").middle();
        on.mouse(What::Move, row.x, row.y);
        on.mouse(What::Press(MouseButton::Right, 1), row.x, row.y);
        assert!(on.capture.screen().has_menu());
        on.mouse(What::Release(MouseButton::Right), row.x, row.y);
        assert_eq!((on.capture.screen().tool(), on.capture.screen().has_menu()), ("circleShape", false));
        on.click(|action| *action == Action::More);
        let row = on.capture.readable().into_iter().find(|button| button.name == "Circle").expect("it is not on the bar").middle();
        on.drag((row.x, row.y), (row.x, row.y));
        assert_eq!(on.capture.screen().tool(), "circleShape");
        on.drag((600, 600), (700, 650));
        assert_eq!(on.count(), 1);
        on.click(|action| *action == Action::More);
        assert_eq!(on.key(keys::ESCAPE, NONE).outcome, Some(Outcome::Cancelled));
    }

    #[test]
    fn a_letter_changes_the_tool_while_an_area_is_dragged() {
        let mut on = Rig::new();
        on.mouse(What::Move, 100, 300);
        on.mouse(What::Press(MouseButton::Left, 1), 100, 300);
        on.mouse(What::Move, 300, 500);
        assert!(on.key(u32::from('A'), NONE).taken);
        assert_eq!(on.mouse(What::Release(MouseButton::Left), 300, 500).outcome, None);
        assert_eq!((on.capture.screen().tool(), on.count()), ("arrow", 0));
    }

    #[test]
    fn a_text_can_be_changed_while_an_area_is_chosen() {
        let mut on = Rig::new();
        on.key(u32::from('T'), NONE);
        on.drag((400, 300), (401, 300));
        on.capture.text("some words");
        on.key(keys::ENTER, NONE);
        on.key(keys::ENTER, NONE);
        assert_eq!((on.capture.screen().tool(), on.count()), ("rect", 1));
        on.mouse(What::Press(MouseButton::Left, 2), 410, 310);
        on.mouse(What::Release(MouseButton::Left), 410, 310);
        assert_eq!((on.capture.screen().tool(), on.capture.wants_text()), ("text", true));
    }

    /// Somebody who does anything on the capture screen, one capture after the other.
    struct Person {
        on: Rig,
        dice: Dice,
        did: Vec<String>,
        at: Point,
        captures: usize,
    }

    impl Person {
        fn new(seed: u64) -> Self {
            let mut dice = Dice::new(seed);
            Self { on: Self::screen(&mut dice), dice, did: Vec::new(), at: Point::default(), captures: 0 }
        }

        fn screen(dice: &mut Dice) -> Rig {
            let mut on = Rig::new();
            let all = Rect::new(0, 0, 1200, 700);
            let bar = Bar::new(&ALL, &PINNED, all, *dice.one_of(&[Side::Top, Side::Bottom, Side::Left, Side::Right]), &look(true));
            let halves = vec![Rect::new(0, 0, 700, 700), Rect::new(700, 0, 500, 700)];
            let how = capture::Options {
                magnifier: dice.one_in(2),
                guides: dice.one_in(2),
                center_shape: CenterShape::Free,
                works: if dice.one_in(2) { halves.clone() } else { vec![] },
                monitors: if dice.one_in(2) { halves } else { vec![all] },
                looks: vec![],
                origin: Point { x: dice.between(-900, 900), y: 0 },
                right_to_left: dice.one_in(4),
                adjust: dice.one_in(3).then(|| ["Capture".into(), "Cancel".into()]),
                prompt: None,
            };
            let screen = CaptureScreen::new(1200, 700, bar, look(true), how, options(false).fonts.clone());
            let frozen = on.capture.frozen().clone();
            on.capture = CaptureBoard::new(screen, frozen, look(true), 1, Color::rgb(0, 0, 255), Box::new(|| options(false)));
            on.show(Step { redraw: all, ..Step::default() });
            on
        }

        fn follow(&mut self, step: Step) {
            // The caret of a text is lighter and darker all the time.
            let step = if self.on.capture.wants_text() && step.outcome.is_none() { step.and(Step { want: None, ..self.on.capture.tick(self.on.now) }) } else { step };
            let step = self.on.show(step);
            if let Some(outcome) = step.outcome {
                self.did.push(format!("{outcome:?}"));
                self.is_right(&outcome);
                self.on.capture.finish();
                assert_eq!(self.on.capture.picture().pixels.len(), 1200 * 700);
                self.captures += 1;
                self.on = Self::screen(&mut self.dice);
                self.did.push("another capture".into());
            } else if step.want == Some(Want::PasteText) {
                let text = *self.dice.one_of(&WORDS);
                let step = self.on.capture.text(text);
                self.follow(step);
            }
        }

        fn is_right(&self, outcome: &Outcome) {
            let all = Rect::new(0, 0, 1200, 700);
            let is_inside = |part: &Rect| !part.is_empty() && part.intersect(all) == *part;
            match outcome {
                Outcome::Area(part) | Outcome::Window(part) | Outcome::Use(_, part) | Outcome::Prepared(part, ..) => assert!(is_inside(part), "{outcome:?}"),
                Outcome::Color(at) => assert!(all.contains(*at), "{outcome:?}"),
                Outcome::Shape(line) => assert!(line.len() > 2, "{outcome:?}"),
                Outcome::Cancelled | Outcome::Start(_) => {}
            }
        }

        fn window(dice: &mut Dice) -> capture::Window {
            let area = Rect::new(dice.between(-100, 1100), dice.between(-100, 650), dice.between(1, 900), dice.between(1, 700));
            capture::Window { area: area.intersect(Rect::new(0, 0, 1200, 700)), can_be_taken: !dice.one_in(4) }
        }

        fn held(&mut self) -> Modifiers {
            Modifiers { shift: self.dice.one_in(4), ctrl: self.dice.one_in(6), alt: self.dice.one_in(20) }
        }

        fn somewhere(&mut self) -> Point {
            let all: Vec<Rect> = self.on.capture.readable().into_iter().map(|part| part.place).filter(|place| !place.is_empty()).collect();
            match self.dice.below(6) {
                0 | 1 if !all.is_empty() => {
                    let place = *self.dice.one_of(&all);
                    Point { x: self.dice.between(place.x, place.right()), y: self.dice.between(place.y, place.bottom()) }
                }
                2 => Point { x: self.at.x + self.dice.between(-9, 10), y: self.at.y + self.dice.between(-9, 10) },
                3 => Point { x: *self.dice.one_of(&[0, 1199, 600, -1, 1200]), y: *self.dice.one_of(&[0, 699, 350, -1, 700]) },
                _ => Point { x: self.dice.between(0, 1200), y: self.dice.between(0, 700) },
            }
        }

        fn mouse(&mut self, what: What, at: Point) {
            // The screen only gets a press that is on it, but the rest of a drag from anywhere.
            let at = if let What::Press(..) = what { Point { x: at.x.clamp(0, 1199), y: at.y.clamp(0, 699) } } else { at };
            self.on.now += self.dice.below(60) as u64;
            self.at = at;
            let mouse = Mouse { what, at, held: self.held(), pen: self.dice.one_in(15), now: self.on.now };
            self.did.push(format!("{mouse:?}"));
            let step = self.on.capture.mouse(mouse);
            self.follow(step);
        }

        fn key(&mut self) {
            // Esc ends it at once, so not too often.
            let code = *self.dice.one_of(&SOME_KEYS);
            if code == keys::ESCAPE && !self.dice.one_in(5) {
                return;
            }
            let held = self.held();
            self.on.now += 30;
            self.did.push(format!("key {code:#x} {held:?}"));
            let step = self.on.capture.key(code, held, self.on.now);
            self.follow(step);
        }

        fn does_something(&mut self) {
            match self.dice.below(20) {
                0..=6 => {
                    let (from, to) = (self.somewhere(), self.somewhere());
                    let button = if self.dice.one_in(8) { MouseButton::Right } else { MouseButton::Left };
                    self.mouse(What::Move, from);
                    self.mouse(What::Press(button, 1), from);
                    for step in 1..=self.dice.below(6) as i32 {
                        self.mouse(What::Move, Point { x: from.x + (to.x - from.x) * step / 5, y: from.y + (to.y - from.y) * step / 5 });
                        if self.dice.one_in(12) {
                            self.key();
                        }
                    }
                    if self.dice.one_in(25) {
                        self.did.push("let go".into());
                        let step = self.on.capture.let_go();
                        self.follow(step);
                    } else {
                        self.mouse(What::Release(button), to);
                    }
                }
                7..=9 => {
                    let at = self.somewhere();
                    self.mouse(What::Move, at);
                    for time in 1..=*self.dice.one_of(&[1, 1, 2, 3]) {
                        self.mouse(What::Press(MouseButton::Left, time), at);
                        self.mouse(What::Release(MouseButton::Left), at);
                    }
                }
                10..=13 => self.key(),
                14 => {
                    let text = *self.dice.one_of(&WORDS);
                    self.did.push(format!("text {text:?}"));
                    let step = if self.dice.one_in(5) { self.on.capture.compose(text, 1) } else { self.on.capture.text(text) };
                    self.follow(step);
                }
                15 => {
                    let (at, away) = (self.somewhere(), self.dice.one_in(2));
                    self.mouse(What::Wheel(away), at);
                }
                16 => {
                    self.on.now += self.dice.below(1500) as u64;
                    self.did.push(format!("tick {}", self.on.now));
                    let step = self.on.capture.tick(self.on.now);
                    self.follow(step);
                }
                17 => self.mouse(What::Leave, self.at),
                18 => {
                    let tool = self.dice.one_of(&ALL).id;
                    self.did.push(format!("tool {tool}"));
                    let step = self.on.capture.choose_tool(tool);
                    self.follow(step);
                }
                _ => {
                    self.did.push("windows".into());
                    let windows = (0..self.dice.below(5)).map(|_| Self::window(&mut self.dice)).collect();
                    self.on.capture.set_windows(windows);
                }
            }
        }
    }

    #[test]
    fn a_capture_in_any_order() {
        tries(3, Person::new, |person| &person.did, |person| (0..150).for_each(|_| person.does_something()));
    }
}
