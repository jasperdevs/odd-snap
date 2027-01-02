//! What the board and the editor do, with boxes in place of letters. Without any window.

use crate::board::{Board, Cursor, Mouse, MouseButton, Options, SharedFonts, What, Wish, Words};
use crate::editor::{fit_zoom, opening_size, Ask, Background, Change, Editor, Settings};
use crate::{keys, line, toolset, Button, Choices};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, Look};
use oddsnap_core::key_names::Style as System;
use oddsnap_core::text::{Boxes, Fonts, Mask, Style};
use oddsnap_core::tools::ALL;
use oddsnap_drawing::{Document, Kind, Modifiers, Tool};
use serde_json::json;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

mod anything;
mod damaged;

const NONE: Modifiers = Modifiers { shift: false, ctrl: false, alt: false };
const CTRL: Modifiers = Modifiers { ctrl: true, ..NONE };
const SHIFT: Modifiers = Modifiers { shift: true, ..NONE };
const LEFT: MouseButton = MouseButton::Left;

pub(crate) fn look(dark: bool) -> Look {
    Look::new(dark, Color::rgb(76, 194, 255), 1.0)
}

pub(crate) fn options(in_editor: bool) -> Options {
    let fonts: SharedFonts = Rc::new(RefCell::new(Boxes));
    let words: Words = Rc::new(str::to_owned);
    Options { tools: ALL.to_vec(), shortcuts: toolset::shortcuts(&json!({})), choices: Choices::read(&json!({}), &["Segoe UI".into()]), in_editor, ui_scale: 1.0, fonts, words }
}

/// Boxes too, but those of Hebrew go from the right to the left.
pub(crate) struct Hebrew;

impl Fonts for Hebrew {
    fn measure(&mut self, text: &str, style: &Style) -> (i32, i32) {
        Boxes.measure(text, style)
    }

    fn draw(&mut self, text: &str, style: &Style) -> Mask {
        Boxes.draw(text, style)
    }

    fn carets(&mut self, line: &str, style: &Style) -> Vec<i32> {
        line::carets(&self.edges(line, style))
    }

    fn edges(&mut self, line: &str, style: &Style) -> Vec<(i32, i32)> {
        let is_hebrew = |c: &char| ('\u{590}'..='\u{5FF}').contains(c);
        let letters: Vec<char> = line.chars().collect();
        let mut edges = Boxes.edges(line, style);
        let mut at = 0;
        for part in letters.chunk_by(|a, b| is_hebrew(a) == is_hebrew(b)) {
            let range = at..at + part.len();
            at = range.end;
            if is_hebrew(&part[0]) {
                edges[range.clone()].reverse();
                edges[range].iter_mut().for_each(|edge| *edge = (edge.1, edge.0));
            }
        }
        edges
    }

    fn emoji(&mut self, emoji: &str, size: i32) -> Option<Image> {
        Boxes.emoji(emoji, size)
    }

    fn families(&mut self) -> Vec<String> {
        Boxes.families()
    }
}

fn picture(width: i32, height: i32) -> Image {
    let pixel = |x: i32, y: i32| 0xFF00_0000 | ((x * 7 % 256) << 16 | (y * 5 % 256) << 8 | (x * y % 256)) as u32;
    Image { pixels: (0..height).flat_map(|y| (0..width).map(move |x| pixel(x, y))).collect(), width, height }
}

fn mouse(what: What, x: i32, y: i32, held: Modifiers) -> Mouse {
    Mouse { what, at: Point { x, y }, held, pen: false, now: 5000 }
}

/// An editor whose window is only drawn where it says that it changed.
struct Rig {
    editor: Editor,
    size: (i32, i32),
    window: Vec<u32>,
    asked: Option<Ask>,
}

impl Rig {
    fn new(width: i32, height: i32) -> Self {
        Self::open(Document::new(picture(width, height), Vec::new()), (1000, 700))
    }

    fn open(document: Document, size: (i32, i32)) -> Self {
        let settings = Settings { options: options(true), look: look(true), has_contrast: false, can_save_as_new: true, can_restore: true };
        let editor = Editor::new(document, size, settings, 3);
        let mut rig = Self { editor, size, window: vec![0; (size.0 * size.1) as usize], asked: None };
        rig.editor.draw(&mut rig.window, Rect::new(0, 0, size.0, size.1));
        rig
    }

    fn follow(&mut self, change: Change) -> &mut Self {
        self.asked = change.ask;
        self.editor.draw(&mut self.window, change.redraw);
        self
    }

    fn everything(&mut self) -> Vec<u32> {
        let mut all = vec![0; self.window.len()];
        self.editor.renew(self.editor.room);
        self.editor.draw(&mut all, Rect::new(0, 0, self.size.0, self.size.1));
        all
    }

    fn mouse(&mut self, what: What, x: i32, y: i32, held: Modifiers) -> &mut Self {
        let change = self.editor.mouse(mouse(what, x, y, held));
        self.follow(change)
    }

    fn drag(&mut self, from: (i32, i32), to: (i32, i32)) -> &mut Self {
        self.mouse(What::Move, from.0, from.1, NONE).mouse(What::Press(LEFT, 1), from.0, from.1, NONE);
        self.mouse(What::Move, to.0, to.1, NONE).mouse(What::Release(LEFT), to.0, to.1, NONE)
    }

    fn key(&mut self, code: u32, held: Modifiers) -> &mut Self {
        let change = self.editor.key(code, held, 5000);
        self.follow(change)
    }

