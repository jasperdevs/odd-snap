//! What the small windows do, with boxes in place of letters. Without any window.

use crate::background::{around, BackgroundWindow, Chosen, Setup};
use crate::board::{Cursor, Mouse, MouseButton, What};
use crate::form::Skin;
use crate::keys;
use crate::pane::{Dialog, Pane, Reaction, Want};
use crate::questions::{Question, SizeQuestion, Smaller, SmallerQuestion};
use crate::sticker::{StickerAsk, StickerWindow};
use crate::tests::Hebrew;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, Look};
use oddsnap_core::text::Boxes;
use oddsnap_drawing::Modifiers;
use oddsnap_pictures::backdrop::{Shape, Style};
use oddsnap_stickers::Document;
use std::cell::RefCell;
use std::rc::Rc;

const NONE: Modifiers = Modifiers { shift: false, ctrl: false, alt: false };
const CTRL: Modifiers = Modifiers { ctrl: true, ..NONE };
const SHIFT: Modifiers = Modifiers { shift: true, ..NONE };
const LEFT: MouseButton = MouseButton::Left;
const RIGHT: MouseButton = MouseButton::Right;

fn skin(right_to_left: bool) -> Skin {
    let look = Look::new(true, Color::rgb(76, 194, 255), 1.0);
    Skin { look, has_contrast: false, fonts: Rc::new(RefCell::new(Boxes)), words: Rc::new(str::to_owned), right_to_left }
}

fn picture(width: i32, height: i32) -> Image {
    let pixel = |x: i32, y: i32| 0xFF00_0000 | ((x * 7 % 256) << 16 | (y * 5 % 256) << 8 | (x * y % 256)) as u32;
    Image { pixels: (0..height).flat_map(|y| (0..width).map(move |x| pixel(x, y))).collect(), width, height }
}

/// A window that is only drawn where it says that it changed. Each time that has to be all there is to draw.
struct Rig<D: Dialog> {
    pane: D,
    size: (i32, i32),
    window: Vec<u32>,
    now: u64,
}

impl<D: Dialog> Rig<D>
where
    D::Ask: PartialEq + std::fmt::Debug,
{
    fn new(pane: D) -> Self {
        let size = Pane::opening_size(&pane);
        let mut rig = Self { pane, size, window: vec![0; (size.0 * size.1) as usize], now: 1000 };
        let reaction = rig.pane.resize(size.0, size.1);
        rig.follow(reaction);
        rig
    }

    fn follow(&mut self, reaction: Reaction<D::Ask>) -> Option<Want<D::Ask>> {
        self.pane.draw(&mut self.window, reaction.redraw);
        let mut all = vec![0; self.window.len()];
        self.pane.draw(&mut all, Rect::new(0, 0, self.size.0, self.size.1));
        let different = (0..all.len()).find(|i| all[*i] != self.window[*i]).map(|i| (i as i32 % self.size.0, i as i32 / self.size.0));
        assert_eq!(different, None, "not in {:?}", reaction.redraw);
        reaction.want
    }

    fn mouse(&mut self, what: What, at: Point, held: Modifiers) -> Option<Want<D::Ask>> {
        self.now += 5;
        let reaction = self.pane.mouse(Mouse { what, at, held, pen: false, now: self.now });
        self.follow(reaction)
    }

    fn middle(&self, name: &str) -> Point {
        let form = self.pane.form();
        let item = form.items().iter().find(|item| item.name == name && item.is_shown).unwrap_or_else(|| panic!("no {name}"));
        let area = form.area(item.id);
        Point { x: area.x + area.w / 2, y: area.y + area.h / 2 }
    }

    fn click(&mut self, name: &str) -> Option<Want<D::Ask>> {
        let at = self.middle(name);
        self.mouse(What::Move, at, NONE);
        let first = self.mouse(What::Press(LEFT, 1), at, NONE);
        first.or(self.mouse(What::Release(LEFT), at, NONE))
    }

    fn drag(&mut self, button: MouseButton, from: (i32, i32), to: (i32, i32)) {
        let [from, to] = [from, to].map(|(x, y)| Point { x, y });
        self.mouse(What::Move, from, NONE);
        self.mouse(What::Press(button, 1), from, NONE);
        self.mouse(What::Move, to, NONE);
        self.mouse(What::Release(button), to, NONE);
    }

    fn key(&mut self, code: u32, held: Modifiers) -> Option<Want<D::Ask>> {
        self.now += 5;
        let reaction = self.pane.key(code, held, self.now);
        self.follow(reaction)
    }

    fn text(&mut self, text: &str) {
        let reaction = self.pane.text(text);
        self.follow(reaction);
    }

    fn wait(&mut self, time: u64) {
        self.now += time;
        let reaction = self.pane.tick(self.now);
        self.follow(reaction);
    }
}

