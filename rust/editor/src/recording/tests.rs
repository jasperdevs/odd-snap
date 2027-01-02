//! What the window for recordings does, with boxes in place of letters and a film that is made up.

use super::*;
use oddsnap_core::key_names::Style as System;
use oddsnap_core::text::Boxes;
use std::cell::RefCell;
use std::rc::Rc;

const NONE: Modifiers = Modifiers { shift: false, ctrl: false, alt: false };
const CTRL: Modifiers = Modifiers { ctrl: true, ..NONE };
const SHIFT: Modifiers = Modifiers { shift: true, ..NONE };
const LEFT: MouseButton = MouseButton::Left;

/// What was asked of the film, and what it says.
#[derive(Default)]
struct Tape {
    done: Vec<String>,
    looks: Vec<(u64, Duration)>,
    sharpens: Vec<(u64, Duration, Size)>,
    read_until: Option<Duration>,
    ended_at: Option<Duration>,
    frame: Option<Frame>,
    given_back: usize,
}

struct Fake(Rc<RefCell<Tape>>);

impl Film for Fake {
    fn play(&mut self, from: Duration, speed: f64, _: Size) {
        self.0.borrow_mut().done.push(format!("play {:.2} {speed}", from.as_secs_f64()));
    }

    fn read_until(&self) -> Duration {
        self.0.borrow().read_until.unwrap_or(Duration::MAX)
    }

    fn ended_at(&self) -> Option<Duration> {
        self.0.borrow().ended_at
    }

    fn take(&mut self, _: Duration) -> Option<Frame> {
        self.0.borrow_mut().frame.take()
    }

    fn give_back(&mut self, _: Frame) {
        self.0.borrow_mut().given_back += 1;
    }

    fn stop(&mut self) {
        self.0.borrow_mut().done.push("stop".into());
    }

    fn follow_sound(&mut self, _: Duration, plays: bool) {
        self.0.borrow_mut().done.push(format!("sound {plays}"));
    }

    fn stop_sound(&mut self) {
        self.0.borrow_mut().done.push("no sound".into());
    }

    fn look(&mut self, number: u64, time: Duration) {
        self.0.borrow_mut().looks.push((number, time));
    }

    fn sharpen(&mut self, number: u64, time: Duration, size: Size) {
        self.0.borrow_mut().sharpens.push((number, time, size));
    }

    fn stop_sharpening(&mut self) {}
}

fn s(seconds: f64) -> Duration {
    Duration::from_secs_f64(seconds)
}

fn skin(right_to_left: bool) -> Skin {
    let look = Look::new(true, Color::rgb(76, 194, 255), 1.0);
    Skin { look, has_contrast: false, fonts: Rc::new(RefCell::new(Boxes)), words: Rc::new(str::to_owned), right_to_left }
}

fn frame(color: u32, time: Duration, size: Size) -> Frame {
    Frame { pixels: vec![color; size.pixels()], size, time }
}

/// Only draws where the window says that it changed. That has to be all there is to draw.
struct Rig {
    pane: RecordingEditor,
    tape: Rc<RefCell<Tape>>,
    size: (i32, i32),
    window: Vec<u32>,
    now: u64,
}

impl Rig {
    /// Twenty seconds.
    fn new() -> Self {
        Self::with(false, |_| ())
    }

    fn with(right_to_left: bool, change: impl FnOnce(&mut RecordingSetup)) -> Self {
        let tape = Rc::new(RefCell::new(Tape::default()));
        let info = RecordingInfo { duration: s(20.0), size: Size::new(640, 360), fps: 30.0, has_sound: true };
        let film = Box::new(Fake(tape.clone()));
        let mut setup = RecordingSetup { info, bytes: 2_500_000, is_new: false, max_bytes: None, model_megabytes: 60, decimal: '.', screen_width: 1920, film };
        change(&mut setup);
        let pane = RecordingEditor::new(skin(right_to_left), setup);
        let size = pane.opening_size();
        let mut rig = Self { pane, tape, size, window: vec![0; (size.0 * size.1) as usize], now: 1000 };
        rig.act(|pane| pane.resize(size.0, size.1));
        rig
    }

    fn act(&mut self, act: impl FnOnce(&mut RecordingEditor) -> Reaction<RecordingAsk>) -> Option<Want<RecordingAsk>> {
        let reaction = act(&mut self.pane);
        self.pane.draw(&mut self.window, reaction.redraw);
        let mut all = vec![0; self.window.len()];
        self.pane.draw(&mut all, Rect::new(0, 0, self.size.0, self.size.1));
        let different = (0..all.len()).find(|i| all[*i] != self.window[*i]).map(|i| (i as i32 % self.size.0, i as i32 / self.size.0));
        assert_eq!(different, None, "not in {:?}", reaction.redraw);
        reaction.want
    }