    fn letter(&mut self, letter: char) -> &mut Self {
        self.key(u32::from(letter), NONE)
    }

    fn click_button(&mut self, name: &str) -> &mut Self {
        let place = self.editor.readable().into_iter().find(|(label, ..)| label == name).unwrap_or_else(|| panic!("no {name}")).1;
        let at = (place.x + place.w / 2, place.y + place.h / 2);
        self.drag(at, at)
    }

    fn count(&self) -> usize {
        self.editor.board().drawings().list().len()
    }

    fn size_now(&self) -> (i32, i32) {
        let real = self.editor.rendered();
        (real.width, real.height)
    }

    /// The left top of the picture in the window.
    fn start(&self) -> (i32, i32) {
        let at = self.editor.board.sight.at;
        (at.0 as i32, at.1 as i32)
    }
}

// The view

#[test]
fn the_whole_picture_is_shown_but_never_larger_than_it_is() {
    for (room, zoom) in [((400.0, 300.0), 2.0), ((100.0, 300.0), 0.5), ((4000.0, 3000.0), 4.0), ((201.0, 150.0), 1.0)] {
        assert_eq!(fit_zoom((200, 150), 4.0, room), zoom, "{room:?}");
    }
}

#[test]
fn the_window_opens_around_the_picture() {
    let options = options(true);
    let size = |picture, screen| opening_size(picture, screen, 30, &look(true), &options.fonts, &options.words);
    let (small, large) = (size((100, 50), (1920, 1040)), size((8000, 6000), (1920, 1040)));
    assert_eq!((small.0 >= 940, small.1), (true, 260 + 24 + 16 + 44 + 24 + 64));
    assert_eq!(large.1, (1040.0 * 0.94) as i32 - 30);
    assert!(large.0 <= (1920.0 * 0.92) as i32);
    // Too narrow for its buttons: as wide as the screen at most.
    assert!(size((100, 50), (600, 500)).0 <= 600);
}

#[test]
fn zooming_keeps_the_point_under_the_pointer() {
    let mut on = Rig::new(3000, 1500);
    let fit = on.editor.percent();
    let p = Point { x: 300, y: 300 };
    let before = on.editor.board.real_point(p);
    on.mouse(What::Wheel(true), p.x, p.y, NONE).mouse(What::Wheel(true), p.x, p.y, NONE);
    let after = on.editor.board.real_point(p);
    assert!((before.x - after.x).abs() <= 2 && (before.y - after.y).abs() <= 2, "{before:?} {after:?}");
    assert!(on.editor.percent() > fit);
    on.key(keys::ZERO, CTRL);
    assert_eq!(on.editor.percent(), fit);
    // Zooming out stops there.
    on.key(keys::MINUS, CTRL);
    assert_eq!(on.editor.percent(), fit);
    for _ in 0..40 {
        on.key(keys::PLUS, CTRL);
    }
    let change = on.editor.press_button(Button::ZoomIn);
    assert_eq!(change, Change::default());
}

#[test]
fn space_moves_the_picture_only_when_zoomed_in() {
    let mut on = Rig::new(800, 500);
    on.key(keys::SPACE, NONE).drag((400, 300), (450, 320));
    assert_eq!(on.count(), 1);
    on.key(keys::PLUS, CTRL).key(keys::PLUS, CTRL).key(keys::PLUS, CTRL);
    let before = on.start();
    on.drag((400, 300), (450, 320));
    assert_eq!((on.count(), on.start()), (1, (before.0 + 50, before.1 + 20)));
    on.editor.key_up(keys::SPACE);
    on.drag((600, 500), (650, 520));
    assert_eq!(on.count(), 2);
    let before = on.start();
    on.mouse(What::Press(MouseButton::Middle, 1), 400, 300, NONE).mouse(What::Move, 390, 300, NONE);
    assert_eq!((on.start().0, on.editor.cursor()), (before.0 - 10, Cursor::Move));
    on.mouse(What::Release(MouseButton::Middle), 390, 300, NONE);
}

#[test]
fn another_window_size_shows_the_whole_picture_again() {
    let mut on = Rig::new(800, 500);
    assert_eq!(on.editor.percent(), 100);
    on.editor.resize(700, 500);
    assert!(on.editor.percent() < 100);
    on.editor.resize(1000, 700);
    assert_eq!(on.editor.percent(), 100);
}

/// Only what is said to have changed is drawn again. That has to look as if all of it was.
#[test]
fn what_is_shown_is_what_a_full_repaint_shows() {
    let mut number = 11u32;
    let mut next = |to: i32| {
        number = number.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (number >> 8) as i32 % to
    };
    for (size, zooms) in [((800, 500), 0), ((800, 500), 2), ((1500, 900), 0), ((1500, 900), 2)] {
        let mut on = Rig::new(size.0, size.1);
        for _ in 0..zooms {
            on.mouse(What::Wheel(true), 500, 300, NONE);
        }
        let tools: Vec<char> = "VARJLOTNMHXBSGEKUDC".chars().collect();
        for step in 0..12 {
            let tool = tools[next(tools.len() as i32) as usize];
            on.letter(tool);
            if tool == 'M' {
                on.key(keys::ESCAPE, NONE);
            }
            let from = (next(900) + 50, next(480) + 90);
            let to = (from.0 + next(240) - 120, from.1 + next(200) - 100);
            on.mouse(What::Move, from.0, from.1, NONE).mouse(What::Press(LEFT, 1), from.0, from.1, NONE);
            on.mouse(What::Move, (from.0 + to.0) / 2, to.1, NONE).mouse(What::Move, to.0, to.1, NONE);
            let all = on.everything();
            assert!(on.window == all, "while dragging {tool} in step {step} of {size:?} {zooms}");
            on.mouse(What::Release(LEFT), to.0, to.1, NONE);
            if tool == 'T' {
                let change = on.editor.text("text");
                on.follow(change);
            }
            if step % 7 == 6 {
                on.key(keys::Z, CTRL);
            }
            let all = on.everything();
            assert!(on.window == all, "after {tool} in step {step} of {size:?} {zooms}");
        }
    }
}