fn own<A>(answer: A) -> Option<Want<A>> {
    Some(Want::Own(answer))
}

#[test]
fn a_question_is_answered_with_the_mouse_or_the_keyboard() {
    for rtl in [false, true] {
        let ask = || Rig::new(Question::discard(skin(rtl)));
        assert_eq!(ask().click("Discard"), own(true));
        assert_eq!(ask().click("Cancel"), own(false));
        assert_eq!(ask().key(keys::ENTER, NONE), own(true));
        assert_eq!(ask().key(keys::ESCAPE, NONE), own(false));
        let mut one = ask();
        one.key(keys::TAB, NONE);
        assert_eq!(one.key(keys::ENTER, NONE), own(false));
        // Letting go elsewhere does nothing.
        let (yes, no) = (one.middle("Discard"), one.middle("Cancel"));
        one.mouse(What::Move, yes, NONE);
        one.mouse(What::Press(LEFT, 1), yes, NONE);
        one.mouse(What::Move, no, NONE);
        assert_eq!(one.mouse(What::Release(LEFT), no, NONE), None);
        // Windows has the answer that does something first, and the others have it last.
        assert_eq!(one.middle("Discard").x < one.middle("Cancel").x, cfg!(windows) != rtl);
    }
}

#[test]
fn both_sides_of_a_size_follow_each_other() {
    let mut one = Rig::new(SizeQuestion::new(skin(false), (400, 300)));
    // The width is selected, so typing replaces it.
    one.text("200");
    assert_eq!(one.key(keys::ENTER, NONE), own(Some((200, 150))));
    one.key(keys::TAB, NONE);
    one.text("600");
    assert_eq!(one.click("Resize"), own(Some((800, 600))));
    one.click("50%");
    assert_eq!(one.click("Resize"), own(Some((200, 150))));
    for wrong in ["0", "20000", "abc", ""] {
        one.click("100%");
        one.click("Width");
        one.key(keys::A, CTRL);
        one.key(keys::DELETE, NONE);
        one.text(wrong);
        assert_eq!((one.click("Resize"), one.key(keys::ENTER, NONE)), (None, None), "{wrong}");
    }
    one.text("1234567");
    assert_eq!(one.pane.form().field_text(("width", 0)), "12345");
    assert_eq!(one.key(keys::ESCAPE, NONE), own(None));
}

#[test]
fn cut_text_goes_to_the_clipboard_and_changes_the_other_side() {
    let mut one = Rig::new(SizeQuestion::new(skin(true), (400, 300)));
    assert_eq!(one.key(keys::X, CTRL), Some(Want::CopyText("400".into())));
    assert_eq!(one.key(keys::V, CTRL), Some(Want::PasteText));
    one.text("40");
    assert_eq!(one.key(keys::ENTER, NONE), own(Some((40, 30))));
}

#[test]
fn a_field_has_a_menu_and_undo() {
    for rtl in [false, true] {
        let mut one = Rig::new(SizeQuestion::new(skin(rtl), (400, 300)));
        let height = |one: &Rig<SizeQuestion>| one.pane.form().field_text(("height", 0));
        let enabled = |want: Option<Want<_>>| match want {
            Some(Want::Menu(menu)) => menu.entries.into_iter().filter(|entry| entry.is_enabled).map(|entry| entry.id).collect::<Vec<_>>(),
            other => panic!("{other:?}"),
        };
        one.text("2");
        one.text("0");
        assert_eq!(height(&one), "15");
        let at = one.middle("Width");
        assert_eq!(enabled(one.mouse(What::Press(RIGHT, 1), at, NONE)), ["text-undo", "text-paste", "text-select-all"]);
        let choose = |one: &mut Rig<SizeQuestion>, id: &str| {
            let reaction = one.pane.menu_chosen(id);
            one.follow(reaction)
        };
        // The other side follows here too.
        choose(&mut one, "text-undo");
        assert_eq!((one.pane.form().field_text(("width", 0)).as_str(), height(&one).as_str()), ("400", "300"));
        choose(&mut one, "text-select-all");
        assert_eq!(enabled(one.key(keys::MENU, NONE)), ["text-cut", "text-copy", "text-paste", "text-select-all"]);
        assert_eq!(choose(&mut one, "text-cut"), Some(Want::CopyText("400".into())));
        assert_eq!(choose(&mut one, "text-paste"), Some(Want::PasteText));
        one.key(keys::Z, CTRL);
        assert_eq!(one.key(keys::ENTER, NONE), own(Some((400, 300))));
        // The right button goes to the other field, and what the app put there cannot be undone.
        let at = one.middle("Height");
        assert_eq!(enabled(one.mouse(What::Press(RIGHT, 1), at, NONE)), ["text-paste", "text-select-all"]);
        one.text("9");
        assert_eq!(height(&one).len(), 4);
    }
}