    fn mouse(&mut self, what: What, at: (i32, i32)) -> Option<Want<RecordingAsk>> {
        self.now += 5;
        let mouse = Mouse { what, at: Point { x: at.0, y: at.1 }, held: NONE, pen: false, now: self.now };
        self.act(|pane| pane.mouse(mouse))
    }

    fn press(&mut self, at: (i32, i32)) -> Option<Want<RecordingAsk>> {
        self.mouse(What::Move, at);
        let first = self.mouse(What::Press(LEFT, 1), at);
        first.or(self.mouse(What::Release(LEFT), at))
    }

    fn click(&mut self, id: Id) -> Option<Want<RecordingAsk>> {
        let area = self.pane.form.area(id);
        self.press((area.x + area.w / 2, area.y + area.h / 2))
    }

    fn drag(&mut self, from: (i32, i32), to: (i32, i32)) {
        self.mouse(What::Move, from);
        self.mouse(What::Press(LEFT, 1), from);
        for part in 1..=4 {
            self.mouse(What::Move, (from.0 + (to.0 - from.0) * part / 4, from.1 + (to.1 - from.1) * part / 4));
        }
        self.mouse(What::Release(LEFT), to);
    }

    fn key(&mut self, code: u32, held: Modifiers) -> Option<Want<RecordingAsk>> {
        self.now += 5;
        let now = self.now;
        self.act(|pane| pane.key(code, held, now))
    }

    fn text(&mut self, text: &str) {
        self.act(|pane| pane.text(text));
    }

    fn wait(&mut self, time: u64) {
        self.now += time;
        let now = self.now;
        self.act(|pane| pane.tick(now));
    }

    fn choose(&mut self, id: &str) {
        self.act(|pane| pane.menu_chosen(id));
    }

    /// Where a moment is on the strip.
    fn on_bar(&self, seconds: f64) -> (i32, i32) {
        let area = self.pane.bar.area;
        let part = seconds / self.pane.info.duration.as_secs_f64();
        (area.x + 14 + (part * f64::from(area.w - 28)).round() as i32, area.y + 20)
    }

    fn timeline(&self) -> &Timeline {
        &self.pane.bar.timeline
    }

    fn is_at(&self, seconds: f64) -> bool {
        self.pane.bar.position.abs_diff(s(seconds)) < s(0.03)
    }

    fn is_enabled(&self, id: Id) -> bool {
        self.pane.form.item(id).is_enabled
    }

    fn open_captions(&mut self, captions: Vec<Caption>) {
        self.click(CAPTIONS);
        self.act(|pane| pane.captions_written(captions));
    }

    fn done(&self) -> Vec<String> {
        std::mem::take(&mut self.tape.borrow_mut().done)
    }

    fn box_middle(&self, row: i32) -> (i32, i32) {
        let area = self.pane.list_area;
        // Each with a single line.
        (area.x + area.w / 2, area.y + row * 60 + 44)
    }
}

fn near(time: Duration, seconds: f64) -> bool {
    time.abs_diff(s(seconds)) < s(0.03)
}

fn caption(from: f64, to: f64, text: &str) -> Caption {
    Caption { from: s(from), to: s(to), text: text.into() }
}

fn three() -> Vec<Caption> {
    vec![caption(1.0, 3.0, "one"), caption(4.0, 6.0, "two"), caption(8.0, 9.0, "three")]
}

fn own(ask: RecordingAsk) -> Option<Want<RecordingAsk>> {
    Some(Want::Own(ask))
}

#[test]
fn dragging_a_handle_is_one_step_to_undo() {
    for right_to_left in [false, true] {
        let mut rig = Rig::with(right_to_left, |_| ());
        let from = rig.on_bar(0.0);
        // Taking hold of it changes nothing.
        rig.press((from.0 - 6, from.1));
        assert!(rig.timeline().is_whole() && !rig.is_enabled(UNDO) && !rig.is_enabled(SAVE));
        let to = rig.on_bar(5.0);
        rig.drag((from.0 - 6, from.1), (to.0 - 6, to.1));
        assert!(near(rig.timeline().start, 5.0), "{:?}", rig.timeline().start);
        assert!(rig.is_at(5.0) && rig.is_enabled(SAVE));
        // The next one is another step, however fast it comes.
        let further = rig.on_bar(6.0);
        rig.drag((to.0 - 6, to.1), (further.0 - 6, further.1));
        let (end, earlier) = (rig.on_bar(20.0), rig.on_bar(12.0));
        rig.drag((end.0 + 6, end.1), (earlier.0 + 6, earlier.1));
        assert!(near(rig.timeline().start, 6.0) && near(rig.timeline().end, 12.0));
        rig.key(keys::Z, CTRL);
        assert!(near(rig.timeline().end, 20.0) && near(rig.timeline().start, 6.0));
        rig.key(keys::Z, CTRL);
        assert!(near(rig.timeline().start, 5.0));
        rig.click(UNDO);
        assert!(rig.timeline().is_whole() && !rig.is_enabled(UNDO));
        rig.key(keys::Y, CTRL);
        rig.key(keys::Z, Modifiers { shift: true, ..CTRL });
        assert!(near(rig.timeline().start, 6.0));
    }
}