#[test]
fn drawing_does_not_paint_everything_again() {
    let mut on = Rig::new(1900, 1200);
    on.mouse(What::Move, 300, 300, NONE).mouse(What::Press(LEFT, 1), 300, 300, NONE);
    let change = on.editor.mouse(mouse(What::Move, 340, 320, NONE));
    assert!(change.redraw.w < 300 && change.redraw.h < 300, "{:?}", change.redraw);
    let change = on.editor.mouse(mouse(What::Move, 340, 320, NONE));
    assert_eq!(change.redraw, Rect::EMPTY);
}

/// How long a move of the mouse takes with a large picture. `cargo test --release -p oddsnap-editor -- --ignored --nocapture`
#[test]
#[ignore = "only to measure"]
fn how_long_a_large_picture_takes() {
    let start = std::time::Instant::now();
    let mut on = Rig::open(Document::new(picture(3840, 2160), Vec::new()), (1800, 1000));
    println!("open {:?}", start.elapsed());
    on.mouse(What::Press(LEFT, 1), 300, 300, NONE);
    for zoomed in [false, true] {
        let start = std::time::Instant::now();
        for i in 0..50 {
            on.mouse(What::Move, 400 + i * 4, 350 + i, NONE);
        }
        println!("arrow, zoomed {zoomed}: {:?} each", start.elapsed() / 50);
        on.mouse(What::Release(LEFT), 600, 400, NONE);
        let start = std::time::Instant::now();
        on.mouse(What::Wheel(true), 500, 500, NONE);
        println!("zoom {:?}", start.elapsed());
        on.mouse(What::Press(LEFT, 1), 300, 700, NONE);
    }
}

// Changing the picture

#[test]
fn a_crop_is_in_pixels_of_the_picture() {
    let mut on = Rig::new(800, 500);
    let (x, y) = on.start();
    on.drag((x + 200, y + 200), (x + 300, y + 260));
    on.letter('C').drag((x + 100, y + 100), (x + 400, y + 350));
    assert_eq!((on.size_now(), on.count()), ((300, 250), 1));
    assert!(matches!(on.editor.board().drawings().list()[0].kind, Kind::Arrow { from: Point { x: 100, y: 100 }, .. }));
    on.key(keys::Z, CTRL);
    assert_eq!((on.size_now(), on.editor.percent()), ((800, 500), 100));
    on.key(keys::Y, CTRL);
    assert_eq!(on.size_now(), (300, 250));
    // What was drawn outside is gone, and a click crops nothing.
    let (x, y) = on.start();
    on.drag((x + 5, y + 5), (x + 60, y + 60));
    assert_eq!((on.size_now(), on.count()), ((55, 55), 0));
    on.drag((400, 300), (400, 300));
    assert_eq!(on.size_now(), (55, 55));
}

#[test]
fn a_crop_can_wait_with_handles() {
    let mut on = Rig::new(800, 500);
    on.editor.set_crop_stays(true);
    on.editor.set_crop_ratio(Some((2, 1)));
    let (x, y) = on.start();
    on.letter('C').drag((x + 100, y + 100), (x + 300, y + 150));
    assert_eq!(on.size_now(), (800, 500));
    on.mouse(What::Move, x + 300, y + 200, NONE);
    assert_eq!(on.editor.cursor(), Cursor::Falling);
    on.drag((x + 300, y + 200), (x + 500, y + 220));
    let all = on.everything();
    assert!(on.window == all);
    on.key(keys::ENTER, NONE);
    assert_eq!(on.size_now(), (400, 200));
    on.drag((400, 300), (450, 320)).key(keys::ESCAPE, NONE).key(keys::ENTER, NONE);
    assert_eq!(on.size_now(), (400, 200));
}

#[test]
fn a_large_picture_is_changed_at_its_real_size() {
    let mut on = Rig::new(2850, 1500);
    let real = on.editor.board.real();
    on.letter('K').drag((300, 300), (305, 360));
    let cut = on.size_now();
    assert_eq!(cut.0, 2850);
    assert!((1500 - cut.1 - 60 * 1500 / (1500 * 952 / 2850)).abs() <= 4, "{cut:?}");
    // Below the band it is still the same picture, pixel for pixel.
    let left = on.editor.rendered();
    let (last, last_before) = (left.pixels.len() - 2850, real.pixels.len() - 2850);
    assert_eq!(left.pixels[last..], real.pixels[last_before..]);
    on.key(keys::Z, CTRL);
    assert!(on.editor.rendered() == *real);
}