#[test]
fn a_field_in_hebrew_is_read_from_the_right() {
    let skin = Skin { fonts: Rc::new(RefCell::new(Hebrew)), ..skin(true) };
    let mut one = Rig::new(SizeQuestion::new(skin, (400, 300)));
    let width = ("width", 0);
    one.text("אבגד");
    let area = one.pane.form().area(width);
    // Each letter is a box of seven, and the first one is on the right.
    let click = |one: &mut Rig<SizeQuestion>, letters: i32| {
        let at = Point { x: area.right() - 12 - letters * 7, y: area.y + 10 };
        one.mouse(What::Press(LEFT, 1), at, NONE);
        one.mouse(What::Release(LEFT), at, NONE);
        one.pane.form().caret_area().unwrap().x
    };
    assert_eq!(click(&mut one, 1) - click(&mut one, 3), 14);
    one.key(keys::LEFT, NONE);
    one.key(keys::BACKSPACE, NONE);
    assert_eq!(one.pane.form().field_text(width), "אבג");
    click(&mut one, 1);
    one.key(keys::LEFT, SHIFT);
    assert_eq!(one.key(keys::C, CTRL), Some(Want::CopyText("ב".into())));
    let start = Point { x: area.right() - 12, y: area.y + 10 };
    one.mouse(What::Press(LEFT, 1), start, NONE);
    one.mouse(What::Move, Point { x: start.x - 14, ..start }, NONE);
    one.mouse(What::Release(LEFT), start, NONE);
    assert_eq!(one.key(keys::C, CTRL), Some(Want::CopyText("אב".into())));
}

#[test]
fn a_smaller_file_has_a_limit_below_its_size() {
    let mut one = Rig::new(SmallerQuestion::new(skin(false), 12_300_000, false, ','));
    assert!(one.pane.form().items().iter().all(|item| item.name != "25 MB"));
    assert_eq!(one.pane.form().field_text(("limit", 0)), "10");
    one.key(keys::A, CTRL);
    one.text("2,5");
    assert_eq!(one.click("Save as new"), own(Smaller::Save(2_500_000)));
    // Only once, until it failed.
    assert_eq!((one.click("Save as new"), one.click("5 MB")), (None, None));
    let reaction = one.pane.progress(0.5);
    one.follow(reaction);
    let reaction = one.pane.failed("It did not work.");
    one.follow(reaction);
    one.click("5 MB");
    assert_eq!(one.key(keys::ENTER, NONE), own(Smaller::Save(5_000_000)));
    assert_eq!(one.key(keys::ESCAPE, NONE), own(Smaller::Close));
    let small = SmallerQuestion::new(skin(false), 44_000, false, '.');
    assert_eq!(small.form().field_text(("limit", 0)), "0.02");
}

fn background(look: Style, for_every: Option<bool>) -> Rig<BackgroundWindow> {
    let setup = Setup { screenshot: picture(300, 200), look, action: "Apply", can_remove: true, for_every, wallpaper: None, asks_for_wallpaper: true, own_picture: None };
    Rig::new(BackgroundWindow::new(skin(false), setup))
}