#[test]
fn a_part_can_be_cut_out_and_put_back() {
    let mut rig = Rig::new();
    assert!(!rig.is_enabled(SPLIT) && !rig.is_enabled(REMOVE));
    let at = rig.on_bar(5.0);
    rig.press(at);
    assert!(rig.is_at(5.0));
    rig.click(SPLIT);
    let at = rig.on_bar(15.0);
    rig.press(at);
    rig.key(keys::S, NONE);
    assert_eq!((rig.timeline().parts.len(), rig.pane.bar.selected), (3, 2));
    let at = rig.on_bar(10.0);
    rig.press(at);
    assert_eq!(rig.pane.bar.selected, 1);
    rig.key(keys::DELETE, NONE);
    assert!(near(rig.timeline().result_length(), 10.0) && rig.timeline().parts[1].removed);
    assert_eq!(rig.pane.form.item(REMOVE).name, "Put part back");
    // The seam moves too.
    let (seam, to) = (rig.on_bar(15.0), rig.on_bar(12.0));
    rig.drag(seam, to);
    assert!(near(rig.timeline().parts[1].to, 12.0));
    rig.click(REMOVE);
    assert!(rig.timeline().is_whole() && !rig.timeline().parts[1].removed);
}

#[test]
fn something_is_always_left() {
    let mut rig = Rig::new();
    let at = rig.on_bar(10.0);
    rig.press(at);
    rig.key(keys::S, NONE);
    rig.key(keys::DELETE, NONE);
    let at = rig.on_bar(5.0);
    rig.press(at);
    assert!(!rig.is_enabled(REMOVE));
    rig.key(keys::DELETE, NONE);
    assert_eq!(rig.timeline().kept().len(), 1);
}

#[test]
fn speed_and_size_are_chosen_from_menus() {
    let mut rig = Rig::new();
    let Some(Want::Menu(menu)) = rig.click(SPEED) else { panic!("no menu") };
    let labels: Vec<_> = menu.entries.iter().map(|entry| entry.label.as_str()).collect();
    assert_eq!(labels, ["0.5\u{d7}", "Normal", "1.25\u{d7}", "1.5\u{d7}", "2\u{d7}", "4\u{d7}", "8\u{d7}"]);
    assert!(menu.is_above && menu.entries[1].is_chosen);
    rig.choose(menu.entries[4].id);
    assert!(near(rig.timeline().result_length(), 10.0));
    rig.key(keys::Z, CTRL);
    assert!(!rig.is_enabled(SAVE));
    let Some(Want::Menu(menu)) = rig.click(SIZE) else { panic!("no menu") };
    assert_eq!((menu.entries.len(), menu.entries[1].label.as_str()), (8, "Up to 1 MB"));
    // The file has 2.5 MB.
    rig.choose(menu.entries[2].id);
    assert!(!rig.is_enabled(SAVE));
    rig.choose(menu.entries[1].id);
    assert!(rig.is_enabled(SAVE));
    assert_eq!(rig.pane.plan().max_bytes, Some(1_000_000));
}

#[test]
fn keys_move_the_position_and_the_ends() {
    // From left to right in every language.
    for right_to_left in [false, true] {
        let mut rig = Rig::with(right_to_left, |_| ());
        rig.key(keys::RIGHT, SHIFT);
        rig.key(keys::RIGHT, SHIFT);
        rig.key(keys::LEFT, NONE);
        assert!(rig.is_at(2.0 - 1.0 / 12.0));
        rig.key(I, NONE);
        rig.key(keys::END, NONE);
        assert!(rig.is_at(20.0));
        for _ in 0..3 {
            rig.key(keys::LEFT, SHIFT);
        }
        rig.key(O, NONE);
        assert!(near(rig.timeline().start, 2.0 - 1.0 / 12.0) && near(rig.timeline().end, 17.0));
        rig.key(keys::HOME, NONE);
        assert!(rig.is_at(2.0 - 1.0 / 12.0));
        assert_eq!(rig.key(keys::S, CTRL), own(RecordingAsk::Save { as_new: false }));
    }
}