#[test]
fn four_turns_bring_everything_back() {
    let mut on = Rig::new(800, 500);
    on.drag((300, 300), (400, 350));
    let before = on.editor.rendered();
    let list = on.editor.board().drawings().list().to_vec();
    on.key(keys::R, CTRL);
    assert_eq!(on.size_now(), (500, 800));
    for _ in 0..3 {
        on.key(keys::R, Modifiers { shift: true, ..CTRL }).key(keys::R, CTRL).key(keys::R, CTRL);
    }
    assert!(on.editor.rendered() == before);
    assert_eq!(on.editor.board().drawings().list(), list);
    let change = on.editor.menu_chosen("flip-sideways");
    on.follow(change);
    assert!(on.editor.rendered() != before);
}

#[test]
fn another_size_takes_the_drawings_along() {
    let mut on = Rig::new(800, 400);
    let (x, y) = on.start();
    on.drag((x + 100, y + 100), (x + 200, y + 100));
    on.click_button("Resize");
    assert_eq!((on.asked.take(), on.editor.waits()), (Some(Ask::Size(800, 400)), true));
    // Nothing happens until there is an answer.
    on.drag((300, 300), (400, 350)).key(keys::Z, CTRL);
    assert_eq!(on.count(), 1);
    on.editor.size_chosen(Some((400, 200)));
    assert_eq!(on.size_now(), (400, 200));
    assert!(matches!(on.editor.board().drawings().list()[0].kind, Kind::Arrow { from: Point { x: 50, y: 50 }, to: Point { x: 100, y: 50 }, .. }));
    on.click_button("Resize");
    on.editor.size_chosen(None);
    assert_eq!((on.size_now(), on.editor.waits()), ((400, 200), false));
}

#[test]
fn a_background_does_not_show_what_was_blacked_out() {
    let mut on = Rig::new(400, 300);
    let (x, y) = on.start();
    on.letter('X').drag((x + 50, y + 50), (x + 100, y + 100));
    on.letter('A').drag((x + 150, y + 150), (x + 250, y + 200));
    on.click_button("Background");
    let Some(Ask::Background(question)) = on.asked.take() else { panic!() };
    assert_eq!((question.look, question.plain.pixels[60 * 400 + 60]), (None, 0xFF00_0000));
    assert!(question.preview != question.plain);
    let around = Image { pixels: vec![0xFF11_2233; 500 * 400], width: 500, height: 400 };
    let background = Background { picture: around, look: json!({ "Padding": 50 }), placement: Rect::new(50, 50, 400, 300) };
    on.editor.background_chosen(Some(background));
    assert_eq!((on.size_now(), on.count()), ((500, 400), 1));
    assert!(matches!(on.editor.board().drawings().list()[0].kind, Kind::Arrow { from: Point { x: 200, y: 200 }, .. }));
    // Changing it starts from the picture without it.
    on.click_button("Background");
    let Some(Ask::Background(question)) = on.asked.take() else { panic!() };
    assert_eq!((question.look, question.plain.width, question.preview.width), (Some(json!({ "Padding": 50 })), 400, 400));
    on.editor.background_removed();
    assert_eq!(on.size_now(), (400, 300));
    assert!(matches!(on.editor.board().drawings().list()[0].kind, Kind::Arrow { from: Point { x: 150, y: 150 }, .. }));
    assert_eq!(on.editor.rendered().pixels[60 * 400 + 60], 0xFF00_0000);
}

#[test]
fn pictures_go_on_top_and_beside() {
    let mut on = Rig::new(400, 300);
    on.key(keys::V, CTRL);
    assert_eq!(on.asked.take(), Some(Ask::PasteOnTop));
    on.editor.add_on_top(picture(50, 40));
    let drawings = on.editor.board().drawings();
    assert_eq!((drawings.tool(), drawings.selected().is_some(), on.count()), (Tool::Select, true, 1));
    let change = on.editor.press_button(Button::AddPicture);
    let Some(Ask::Menu(menu)) = change.ask else { panic!() };
    assert!(menu.is_above && menu.entries.iter().all(|entry| entry.is_enabled));
    on.editor.menu_chosen("see-through");
    assert!(matches!(on.editor.board().drawings().list()[0].kind, Kind::Image { opacity, .. } if opacity < 1.0));
    on.editor.add_beside(picture(100, 100));
    assert_eq!((on.size_now(), on.count()), ((400 + 8 + 300, 300), 1));
}

// Saving

#[test]
fn the_editor_only_closes_once_its_picture_is_saved() {
    let mut on = Rig::new(400, 300);
    on.letter('T').drag((400, 300), (400, 300));
    on.editor.text("words");
    on.key(keys::S, CTRL);
    let Some(Ask::Save(saved)) = on.asked.take() else { panic!() };
    // What is still typed belongs to it.
    assert_eq!((saved.document.drawings.len(), saved.as_new, saved.blacked_out), (1, false, false));
    assert!(saved.picture != saved.document.picture.image);
    assert!(on.editor.waits());
    assert_eq!(on.editor.close(), Change::default());
    assert_eq!(on.editor.saved(false).ask, None);
    assert!(!on.editor.waits());
    on.key(keys::S, Modifiers { shift: true, ..CTRL });
    assert!(matches!(on.asked.take(), Some(Ask::Save(saved)) if saved.as_new));
    assert_eq!(on.editor.saved(true).ask, Some(Ask::Close));
}

#[test]
fn closing_asks_only_when_something_would_be_lost() {
    let mut on = Rig::new(400, 300);
    assert_eq!(on.editor.close().ask, Some(Ask::Close));
    on.drag((400, 300), (450, 330));
    assert_eq!(on.editor.close().ask, Some(Ask::Discard));
    assert_eq!((on.editor.discard_chosen(false).ask, on.editor.waits()), (None, false));
    on.editor.close();
    assert_eq!(on.editor.discard_chosen(true).ask, Some(Ask::Close));
}