fn chosen(want: Option<Want<Chosen>>) -> (Style, bool) {
    match want {
        Some(Want::Own(Chosen::Look { look, for_every })) => (*look, for_every),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_background_is_chosen() {
    let mut one = background(Style::default(), Some(false));
    one.click("Sunset");
    one.click("Browser");
    one.wait(30);
    let menu = one.click("Shape");
    let Some(Want::Menu(menu)) = menu else { panic!("{menu:?}") };
    assert_eq!((menu.entries.len(), menu.entries[0].is_chosen), (6, true));
    let reaction = one.pane.menu_chosen("Square");
    one.follow(reaction);
    one.click("Use for every screenshot");
    one.wait(30);
    let (look, for_every) = chosen(one.click("Apply"));
    assert_eq!((&*look.background, look.shape, for_every), ("sunset", Shape::Square, true));
    assert_eq!((one.click("Remove background"), one.click("Cancel")), (own(Chosen::Remove), own(Chosen::Cancel)));
    assert!(!one.pane.was_for_every());
}

#[test]
fn own_colors_and_pictures() {
    let mut one = background(Style::default(), None);
    assert!(one.pane.form().items().iter().all(|item| !item.is_shown || item.name != "Use for every screenshot"));
    one.click("Your own colors");
    one.wait(30);
    let look = chosen(one.click("Apply")).0;
    assert_eq!((&*look.background, look.own_color_list.as_deref()), ("colors", Some("#FF8A5C, #7A5CFF")));
    assert_eq!(one.click("Desktop wallpaper"), own(Chosen::AskWallpaper));
    let reaction = one.pane.wallpaper_chosen(None);
    one.follow(reaction);
    assert_eq!(chosen(one.click("Apply")).0.background, "colors");
    let reaction = one.pane.wallpaper_chosen(Some(picture(50, 50)));
    one.follow(reaction);
    assert_eq!(chosen(one.click("Apply")).0.background, Style::WALLPAPER);
    assert!(one.pane.picture().is_some());
    one.click("Your own colors");
    // Nothing changes until there is a picture.
    assert_eq!(one.click("Choose a picture..."), own(Chosen::PickPicture));
    let reaction = one.pane.picture_chosen(None);
    one.follow(reaction);
    assert_eq!(chosen(one.click("Apply")).0.background, "colors");
    let reaction = one.pane.picture_chosen(Some(("C:/a.png".into(), picture(50, 50))));
    one.follow(reaction);
    let look = chosen(one.click("Apply")).0;
    assert_eq!((&*look.background, look.image_path.as_deref()), ("image", Some("C:/a.png")));
    let background = around(&picture(300, 200), &look, one.pane.picture()).unwrap();
    assert_eq!((background.placement.w, background.look["Background"].as_str()), (300, Some("image")));
}

#[test]
fn the_side_scrolls_and_sliders_move() {
    let mut one = background(Style::default(), Some(true));
    let over = one.middle("Blurred screenshot");
    (0..40).for_each(|_| {
        one.mouse(What::Wheel(false), over, NONE);
    });
    let shadow = one.middle("Shadow");
    assert!(shadow.y < 640);
    one.drag(LEFT, (shadow.x, shadow.y), (shadow.x + 1000, shadow.y));
    one.key(keys::TAB, SHIFT);
    one.key(keys::HOME, NONE);
    one.key(keys::RIGHT, NONE);
    one.wait(30);
    let look = chosen(one.click("Apply")).0;
    assert_eq!((look.shadow, look.corners), (100.0, 2.0));
    // Tab goes to what is not seen, and brings it there.
    one.drag(LEFT, (975, 600), (975, 0));
    assert_eq!(one.middle("Blurred screenshot"), over);
    (0..4).for_each(|_| {
        one.key(keys::TAB, SHIFT);
    });
    assert!(one.middle("Shadow").y < 668);
}

#[test]
fn arrows_go_from_tile_to_tile() {
    let mut one = background(Style::default(), None);
    one.key(keys::TAB, NONE);
    one.key(keys::RIGHT, NONE);
    one.key(keys::SPACE, NONE);
    assert_eq!(chosen(one.key(keys::ENTER, NONE)).0.background, Style::SUNSET);
    one.key(keys::DOWN, NONE);
    one.key(keys::UP, NONE);
    one.key(keys::LEFT, NONE);
    one.key(keys::SPACE, NONE);
    assert_eq!(chosen(one.key(keys::ENTER, NONE)).0.background, Style::BLUE);
}

/// A sticker of 200 by 100 of which the left half is there.
fn sticker(with_source: bool) -> Rig<StickerWindow> {
    let all = picture(200, 100);
    let cut = Image { pixels: all.pixels.iter().enumerate().map(|(i, pixel)| if i % 200 < 100 { *pixel } else { 0 }).collect(), ..all };
    let document = if with_source { Document::new(&all, &cut, true, true).unwrap() } else { Document::from_sticker(cut) };
    Rig::new(StickerWindow::new(skin(false), document))
}

fn there(rig: &Rig<StickerWindow>) -> usize {
    rig.pane.sticker().mask().iter().filter(|there| **there > 127).count()
}

#[test]
fn a_brush_brings_back_and_erases() {
    let mut one = sticker(true);
    let before = there(&one);
    assert_eq!((one.click("Save"), one.pane.has_changes()), (None, false));
    one.drag(LEFT, (600, 300), (700, 340));
    let more = there(&one);
    assert!(more > before);
    // The right button does the opposite.
    one.drag(RIGHT, (600, 300), (700, 340));
    assert!(there(&one) < more);
    one.key(keys::Z, CTRL);
    assert_eq!(there(&one), more);
    one.click("Undo");
    assert_eq!((there(&one), one.pane.has_changes()), (before, false));
    one.key(keys::Y, CTRL);
    assert_eq!(there(&one), more);
    one.click("Erase");
    one.drag(LEFT, (200, 300), (300, 300));
    assert!(there(&one) < more);
    assert_eq!(one.key(keys::S, Modifiers { shift: true, ..CTRL }), own(StickerAsk::Save { as_new: true }));
    // It waits, and can be tried again.
    assert_eq!(one.click("Save"), None);
    let reaction = one.pane.saved(false);
    one.follow(reaction);
    assert_eq!(one.click("Save"), own(StickerAsk::Save { as_new: false }));
    let reaction = one.pane.saved(true);
    assert_eq!(one.follow(reaction), own(StickerAsk::Close));
}

#[test]
fn zooming_and_moving_a_sticker() {
    let mut one = sticker(true);
    let at = Point { x: 600, y: 400 };
    one.mouse(What::Move, at, NONE);
    assert_eq!(one.pane.cursor(), None);
    for _ in 0..4 {
        one.mouse(What::Wheel(true), at, NONE);
    }
    one.mouse(What::Wheel(true), at, CTRL);
    assert!(one.pane.form().value(("brush", 0)) > 50.0);
    one.key(keys::SPACE, NONE);
    assert_eq!(one.pane.cursor(), Some(Cursor::Move));
    one.drag(LEFT, (600, 400), (500, 350));
    let reaction = one.pane.key_up(keys::SPACE);
    one.follow(reaction);
    assert!(!one.pane.has_changes());
    one.drag(MouseButton::Middle, (600, 400), (500, 350));
    one.drag(LEFT, (600, 400), (500, 350));
    assert!(one.pane.has_changes());
    one.key(keys::ZERO, CTRL);
    one.click("Outline");
    one.mouse(What::Leave, at, NONE);
    let reaction = one.pane.close();
    assert_eq!(one.follow(reaction), own(StickerAsk::Discard));
    let reaction = one.pane.discard_chosen(false);
    assert_eq!(one.follow(reaction), None);
}

#[test]
fn without_its_picture_a_sticker_can_only_be_erased() {
    let mut one = sticker(false);
    let before = there(&one);
    one.key(keys::B, NONE);
    one.click("Bring back");
    one.drag(LEFT, (200, 300), (300, 300));
    assert!(there(&one) < before);
    assert!(one.pane.form().items().iter().all(|item| !item.is_shown || item.name != "Outline"));
}

#[test]
fn a_tip_comes_after_a_while() {
    let mut one = sticker(true);
    let at = one.middle("Undo");
    one.click("Outline");
    let on = one.middle("Fit to window");
    one.mouse(What::Move, on, NONE);
    let before = one.window.clone();
    one.wait(499);
    assert_eq!(one.window, before);
    one.wait(5);
    assert_ne!(one.window, before);
    assert_eq!(one.pane.next_tick(), None);
    one.mouse(What::Move, at, NONE);
    one.mouse(What::Leave, at, NONE);
}

#[test]
fn a_screen_reader_finds_what_is_in_a_window() {
    use oddsnap_core::readable::Role;
    let mut one = Rig::new(SizeQuestion::new(skin(false), (400, 300)));
    one.text("20");
    let parts = one.pane.readable();
    let field = parts.iter().find(|part| part.name == "Width").unwrap();
    assert_eq!((field.role, field.value.as_str(), field.has_focus), (Role::Field, "20", true));
    let button = parts.iter().find(|part| part.name == "Resize" && part.role == Role::Button).unwrap();
    // A click there is what a screen reader does to press it.
    assert_eq!((button.is_off, button.middle()), (false, one.middle("Resize")));
}

// Anything, in any order

#[test]
fn questions_in_any_order() {
    use crate::anything::{tries, User};
    let play = |on: &mut User<Question>| (0..60).for_each(|_| on.does_something(&mut |_, _, _| Reaction::default()));
    tries(6, |seed| User::new(seed, |dice| Question::discard(skin(dice.one_in(2)))), |on| &on.did, play);
    let play = |on: &mut User<SizeQuestion>| {
        for _ in 0..150 {
            on.does_something(&mut |_, size, _| {
                assert!(size.is_none_or(|(w, h)| w > 0 && h > 0), "{size:?}");
                Reaction::default()
            });
        }
    };
    tries(6, |seed| User::new(seed, |dice| SizeQuestion::new(skin(dice.one_in(2)), *dice.one_of(&[(400, 300), (1, 1), (1, 30000), (3000, 7)]))), |on| &on.did, play);
    let play = |on: &mut User<SmallerQuestion>| {
        for _ in 0..150 {
            on.does_something(&mut |pane, ask, dice| match ask {
                Smaller::Save(bytes) => {
                    assert!(bytes > 0);
                    if dice.one_in(2) { pane.progress(0.4) } else { pane.failed("no space") }
                }
                Smaller::Close => Reaction::default(),
            });
        }
    };
    tries(6, |seed| User::new(seed, |dice| SmallerQuestion::new(skin(dice.one_in(2)), *dice.one_of(&[12_300_000, 1, 900, 5_000_000_000]), dice.one_in(2), ',')), |on| &on.did, play);
}

#[test]
fn a_background_in_any_order() {
    use crate::anything::{tries, User};
    let make = |seed| {
        User::new(seed, |dice| {
            let screenshot = picture(dice.between(1, 500), dice.between(1, 400));
            let setup = Setup { screenshot, look: Style::default(), action: "Apply", can_remove: dice.one_in(2), for_every: dice.one_in(2).then_some(false), wallpaper: None, asks_for_wallpaper: dice.one_in(2), own_picture: None };
            BackgroundWindow::new(skin(dice.one_in(2)), setup)
        })
    };
    let play = |on: &mut User<BackgroundWindow>| {
        for _ in 0..100 {
            on.does_something(&mut |pane, ask, dice| match ask {
                Chosen::PickPicture => pane.picture_chosen((!dice.one_in(3)).then(|| ("some.png".into(), picture(30, 20)))),
                Chosen::AskWallpaper => pane.wallpaper_chosen((!dice.one_in(3)).then(|| picture(90, 20))),
                Chosen::Look { look, .. } => {
                    assert!(around(&picture(50, 40), &look, pane.picture()).is_some() || pane.picture().is_none(), "{look:?}");
                    Reaction::default()
                }
                Chosen::Remove | Chosen::Cancel => Reaction::default(),
            });
        }
    };
    tries(2, make, |on| &on.did, play);
}

#[test]
fn a_sticker_in_any_order() {
    use crate::anything::{tries, User};
    let make = |seed| {
        User::new(seed, |dice| {
            let all = picture(dice.between(20, 400), dice.between(20, 300));
            let cut = Image { pixels: all.pixels.iter().enumerate().map(|(i, pixel)| if (i as i32 % all.width) < all.width / 2 { *pixel } else { 0 }).collect(), ..all };
            let document = if dice.one_in(2) { Document::new(&all, &cut, true, true).unwrap() } else { Document::from_sticker(cut) };
            StickerWindow::new(skin(dice.one_in(2)), document)
        })
    };
    let play = |on: &mut User<StickerWindow>| {
        for _ in 0..100 {
            on.does_something(&mut |pane, ask, _| match ask {
                StickerAsk::Save { .. } => pane.saved(false),
                StickerAsk::Discard => pane.discard_chosen(false),
                StickerAsk::Close => Reaction::default(),
            });
        }
    };
    tries(2, make, |on| &on.did, play);
}