#[test]
fn letters_with_alt_are_no_shortcuts() {
    let mut rig = Rig::new();
    rig.key(keys::RIGHT, SHIFT);
    rig.key(I, NONE);
    // That writes a letter on a Polish keyboard.
    assert_eq!(rig.key(keys::S, Modifiers { alt: true, ..CTRL }), None);
    assert!(!rig.pane.is_saving());
}

#[test]
fn space_presses_the_button_that_has_the_keyboard() {
    let mut rig = Rig::new();
    rig.key(keys::RIGHT, SHIFT);
    rig.key(keys::SPACE, NONE);
    assert!(rig.pane.playing.is_some());
    rig.key(keys::SPACE, NONE);
    assert!(rig.pane.playing.is_none());
    rig.key(keys::TAB, NONE);
    rig.key(keys::TAB, NONE);
    rig.key(keys::SPACE, NONE);
    assert!(rig.pane.playing.is_none());
    assert_eq!(rig.timeline().parts.len(), 2);
}

#[test]
fn playing_jumps_over_cuts_and_stops_at_the_end() {
    let mut rig = Rig::new();
    for time in [2.0, 4.0] {
        let at = rig.on_bar(time);
        rig.press(at);
        rig.key(keys::S, NONE);
    }
    let at = rig.on_bar(3.0);
    rig.press(at);
    rig.key(keys::DELETE, NONE);
    let at = rig.on_bar(1.0);
    rig.press(at);
    rig.done();
    rig.click(PLAY);
    assert_eq!(rig.pane.form.item(PLAY).name, "Pause");
    rig.wait(500);
    assert!(rig.is_at(1.5), "{:?}", rig.pane.bar.position);
    let done = rig.done();
    assert!(done[0].starts_with("play 1.0") && done.last().unwrap() == "sound true", "{done:?}");
    rig.wait(700);
    assert!(rig.is_at(4.0));
    let done = rig.done();
    assert_eq!(done[0], "no sound");
    assert!(done[1].starts_with("play 4.0") || done[1].starts_with("play 3.9"), "{done:?}");
    rig.wait(30_000);
    assert!(rig.pane.playing.is_none());
    // From the end it starts at the beginning again.
    rig.key(keys::END, NONE);
    rig.key(keys::SPACE, NONE);
    assert!(rig.is_at(0.0) && rig.pane.playing.is_some());
}

#[test]
fn playing_waits_for_its_pictures() {
    let mut rig = Rig::new();
    rig.key(keys::SPACE, NONE);
    rig.tape.borrow_mut().read_until = Some(s(0.1));
    rig.done();
    rig.wait(500);
    assert!(rig.is_at(0.1));
    assert_eq!(rig.done(), ["sound false"]);
    rig.tape.borrow_mut().read_until = None;
    rig.wait(100);
    assert!(rig.is_at(0.2));
    // Faster than normal there is no sound.
    rig.choose("speed 4");
    rig.wait(10);
    rig.done();
    rig.wait(500);
    assert!(rig.is_at(1.23), "{:?}", rig.pane.bar.position);
    assert_eq!(rig.done(), ["sound false"]);
}

#[test]
fn an_old_picture_never_replaces_a_newer_one() {
    let mut rig = Rig::new();
    let small = |color| Image { pixels: vec![color; 16 * 9], width: 16, height: 9 };
    let middle = |rig: &Rig| rig.window[((rig.pane.stage.y + rig.pane.stage.h / 2) * rig.size.0 + rig.pane.stage.x + rig.pane.stage.w / 2) as usize];
    let (first, _) = *rig.tape.borrow().looks.last().unwrap();
    rig.act(|pane| pane.small(first, small(0xFF00_0001)));
    assert_eq!(middle(&rig), 0xFF00_0001);
    rig.key(keys::RIGHT, SHIFT);
    let (second, _) = *rig.tape.borrow().looks.last().unwrap();
    rig.wait(200);
    let (number, time, size) = *rig.tape.borrow().sharpens.last().unwrap();
    assert!(near(time, 1.0) && number == second);
    rig.act(|pane| pane.sharp(number, frame(0x02, time, size)));
    // It is shown without gaps in it, even when the pixels say so.
    assert_eq!(middle(&rig), 0xFF00_0002);
    rig.act(|pane| pane.small(second, small(0xFF00_0003)));
    assert_eq!(middle(&rig), 0xFF00_0002);
    rig.key(keys::SPACE, NONE);
    rig.tape.borrow_mut().frame = Some(frame(0xFF00_0004, s(1.0), size));
    rig.wait(10);
    assert_eq!((middle(&rig), rig.tape.borrow().given_back), (0xFF00_0004, 1));
    rig.act(|pane| pane.sharp(number, frame(0xFF00_0005, time, size)));
    assert_eq!(middle(&rig), 0xFF00_0004);
}