#[test]
fn what_was_blacked_out_is_in_no_part_of_the_file() {
    let mut document = Document::new(picture(400, 300), Vec::new());
    document.original = Some((vec![1, 2, 3], ".png".into()));
    let mut on = Rig::open(document, (1000, 700));
    let save = |on: &mut Rig| {
        let Some(Ask::Save(saved)) = on.editor.save(false).ask else { panic!() };
        on.editor.saved(false);
        saved
    };
    assert!(save(&mut on).document.original.is_some());
    let (x, y) = on.start();
    on.letter('X').drag((x + 50, y + 50), (x + 100, y + 100));
    let saved = save(&mut on);
    assert_eq!((saved.blacked_out, &saved.document.original, saved.document.drawings.len()), (true, &None, 0));
    assert_eq!(saved.document.picture.image.pixels[60 * 400 + 60], 0xFF00_0000);
    // Also when it was cut off since then, because undo knew it.
    on.letter('C').drag((x + 200, y + 100), (x + 300, y + 200));
    assert!(save(&mut on).blacked_out);
}

#[test]
fn a_saved_drawing_opens_as_it_was() {
    let mut on = Rig::new(2400, 1400);
    on.drag((300, 300), (400, 350)).letter('R').drag((500, 200), (600, 300));
    let Some(Ask::Save(saved)) = on.editor.save(false).ask else { panic!() };
    // In a smaller window everything is at another place on the canvas.
    for size in [(1000, 700), (900, 500)] {
        let again = Rig::open(saved.document.clone(), size);
        assert_eq!((again.count(), again.editor.board().tool(), again.editor.has_changes()), (2, "select", false));
        let (a, b) = (again.editor.rendered(), &saved.picture);
        let off = a.pixels.iter().zip(&b.pixels).filter(|(a, b)| a != b).count();
        assert!(size.0 == 900 && off < 60_000 || off == 0, "{off}");
    }
}

/// Its width on the screen is only a few pixels, and rounding those must not say where things are from top to bottom.
#[test]
fn drawings_on_a_long_capture_are_where_they_were_when_it_opens_again() {
    let mut on = Rig::open(Document::new(Image { pixels: vec![0xFFFF_FFFF; 460 * 9000], width: 460, height: 9000 }, Vec::new()), (1000, 700));
    let (x, y) = on.start();
    let zoom = on.editor.board.sight.zoom / on.editor.board.view.picture_scale;
    let bottom = y + (9000.0 * zoom) as i32;
    on.letter('X').drag((x + 2, bottom - 40), (x + 12, bottom - 20));
    // It is right where the mouse was.
    let seen: Vec<i32> = (0..700).filter(|row| on.window[(row * 1000 + x + 7) as usize] == 0xFF00_0000).collect();
    assert!((seen[0] - (bottom - 40)).abs() <= 2 && (seen[seen.len() - 1] - (bottom - 20)).abs() <= 2, "{seen:?} {bottom}");
    on.letter('R').drag((x + 2, bottom - 80), (x + 14, bottom - 60));
    let Some(Ask::Save(saved)) = on.editor.save(false).ask else { panic!() };
    let rows = |image: &Image, what: &dyn Fn(u32) -> bool| {
        let rows: Vec<i32> = (0..9000).filter(|y| (0..460).any(|x| what(image.pixels[(y * 460 + x) as usize]))).collect();
        (*rows.first().unwrap(), *rows.last().unwrap())
    };
    let black = |pixel: u32| pixel == 0xFF00_0000;
    let hidden = rows(&saved.picture, &black);
    assert!(hidden.0 > 8000, "{hidden:?}");
    let kept = rows(&saved.document.picture.image, &black);
    let mut file = std::io::Cursor::new(Vec::new());
    saved.document.write(&mut file).unwrap();
    let document = Document::read(file).unwrap();
    assert!((0..=1).contains(&(hidden.0 - kept.0)) && (0..=1).contains(&(kept.1 - hidden.1)), "all that was seen black is black in the file for editing: {hidden:?} {kept:?}");
    for size in [(1000, 700), (900, 500), (1500, 1300)] {
        let again = Rig::open(document.clone(), size).editor.rendered();
        let drawn = |pixel: u32| pixel != 0xFFFF_FFFF;
        let (before, after) = (rows(&saved.picture, &drawn), rows(&again, &drawn));
        let far = (before.0 - after.0).abs().max((before.1 - after.1).abs());
        // One pixel of the window is many of the picture.
        assert!(far <= if size.0 == 1000 { 0 } else { 20 }, "{size:?}: {before:?} {after:?}");
    }
}

// Tools, popups and keys

#[test]
fn buttons_work_when_the_mouse_goes_up_on_them() {
    let mut on = Rig::new(400, 300);
    on.click_button("Copy");
    assert!(matches!(on.asked.take(), Some(Ask::Copy(picture)) if picture.width == 400));
    let place = on.editor.readable().into_iter().find(|(name, ..)| name == "Copy").unwrap().1;
    on.mouse(What::Press(LEFT, 1), place.x + 5, place.y + 5, NONE).mouse(What::Release(LEFT), 400, 300, NONE);
    assert_eq!(on.asked, None);
    // It cannot be used yet.
    on.click_button("Undo");
    assert_eq!(on.asked, None);
    on.key(keys::TAB, NONE).key(keys::TAB, NONE).key(keys::ENTER, NONE);
    assert_eq!(on.asked.take(), Some(Ask::Size(400, 300)));
}

#[test]
fn tips_show_after_a_moment_and_go_with_a_click() {
    let mut on = Rig::new(400, 300);
    let place = on.editor.readable().into_iter().find(|(name, ..)| name == "Line").unwrap().1;
    let mut at = mouse(What::Move, place.x + 5, place.y + 5, NONE);
    on.editor.mouse(at);
    assert_eq!(on.editor.next_tick(), Some(80));
    let change = on.editor.tick(5080);
    assert!(!change.redraw.is_empty());
    assert_eq!(on.editor.next_tick(), None);
    (at.what, at.now) = (What::Press(LEFT, 1), 5100);
    on.editor.mouse(at);
    assert_eq!((on.editor.board().tool(), on.editor.tick(5400).redraw), ("line", Rect::EMPTY));
}

#[test]
fn a_right_click_opens_the_menu_for_what_is_there() {
    let mut on = Rig::new(800, 500);
    on.letter('N').drag((300, 300), (300, 300)).drag((500, 300), (500, 300));
    let menu = |on: &mut Rig, x, y| {
        on.mouse(What::Press(MouseButton::Right, 1), x, y, NONE);
        let Some(Ask::Menu(menu)) = on.asked.take() else { panic!() };
        menu.entries.into_iter().map(|entry| entry.id).collect::<Vec<_>>()
    };
    assert_eq!(menu(&mut on, 300, 300), ["higher", "front", "back", "duplicate", "delete"]);
    on.editor.menu_chosen("higher");
    on.editor.menu_chosen("front");
    assert!(matches!(on.editor.board().drawings().list()[1].kind, Kind::Step { number: 2, .. }));
    on.editor.menu_chosen("delete");
    assert_eq!(on.count(), 1);
    assert_eq!(menu(&mut on, 700, 500), ["copy", "paste-on-top", "print", "restore"]);
    assert_eq!(on.editor.menu_chosen("restore").ask, Some(Ask::Restore));
}

#[test]
fn colors_change_what_is_drawn_next_and_can_be_saved() {
    let mut on = Rig::new(800, 500);
    on.click_button("Color");
    let area = on.editor.board.popup_area();
    on.drag((area.x + 100, area.y + 100), (area.x + 12, area.y + 163));
    let gray = on.editor.board().color();
    assert!(gray.r == gray.g && gray.r < 20, "{gray:?}");
    // The plus is after the one saved color.
    on.drag((area.x + 50, area.y + 240), (area.x + 50, area.y + 240));
    assert_eq!(on.editor.board.options.choices.colors, [gray, Color::rgb(255, 0, 0)]);
    on.mouse(What::Press(MouseButton::Right, 1), area.x + 20, area.y + 240, NONE);
    assert_eq!(on.editor.board.options.choices.colors, [Color::rgb(255, 0, 0)]);
    on.editor.set_color(Color::rgb(1, 2, 3), 9000);
    // A click beside it closes it, and draws.
    on.drag((200, 300), (300, 320));
    assert_eq!(on.count(), 1);
    assert_eq!(on.editor.board().drawings().list()[0].color(), Some(Color::rgb(1, 2, 3)));
    assert_eq!(on.editor.settings()[0].1["ToolColorArgb"], json!(-16711165));
}

#[test]
fn zoomed_a_click_beside_a_popup_only_closes_it() {
    let mut on = Rig::new(800, 500);
    on.key(keys::PLUS, CTRL).click_button("Color");
    on.drag((200, 300), (300, 320));
    assert_eq!(on.count(), 0);
    on.drag((200, 300), (300, 320));
    assert_eq!(on.count(), 1);
}

#[test]
fn text_is_typed_and_styled() {
    let mut on = Rig::new(800, 500);
    on.letter('T').drag((300, 300), (300, 300));
    let change = on.editor.text("one two");
    on.follow(change);
    // Letters are not shortcuts now.
    on.letter('A');
    assert_eq!(on.editor.board().tool(), "text");
    on.key(keys::LEFT, Modifiers { shift: true, ..CTRL }).key(keys::C, CTRL);
    assert_eq!(on.asked.take(), Some(Ask::CopyText("two".into())));
    on.key(keys::V, CTRL);
    assert_eq!(on.asked.take(), Some(Ask::PasteText));
    on.click_button("Italic").click_button("Increase font size");
    let text = |on: &Rig| on.editor.board().drawings().typing().cloned().unwrap();
    assert_eq!((text(&on).italic, text(&on).size, text(&on).text.as_str()), (true, 28.0, "one two"));
    on.click_button("Font");
    on.editor.text("nothing");
    on.key(keys::ESCAPE, NONE);
    assert_eq!((on.count(), on.editor.board().is_typing()), (1, false));
    // Twice on it types again, with any tool.
    on.letter('B').mouse(What::Press(LEFT, 2), 310, 310, NONE).mouse(What::Release(LEFT), 310, 310, NONE);
    assert!(on.editor.board().is_typing());
    on.key(keys::ENTER, NONE).key(keys::Z, CTRL);
    assert_eq!(on.count(), 0);
}