#[test]
fn the_end_has_the_last_picture() {
    let mut rig = Rig::new();
    rig.key(keys::END, NONE);
    rig.wait(200);
    assert!(near(rig.tape.borrow().sharpens.last().unwrap().1, 19.95));
}

#[test]
fn captions_need_a_model_first() {
    let mut rig = Rig::new();
    let width = rig.pane.smallest().unwrap().0;
    assert_eq!(rig.click(CAPTIONS), own(RecordingAsk::Captions { are_open: true }));
    assert!(rig.pane.smallest().unwrap().0 > width);
    assert_eq!(rig.act(|pane| pane.start_captions(false)), None);
    assert_eq!(rig.pane.form.item(DOWNLOAD).name, "Download, 60 MB");
    assert_eq!(rig.click(DOWNLOAD), own(RecordingAsk::WriteCaptions));
    rig.act(|pane| pane.captions_progress(true, 0.5));
    rig.act(|pane| pane.captions_progress(true, 0.7));
    rig.act(|pane| pane.captions_progress(false, 0.1));
    rig.act(|pane| pane.captions_failed("The disk is full."));
    assert_eq!(rig.click(AGAIN), own(RecordingAsk::WriteCaptions));
    // Closed and opened again it goes on.
    rig.click(CAPTIONS);
    rig.click(CAPTIONS);
    assert_eq!(rig.act(|pane| pane.start_captions(true)), None);
    rig.act(|pane| pane.captions_written(three()));
    assert!(rig.is_enabled(SAVE));
    assert_eq!(rig.click(SAVE_CAPTIONS), own(RecordingAsk::SaveCaptions));
    // Only those that are open are saved.
    rig.click(CAPTIONS);
    assert!(!rig.is_enabled(SAVE) && rig.pane.plan().captions.is_empty());
}

#[test]
fn a_recording_without_sound_says_so() {
    let mut rig = Rig::with(false, |setup| setup.info.has_sound = false);
    assert_eq!(rig.click(CAPTIONS), None);
    assert!(!rig.pane.captions_are_open);
    rig.mouse(What::Move, (1, 1));
    let area = rig.pane.form.area(CAPTIONS);
    rig.mouse(What::Move, (area.x + 5, area.y + 5));
    let before = rig.window.clone();
    rig.wait(600);
    assert!(rig.window != before, "no tip");
}

#[test]
fn a_caption_is_corrected() {
    for right_to_left in [false, true] {
        let mut rig = Rig::with(right_to_left, |_| ());
        rig.open_captions(three());
        let at = rig.box_middle(1);
        rig.press(at);
        assert!(rig.is_at(4.05), "{:?}", rig.pane.bar.position);
        assert!(rig.pane.caret_area().is_some());
        rig.key(keys::A, CTRL);
        rig.text("s");
        rig.text("i");
        // Those are letters here, not shortcuts.
        rig.key(keys::S, NONE);
        rig.key(keys::BACKSPACE, NONE);
        rig.key(keys::LEFT, NONE);
        assert!(rig.is_at(4.05) && rig.timeline().parts.len() == 1);
        assert_eq!(rig.pane.list.captions()[1].text, "s");
        rig.key(keys::Z, CTRL);
        rig.key(keys::Z, CTRL);
        assert_eq!(rig.pane.list.captions()[1].text, "two");
        rig.key(keys::Y, CTRL);
        assert_eq!(rig.pane.list.captions()[1].text, "si");
        // Enter goes on to the next one.
        rig.key(keys::ENTER, NONE);
        assert!(rig.is_at(8.05));
        rig.key(keys::A, CTRL);
        assert_eq!(rig.key(keys::X, CTRL), Some(Want::CopyText("three".into())));
        let texts: Vec<_> = rig.pane.plan().captions.into_iter().map(|caption| caption.text).collect();
        assert_eq!(texts, ["one", "si"]);
        assert_eq!(rig.key(keys::V, CTRL), Some(Want::PasteText));
        rig.act(|pane| pane.compose("ni", 2));
        rig.act(|pane| pane.compose("", 0));
        rig.text("\u{4f60}");
        assert_eq!(rig.pane.list.captions()[2].text, "\u{4f60}");
        assert_eq!(rig.key(keys::ESCAPE, NONE), own(RecordingAsk::Close));
    }
}