#[test]
fn a_click_puts_the_caret_between_letters() {
    let mut on = Rig::new(800, 500);
    on.letter('T').drag((300, 300), (300, 300));
    on.editor.text("abcdef ghi");
    let typed = on.editor.board.typed().unwrap();
    // Every letter is a box as wide as half its size.
    let letter = typed.style.size.round() as i32 / 2;
    let (x, y) = (typed.start.x, typed.frame.y + typed.frame.h / 2);
    let caret = |on: &Rig| on.editor.board.typing_line().unwrap().caret();
    on.drag((x + letter * 2 + letter / 2 - 2, y), (x + letter * 2 + letter / 2 - 2, y));
    assert_eq!(caret(&on), 2);
    on.drag((x + letter * 2 + letter / 2 + 2, y), (x + letter * 2 + letter / 2 + 2, y));
    assert_eq!(caret(&on), 3);
    on.mouse(What::Press(LEFT, 1), x + letter * 5, y, SHIFT).mouse(What::Release(LEFT), x + letter * 5, y, SHIFT);
    assert_eq!(on.editor.board.typing_line().unwrap().selection(), 3..5);
    on.mouse(What::Press(LEFT, 2), x + letter * 8, y, NONE).mouse(What::Release(LEFT), x + letter * 8, y, NONE);
    assert_eq!(on.editor.board.typing_line().unwrap().selection(), 7..10);
    let caret = on.editor.board().caret_area().unwrap();
    assert_eq!((caret.x, caret.w), (x + letter * 10 - 1, 2));
}

#[test]
fn text_on_the_picture_has_undo_and_a_menu() {
    let mut on = Rig::new(800, 500);
    on.letter('N').drag((600, 300), (600, 300));
    on.letter('T').drag((300, 300), (300, 300));
    for letter in ["a", "b"] {
        let change = on.editor.text(letter);
        on.follow(change);
    }
    let text = |on: &Rig| on.editor.board().drawings().typing().map(|text| text.text.clone());
    // What is typed first, then the drawing before it.
    on.key(keys::Z, CTRL);
    assert_eq!((text(&on).as_deref(), on.count()), (Some(""), 1));
    on.key(keys::Y, CTRL);
    assert_eq!(text(&on).as_deref(), Some("ab"));
    let frame = on.editor.board.typed().unwrap().frame;
    let inside = (frame.x + frame.w / 2, frame.y + frame.h / 2);
    on.mouse(What::Press(MouseButton::Right, 1), inside.0, inside.1, NONE);
    let Some(Ask::Menu(menu)) = on.asked.take() else { panic!() };
    assert_eq!(menu.entries.iter().map(|entry| entry.label.as_str()).collect::<Vec<_>>(), ["Undo", "Cut", "Copy", "Paste", "Select all"]);
    for id in ["text-select-all", "text-cut"] {
        let change = on.editor.menu_chosen(id);
        on.follow(change);
    }
    assert_eq!((on.asked.take(), text(&on).as_deref()), (Some(Ask::CopyText("ab".into())), Some("")));
    let change = on.editor.menu_chosen("text-paste");
    assert_eq!(on.follow(change).asked.take(), Some(Ask::PasteText));
    let all = on.everything();
    assert!(on.window == all);
    on.key(keys::Z, CTRL).key(keys::Z, CTRL).key(keys::Z, CTRL);
    assert_eq!((text(&on), on.count()), (None, 0));
    // A field to search in has it as well, and beside the text it ends as before.
    on.letter('T').drag((300, 300), (300, 300)).click_button("Font");
    let change = on.editor.text("box");
    on.follow(change);
    let area = on.editor.board.popup_area();
    on.mouse(What::Press(MouseButton::Right, 1), area.x + 30, area.y + 20, NONE);
    assert!(matches!(on.asked.take(), Some(Ask::Menu(_))) && on.editor.board.is_open());
    on.mouse(What::Press(MouseButton::Right, 1), 700, 500, NONE);
    assert_eq!((on.asked.take(), on.editor.board.is_open(), on.editor.board().is_typing()), (None, false, false));
}

#[test]
fn text_on_the_picture_has_the_keys_of_a_mac_and_goes_to_the_left() {
    let _keys = keys::pretend(System::Mac);
    let mut own = options(true);
    own.fonts = Rc::new(RefCell::new(Hebrew));
    let settings = Settings { options: own, look: look(true), has_contrast: false, can_save_as_new: true, can_restore: true };
    let mut on = Rig::new(800, 500);
    on.editor = Editor::new(Document::new(picture(800, 500), Vec::new()), on.size, settings, 3);
    on.letter('T').drag((300, 300), (300, 300));
    on.editor.text("one אבג");
    let caret = |on: &Rig| on.editor.board.typing_line().unwrap().caret();
    on.key(keys::RIGHT, NONE);
    assert_eq!(caret(&on), 6);
    on.key(keys::LEFT, NONE);
    assert_eq!(caret(&on), 7);
    let typed = on.editor.board.typed().unwrap();
    let (letter, y) = (typed.style.size.round() as i32 / 2, typed.frame.y + typed.frame.h / 2);
    // The right end of the row is the start of the Hebrew word.
    let x = typed.start.x + letter * 6 + letter / 4;
    on.drag((x, y), (x, y));
    assert_eq!(caret(&on), 5);
    on.key(keys::UP, NONE).key(keys::RIGHT, Modifiers { alt: true, ..NONE });
    assert_eq!(caret(&on), 3);
    on.key(keys::BACKSPACE, CTRL);
    assert_eq!(on.editor.board().drawings().typing().unwrap().text, " אבג");
}