#[test]
fn a_caption_has_a_menu() {
    for right_to_left in [false, true] {
        let mut rig = Rig::with(right_to_left, |_| ());
        rig.open_captions(three());
        rig.press(rig.box_middle(0));
        rig.text("x");
        let at = rig.box_middle(1);
        let Some(Want::Menu(menu)) = rig.mouse(What::Press(MouseButton::Right, 1), at) else { panic!("no menu") };
        assert!(rig.is_at(4.05) && rig.pane.list.current() == Some(1));
        assert_eq!(menu.entries.iter().map(|entry| entry.is_enabled).collect::<Vec<_>>(), [false, false, false, true, true]);
        rig.choose("text-select-all");
        // It stays selected when the button is pressed in the same box again, and the recording stays where it is.
        rig.mouse(What::Press(MouseButton::Right, 1), at);
        rig.choose("text-select-all");
        assert_eq!(rig.act(|pane| pane.menu_chosen("text-cut")), Some(Want::CopyText("two".into())));
        assert_eq!(rig.pane.list.captions()[1].text, "");
        rig.choose("text-undo");
        assert_eq!(rig.pane.list.captions()[1].text, "two");
        assert_eq!(rig.act(|pane| pane.menu_chosen("text-paste")), Some(Want::PasteText));
        // Each box has its own steps.
        rig.press(rig.box_middle(0));
        rig.key(keys::Z, CTRL);
        assert_eq!(rig.pane.list.captions()[0].text, "one");
    }
}

#[test]
fn a_caption_of_several_lines_has_the_keys_of_each_system() {
    let text = "one two three four five six seven eight nine ten eleven twelve";
    for style in [System::Windows, System::Linux, System::Mac] {
        let _keys = keys::pretend(style);
        let mut rig = Rig::new();
        rig.open_captions(vec![caption(1.0, 3.0, text)]);
        rig.press(rig.box_middle(0));
        let mut at = |code: u32, held: Modifiers| {
            rig.key(code, held);
            rig.pane.caret_area().unwrap()
        };
        let first = at(keys::HOME, NONE);
        // In Windows it stays where it is.
        assert_eq!(at(keys::RIGHT, NONE).x, first.x + 7);
        assert_eq!(at(keys::UP, NONE).x, if style == System::Windows { first.x + 7 } else { first.x });
        assert_eq!(at(keys::DOWN, NONE).y, first.y + 19);
        let (start, all) = if style == System::Mac { ((keys::LEFT, CTRL), (keys::UP, CTRL)) } else { ((keys::HOME, NONE), (keys::HOME, CTRL)) };
        assert_eq!(at(start.0, start.1), Rect { y: first.y + 19, ..first });
        assert_eq!(at(all.0, all.1), first);
        let end = at(if style == System::Mac { keys::DOWN } else { keys::END }, CTRL);
        assert_eq!(at(keys::DOWN, NONE), end);
        if style == System::Mac {
            at(keys::BACKSPACE, CTRL);
            assert!(text.starts_with(&rig.pane.list.captions()[0].text) && rig.pane.list.captions()[0].text.ends_with(' '));
        }
    }
}

#[test]
fn a_caption_in_hebrew_is_read_from_the_right() {
    let skin = Skin { fonts: Rc::new(RefCell::new(crate::tests::Hebrew)), ..skin(true) };
    let mut rig = Rig::with(true, |_| ());
    rig.pane.form.skin = skin;
    rig.open_captions(vec![caption(1.0, 3.0, "אבגד")]);
    let area = rig.pane.list_area;
    let y = rig.box_middle(0).1;
    // After the first letter, which is on the right.
    rig.press((area.right() - 12 - 7, y));
    let before = rig.pane.caret_area().unwrap().x;
    rig.key(keys::LEFT, SHIFT);
    assert_eq!(rig.pane.caret_area().unwrap().x, before - 7);
    assert_eq!(rig.key(keys::C, CTRL), Some(Want::CopyText("ב".into())));
}

#[test]
fn tab_goes_through_the_captions() {
    let mut rig = Rig::new();
    rig.open_captions(three());
    rig.pane.form.focus(CAPTIONS);
    rig.key(keys::TAB, NONE);
    assert_eq!(rig.pane.list.current(), Some(0));
    rig.key(keys::TAB, NONE);
    rig.key(keys::TAB, NONE);
    assert_eq!(rig.pane.list.current(), Some(2));
    rig.key(keys::TAB, NONE);
    assert_eq!((rig.pane.list.current(), rig.pane.form.focused()), (None, Some(SAVE_CAPTIONS)));
    rig.key(keys::TAB, SHIFT);
    assert_eq!(rig.pane.list.current(), Some(2));
    rig.click(SPEED);
    assert_eq!(rig.pane.list.current(), None);
}

#[test]
fn a_long_caption_is_never_longer_than_allowed() {
    let mut rig = Rig::new();
    rig.open_captions(three());
    let at = rig.box_middle(0);
    rig.press(at);
    rig.key(keys::HOME, NONE);
    rig.text(&"ab ".repeat(200));
    let text = rig.pane.list.captions()[0].text.clone();
    assert!(text.chars().count() == 300 && text.ends_with("one"));
    // The keys go through its lines.
    let before = rig.pane.caret_area().unwrap();
    rig.key(keys::UP, NONE);
    let above = rig.pane.caret_area().unwrap();
    assert!(above.y < before.y || above.x != before.x);
    rig.key(keys::HOME, NONE);
    rig.key(keys::END, SHIFT);
    rig.key(keys::DOWN, NONE);
}

#[test]
fn a_thousand_captions_scroll() {
    let mut rig = Rig::new();
    let text = |i: i32| "word ".repeat(1 + i as usize * 7 % 23);
    rig.open_captions((0..1000).map(|i| caption(f64::from(i) * 0.02, f64::from(i) * 0.02 + 0.02, &text(i))).collect());
    let at = rig.box_middle(0);
    for _ in 0..30 {
        rig.mouse(What::Wheel(false), at);
    }
    for _ in 0..40 {
        rig.mouse(What::Wheel(true), at);
    }
    rig.press(at);
    assert_eq!(rig.pane.list.current(), Some(0));
    // The bar goes to the end.
    let whole = rig.pane.list.whole(&rig.pane.form.skin);
    let x = whole.right() - 6;
    rig.drag((x, whole.y + 5), (x, whole.bottom() + 50));
    rig.press((at.0, rig.pane.list_area.bottom() - 10));
    assert_eq!(rig.pane.list.current(), Some(999));
    rig.key(keys::TAB, SHIFT);
    assert_eq!(rig.pane.list.current(), Some(998));
}

#[test]
fn a_caption_is_shown_on_the_picture() {
    let mut rig = Rig::new();
    rig.act(|pane| pane.small(9, Image { pixels: vec![0xFFFF_FFFF; 16 * 9], width: 16, height: 9 }));
    rig.open_captions(three());
    assert!(rig.pane.caption.is_none());
    let at = rig.on_bar(2.0);
    rig.press(at);
    let shown = rig.pane.caption.as_ref().unwrap();
    assert_eq!(shown.text, "one");
    let place = rig.pane.place();
    assert!(shown.area.bottom() < place.h && shown.area.y > place.h / 2);
    let at = rig.on_bar(3.5);
    rig.press(at);
    assert!(rig.pane.caption.is_none());
}

#[test]
fn nothing_can_be_changed_while_it_is_saved() {
    let mut rig = Rig::new();
    let at = rig.on_bar(5.0);
    rig.press(at);
    rig.key(I, NONE);
    assert_eq!(rig.click(SAVE_AS_NEW), own(RecordingAsk::Save { as_new: true }));
    assert_eq!(rig.pane.status(), "Saving...");
    rig.act(|pane| pane.progress(0.426));
    assert_eq!(rig.pane.status(), "Saving, 42%");
    let timeline = rig.timeline().clone();
    let (from, to) = (rig.on_bar(5.0), rig.on_bar(9.0));
    rig.drag((from.0 - 6, from.1), to);
    for (code, held) in [(keys::Z, CTRL), (keys::S, NONE), (keys::S, CTRL), (keys::SPACE, NONE), (O, NONE), (keys::RIGHT, NONE)] {
        assert_eq!(rig.key(code, held), None);
    }
    rig.choose("speed 4");
    assert!(*rig.timeline() == timeline && rig.is_at(5.0) && rig.pane.playing.is_none());
    let sharpened = rig.tape.borrow().sharpens.len();
    rig.wait(1000);
    assert_eq!(rig.tape.borrow().sharpens.len(), sharpened);
    assert_eq!(rig.key(keys::ESCAPE, NONE), own(RecordingAsk::Close));
}

#[test]
fn after_a_failed_save_everything_is_still_there() {
    let mut rig = Rig::new();
    let at = rig.on_bar(5.0);
    rig.press(at);
    rig.key(I, NONE);
    rig.key(keys::S, CTRL);
    rig.act(|pane| pane.failed(&Error::Other("disk".into())));
    assert_eq!(rig.pane.status(), "Saving failed. The recording is unchanged.");
    assert!(rig.is_enabled(SAVE) && rig.is_enabled(UNDO) && near(rig.timeline().start, 5.0));
    rig.wait(200);
    assert!(!rig.tape.borrow().sharpens.is_empty());
    rig.key(keys::S, CTRL);
    rig.act(|pane| pane.failed(&Error::TooLong));
    assert_eq!(rig.pane.status(), Error::TooLong.to_string());
    rig.key(keys::Z, CTRL);
    assert_eq!(rig.pane.status(), "0:20.0 of 0:20.0 \u{b7} 2.5 MB");
}