#[test]
fn an_emoji_is_searched_chosen_and_put_down() {
    let mut on = Rig::new(800, 500);
    on.letter('M');
    let change = on.editor.text("rocket");
    on.follow(change);
    let area = on.editor.board.popup_area();
    on.drag((area.x + 20, area.y + 60), (area.x + 20, area.y + 60));
    assert_eq!(on.editor.board().drawings().style().emoji.as_deref(), Some("🚀"));
    on.mouse(What::Move, 400, 400, NONE).mouse(What::Wheel(true), 400, 400, NONE);
    assert_eq!(on.editor.percent(), 100);
    on.drag((400, 400), (400, 400)).drag((500, 400), (500, 400));
    assert_eq!(on.count(), 2);
    on.key(keys::TAB, NONE);
    assert!(on.editor.board.is_open());
}

// While capturing

fn board() -> Board {
    let mut board = Board::new(Arc::new(picture(600, 400)), Rect::new(0, 0, 600, 400), look(false), options(false), 3);
    board.set_bar(Rect::new(100, 16, 400, 44), oddsnap_core::bar::Side::Top, Rect::new(460, 20, 36, 36), Rect::new(0, 0, 600, 360));
    board
}

#[test]
fn a_board_on_a_capture_leaves_the_rest_to_the_capture() {
    let mut on = board();
    let change = on.key(u32::from('A'), NONE, 0);
    assert_eq!((change.taken, change.wish, on.tool()), (true, None, "arrow"));
    // Letters for ways to capture are only for the editor.
    assert!(!on.key(u32::from('C'), NONE, 0).taken);
    on.mouse(mouse(What::Press(LEFT, 1), 100, 100, NONE));
    on.mouse(mouse(What::Move, 200, 150, NONE));
    let change = on.mouse(mouse(What::Release(LEFT), 200, 150, NONE));
    assert!(change.taken && !on.is_busy());
    assert_eq!(on.drawings().list().len(), 1);
    assert_eq!(on.key(keys::ENTER, NONE, 0).wish, Some(Wish::Tool("rect")));
    assert!(!on.mouse(mouse(What::Press(LEFT, 1), 300, 300, NONE)).taken);
    assert_eq!(on.cursor(), None);
    assert_eq!(on.key(keys::ESCAPE, NONE, 0).wish, Some(Wish::Cancel));
    on.mouse(mouse(What::Press(MouseButton::Right, 1), 300, 300, NONE));
    assert_eq!(on.mouse(mouse(What::Release(MouseButton::Right), 300, 300, NONE)).wish, Some(Wish::Cancel));
}

#[test]
fn a_board_draws_only_what_changed() {
    let mut on = board();
    let all = Rect::new(0, 0, 600, 400);
    let paint = |on: &mut Board, window: &mut Vec<u32>, part: Rect| {
        for y in part.y..part.bottom() {
            let row = (y * 600 + part.x) as usize..(y * 600 + part.right()) as usize;
            window[row.clone()].copy_from_slice(&on.picture().pixels[row]);
        }
        on.draw(window, 600, 400, &oddsnap_core::region::Region::from(part).rows());
    };
    let mut window = vec![0; 600 * 400];
    paint(&mut on, &mut window, all);
    let steps: [&dyn Fn(&mut Board) -> crate::Change; 7] = [
        &|on| on.choose_tool("text"),
        &|on| on.mouse(mouse(What::Press(LEFT, 1), 200, 200, NONE)),
        &|on| on.compose("abc", 2),
        &|on| on.text("words"),
        &|on| on.choose_tool("emoji"),
        &|on| on.toggle_colors(),
        &|on| on.mouse(mouse(What::Move, 480, 330, NONE)),
    ];
    for (i, step) in steps.iter().enumerate() {
        let change = step(&mut on);
        paint(&mut on, &mut window, change.redraw);
        let mut again = vec![0; 600 * 400];
        paint(&mut on, &mut again, all);
        assert!(window == again, "step {i}");
    }
}

#[test]
fn the_tools_are_out_of_the_way_while_a_crop_is_dragged() {
    let mut rig = Rig::new(600, 300);
    rig.letter('C').mouse(What::Move, 500, 350, NONE);
    // The zoom of the editor is enough: only captures have a lens.
    assert_eq!(rig.editor.board.lens_at(), None);
    // A row of pixels through the buttons.
    let place = rig.editor.readable().iter().find(|(name, ..)| name == "Arrow").unwrap().1;
    let start = ((place.y + place.h / 2) * rig.editor.size().0) as usize;
    let row = start..start + rig.editor.size().0 as usize;
    let shown = rig.window[row.clone()].to_vec();
    rig.mouse(What::Press(MouseButton::Left, 1), 300, 200, NONE).mouse(What::Move, 420, 300, NONE);
    assert!(rig.window[row.clone()] != shown);
    let all = rig.everything();
    assert!(rig.window == all);
    rig.mouse(What::Release(MouseButton::Left), 420, 300, NONE);
    assert!(rig.window[row] == shown);
}

#[test]
fn a_screen_reader_finds_the_buttons_of_the_editor() {
    let mut on = Rig::new(400, 300);
    on.key(keys::TAB, NONE).key(keys::TAB, NONE);
    let parts = crate::pane::Pane::readable(&on.editor);
    let part = |name: &str| parts.iter().find(|part| part.name == name).unwrap_or_else(|| panic!("no {name}"));
    assert!(part("Undo").is_off && !part("Copy").is_off);
    assert_eq!(parts.iter().filter(|part| part.has_focus).count(), 1);
}