#[test]
fn closing_never_asks() {
    let mut rig = Rig::with(false, |setup| setup.is_new = true);
    assert_eq!(rig.pane.form.item(CANCEL).name, "Keep as is");
    let at = rig.on_bar(5.0);
    rig.press(at);
    rig.key(I, NONE);
    assert!(rig.pane.has_changes());
    rig.key(keys::SPACE, NONE);
    rig.done();
    assert_eq!(rig.click(CANCEL), own(RecordingAsk::Close));
    assert_eq!(rig.done(), ["no sound", "stop"]);
    assert_eq!(rig.click(DELETE), own(RecordingAsk::Delete));
}

#[test]
fn nothing_overlaps_in_the_smallest_window() {
    for (right_to_left, scale) in [(false, 1.0), (true, 1.5)] {
        let mut rig = Rig::with(right_to_left, |_| ());
        let look = Look::new(false, Color::rgb(0, 103, 192), scale);
        rig.act(|pane| pane.set_look(look, true));
        rig.open_captions(three());
        let (w, h) = rig.pane.smallest().unwrap();
        (rig.size, rig.window) = ((w, h), vec![0; (w * h) as usize]);
        rig.act(|pane| pane.resize(w, h));
        let items: Vec<_> = rig.pane.form.items().iter().filter(|item| item.is_shown && item.id != LIST).map(|item| (item.id, rig.pane.form.area(item.id))).collect();
        for (i, (id, area)) in items.iter().enumerate() {
            assert_eq!(area.intersect(rig.pane.form.all()), *area, "{id:?}");
            for (other, there) in &items[i + 1..] {
                assert!(area.intersect(*there).is_empty(), "{id:?} is on {other:?}");
            }
        }
        assert!(rig.pane.stage.h > 100 && rig.pane.list_area.h > 100);
    }
}

#[test]
fn a_recording_that_cannot_be_read_can_still_be_cut() {
    let mut rig = Rig::new();
    let before = rig.window.clone();
    rig.act(|pane| pane.cannot_show());
    assert!(rig.window != before);
    rig.key(keys::RIGHT, SHIFT);
    rig.key(I, NONE);
    assert_eq!(rig.key(keys::S, CTRL), own(RecordingAsk::Save { as_new: false }));
}

#[test]
fn a_screen_reader_finds_the_buttons_and_the_captions() {
    let mut rig = Rig::new();
    rig.open_captions(three());
    let parts = rig.pane.readable();
    let texts: Vec<&str> = parts.iter().filter(|part| part.role == Role::Field).map(|part| part.value.as_str()).collect();
    assert_eq!(texts, ["one", "two", "three"]);
    for name in ["Timeline", "Play", "Split", "Save"] {
        assert!(parts.iter().any(|part| part.name == name), "no {name}");
    }
}

// Anything, in any order

#[test]
fn a_recording_in_any_order() {
    use crate::anything::{tries, User};
    let make = |seed| {
        User::new(seed, |dice| {
            let info = RecordingInfo { duration: s(*dice.one_of(&[0.04, 0.6, 20.0, 9000.0])), size: *dice.one_of(&[Size::new(640, 360), Size::new(16, 900)]), fps: 30.0, has_sound: dice.one_in(2) };
            let film = Box::new(Fake(Rc::new(RefCell::new(Tape::default()))));
            let max_bytes = dice.one_in(2).then_some(1_000_000);
            let setup = RecordingSetup { info, bytes: 2_500_000, is_new: dice.one_in(2), max_bytes, model_megabytes: 60, decimal: '.', screen_width: 1920, film };
            RecordingEditor::new(skin(dice.one_in(3)), setup)
        })
    };
    let play = |on: &mut User<RecordingEditor>| {
        for _ in 0..150 {
            on.does_something(&mut |pane, ask, dice| match ask {
                RecordingAsk::Captions { are_open: true } => pane.start_captions(dice.one_in(2)),
                RecordingAsk::WriteCaptions => match dice.below(3) {
                    0 => pane.captions_failed("no"),
                    1 => pane.captions_progress(true, 0.3),
                    _ => pane.captions_written((0..dice.below(40)).map(|n| Caption { from: s(n as f64 * 0.5), to: s(n as f64 * 0.5 + 0.4), text: format!("words {n}") }).collect()),
                },
                RecordingAsk::Save { .. } => {
                    let plan = pane.plan();
                    let mut last = Duration::ZERO;
                    for part in plan.timeline.kept() {
                        assert!(part.from >= last && part.length() > Duration::ZERO, "parts in order, and none is empty: {:?}", plan.timeline);
                        last = part.from + part.length();
                    }
                    assert!(!plan.timeline.kept().is_empty(), "something is left");
                    if dice.one_in(2) { pane.progress(0.5) } else { pane.failed(&Error::TooLong) }
                }
                _ => Reaction::default(),
            });
            if on.pane.is_saving() && on.dice.one_in(4) {
                on.hears(|pane| pane.failed(&Error::Cancelled));
            }
        }
    };
    tries(3, make, |on| &on.did, play);
}
