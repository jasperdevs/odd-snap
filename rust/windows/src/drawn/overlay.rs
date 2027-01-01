//! The window of the capture screen. It is made once and stays hidden between captures, because making a window takes
//! longer than showing one.

use super::{fonts, now, Float};
use oddsnap_core::bar::Bar;
use oddsnap_core::canvas::Canvas;
use oddsnap_core::capture::{CaptureScreen, Named, Options, Outcome};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::icons::IconCache;
use oddsnap_core::image::Image;
use oddsnap_core::prompt::Prompt;
use oddsnap_core::look::{Color, Look};
use oddsnap_core::settings::Settings;
use oddsnap_core::tools::{arrange, Kind as ToolKind, ALL, PINNED};
use oddsnap_desktop::screen::{self, Monitor};
use oddsnap_desktop::surface::{self, InCaptures, Input, Kind};
use oddsnap_desktop::{caught, clipboard, events, input, shortcuts, window_list, Handle, NO_WINDOW};
use oddsnap_editor::board::Words;
use oddsnap_editor::capture_board::{CaptureBoard, Step, Want};
use oddsnap_editor::{toolset, Choices, Mouse, What};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Pixels in the 4 KB that a system gives at once.
const PAGE: usize = 1024;
const TIP: usize = 1;
const TIP_DELAY: u32 = 80;
/// Something on the board moves on its own.
const TICK: usize = 2;
/// Escape was pressed before anyone saw it.
const NEVER_MIND: usize = 3;
/// Nobody waits for a capture, so the next one is made ready.
const AGAIN: usize = 4;
const AGAIN_AFTER: u32 = 700;
const ESCAPE: u32 = 0x1B;
/// The number of Escape as a shortcut.
const CANCEL: i32 = -20;

struct Open {
    /// The part of the screen that is covered.
    area: Rect,
    /// The parts of a window are being looked for.
    looking: bool,
    capture: CaptureBoard,
    shown: Vec<u32>,
    /// When the timer comes.
    due: Option<u64>,
    /// The button that is held belongs to a pen.
    is_pen: bool,
    /// Where the caret was, and what screen readers were told.
    caret: Option<Rect>,
}

/// Memory that is new takes longer than what is drawn in it, so it is all touched here.
fn new_memory(length: usize) -> Vec<u32> {
    let mut pixels = vec![0; length];
    pixels.iter_mut().step_by(PAGE).for_each(|pixel| *pixel = std::hint::black_box(0));
    pixels
}

type Done = Box<dyn FnMut(Outcome, &CaptureBoard)>;

struct State {
    open: Option<Open>,
    /// Another capture has another number.
    number: usize,
    icons: IconCache,
    done: Done,
    /// What `shown` was in the last capture. New memory of that size takes longer than drawing in it.
    spare: Vec<u32>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static WINDOW: Cell<Handle> = const { Cell::new(NO_WINDOW) };
    static READY_FOR: Cell<Rect> = const { Cell::new(Rect::EMPTY) };
    static CLICKED: Cell<Option<(Instant, Point)>> = const { Cell::new(None) };
}

const LONGEST_START: Duration = Duration::from_secs(3);

/// A click on the icon starts a capture. The second one of a double click would land on the capture screen, which is that
/// fast, and take the whole monitor.
pub fn clicked(at: Point) {
    CLICKED.set(Some((Instant::now(), at)));
}

fn is_second_click(at: Point) -> bool {
    CLICKED.take().is_some_and(|(when, first)| when.elapsed() < Duration::from_millis(500) && (at.x - first.x).abs().max((at.y - first.y).abs()) <= 8)
}

/// Whether Escape was pressed since this was asked last. Asked once when a capture starts, so that only what comes after
/// it counts.
pub fn was_escape_pressed() -> bool {
    input::was_pressed(ESCAPE)
}

/// The bar without what is behind it. `room` is any memory as large as the screen, `width` pixels wide.
fn bar_alone(bar: &Bar, look: &Look, tool: &str, color: Color, room: &mut [u32], width: i32, icons: &mut IconCache) -> Image {
    let (place, height) = (bar.area, room.len() as i32 / width);
    let mut on = |under: u32| {
        let rows = place.y as usize * width as usize..place.bottom() as usize * width as usize;
        room[rows.clone()].fill(under);
        bar.draw(&mut Canvas::new(room, width, height, place), icons, look, tool, None, color);
        let row = |row: &[u32]| row[place.x as usize..place.right() as usize].to_vec();
        room[rows].chunks_exact(width as usize).flat_map(row).collect::<Vec<u32>>()
    };
    let (on_black, on_white) = (on(0xFF00_0000), on(0xFFFF_FFFF));
    // The difference between the two says how solid it is.
    let alone = |(black, white): (u32, u32)| (255 - ((white >> 8 & 255).saturating_sub(black >> 8 & 255))) << 24 | black & 0xFF_FFFF;
    Image { pixels: on_black.into_iter().zip(on_white).map(alone).collect(), width: place.w, height: place.h }
}

/// How a capture starts, with texts in the language of the user.
pub struct Start<'a> {
    pub tool: &'a str,
    /// For each tool, and each other button of the bar.
    pub names: Vec<Named>,
    pub right_to_left: bool,
    /// "Capture" and "Cancel", for changing an area before it is taken.
    pub adjust: Option<[String; 2]>,
    /// For a recording or scrolling, in place of the tools.
    pub prompt: Option<Prompt>,
    /// Everything in the settings file, and the words of the user, once something is drawn.
    pub settings: Rc<dyn Fn() -> Value>,
    pub words: Words,
}

pub struct Overlay {
    pub window: Handle,
}

fn with<T>(act: impl FnOnce(&mut Open) -> T) -> Option<T> {
    STATE.with(|s| s.try_borrow_mut().ok()?.as_mut()?.open.as_mut().map(act))
}

impl Overlay {
    /// `done` gets what was chosen, and what was drawn.
    pub fn new(done: impl FnMut(Outcome, &CaptureBoard) + 'static) -> Option<Self> {
        let start = surface::Start {
            kind: Kind::Cover, area: Rect::new(0, 0, 1, 1), blends: false, is_click_through: false, in_captures: InCaptures::Usually, right_to_left: false,
        };
        let window = surface::open(start, Rc::new(hears))?;
        WINDOW.set(window);
        STATE.set(Some(State { open: None, number: 0, icons: IconCache::default(), done: Box::new(done), spare: Vec::new() }));
        Some(Self { window })
    }

    pub fn choose_tool(&self, tool: &str) {
        handle(|s| s.choose_tool(tool));
    }

    /// It asks for an area for something else than a screenshot.
    pub fn has_prompt(&self) -> bool {
        with(|open| open.capture.screen().has_prompt()) == Some(true)
    }

    pub fn is_open(&self) -> bool {
        with(|_| ()).is_some()
    }

    /// Nobody captures for a while.
    pub fn give_memory_back(&self) {
        if !self.is_open() {
            surface::stop_timer(self.window, AGAIN);
            surface::hide(self.window);
        }
        STATE.with_borrow_mut(|s| if let Some(s) = s { s.spare = Vec::new() });
    }

    /// Does what the next capture of this area does not have to do then.
    pub fn get_ready(&self, area: Rect) {
        if self.is_open() || area.is_empty() || !surface::can_leave_out() || screen::is_full(area) {
            return;
        }
        surface::get_ready(self.window, area);
        let length = area.w as usize * area.h as usize;
        STATE.with_borrow_mut(|s| if let Some(s) = s.as_mut().filter(|s| s.spare.len() != length) { s.spare = new_memory(length) });
    }

    /// Shows the frozen picture with the bar on it. Where the system can leave windows out of pictures of the screen, the bar
    /// is there while that one is still coming. The bar is on the monitor with the pointer. `frozen` waits
    /// for the picture and is asked as late as possible. False without one, or when it is not that of the area.
    pub fn open(&self, monitor: &Monitor, area: Rect, frozen: impl FnOnce() -> Option<Image>, settings: &Settings, start: Start) -> bool {
        if area.is_empty() {
            return false;
        }
        let mut shown = STATE.with_borrow_mut(|s| std::mem::take(&mut s.as_mut().unwrap().spare));
        if shown.len() != area.w as usize * area.h as usize {
            shown = new_memory(area.w as usize * area.h as usize);
        }
        // The window comes above everything, which a game can take badly before its picture is there.
        let is_early = !screen::is_full(area);
        let look = screen::look(monitor.scale * settings.ui_scale);
        let work = Rect::new(monitor.work.x - area.x, monitor.work.y - area.y, monitor.work.w, monitor.work.h);
        let tools = arrange(settings.tool_order.as_deref(), settings.enabled_tools.as_deref());
        let pinned: Vec<&str> = settings.pinned_tools.as_ref().map_or(PINNED.to_vec(), |ids| ids.iter().map(String::as_str).collect());
        let here = |r: Rect| Rect::new(r.x - area.x, r.y - area.y, r.w, r.h).intersect(Rect::new(0, 0, area.w, area.h));
        let monitors = screen::monitors();
        let works = monitors.iter().map(|m| (here(m.work), screen::look(m.scale * settings.ui_scale)));
        let (works, looks) = works.filter(|(work, _)| !work.is_empty()).unzip();
        let options = Options {
            magnifier: settings.magnifier,
            guides: settings.guides,
            center_shape: settings.center_shape,
            adjust: start.adjust,
            prompt: start.prompt,
            monitors: monitors.iter().map(|m| Rect::new(m.area.x - area.x, m.area.y - area.y, m.area.w, m.area.h)).collect(),
            works,
            looks,
            origin: Point { x: area.x, y: area.y },
            right_to_left: start.right_to_left,
        };
        let bar = Bar::new(&tools, &pinned, work, settings.side, &look);
        // The names of the fonts are not needed for this, and asking for them takes time.
        let color = Choices::read(&(start.settings)(), &[]).style.color;
        let has_bar = options.prompt.is_none() && !bar.area.is_empty() && bar.area.intersect(Rect::new(0, 0, area.w, area.h)) == bar.area;
        let bar_first = (is_early && has_bar && surface::can_leave_out()).then(|| {
            let tool = ALL.iter().find(|tool| tool.id == start.tool && tool.kind != ToolKind::Action).map_or("rect", |tool| tool.id);
            let alone = STATE.with_borrow_mut(|s| bar_alone(&bar, &look, tool, color, &mut shown, area.w, &mut s.as_mut().unwrap().icons));
            Float::picture(Point { x: area.x + bar.area.x, y: area.y + bar.area.y }, &alone, InCaptures::Never)
        });
        if is_early {
            surface::get_ready(self.window, area);
        }
        let mut capture = CaptureScreen::new(area.w, area.h, bar, look, options, fonts());
        capture.set_names(start.names);
        let (all_settings, words, ui_scale) = (start.settings, start.words, settings.ui_scale);
        let make = move || {
            let settings = all_settings();
            let families = fonts().borrow_mut().families();
            oddsnap_editor::Options {
                tools: tools.clone(),
                shortcuts: toolset::shortcuts(&settings),
                choices: Choices::read(&settings, &families),
                in_editor: false,
                ui_scale,
                fonts: fonts(),
                words: words.clone(),
            }
        };
        // Those that are there now are in the picture.
        let early_windows = (is_early && settings.detect_windows).then(|| window_list::all(area, self.window));
        let frozen = frozen().filter(|frozen| (frozen.width, frozen.height) == (area.w, area.h));
        let Some(frozen) = frozen else {
            surface::hide(self.window);
            STATE.with_borrow_mut(|s| s.as_mut().unwrap().spare = shown);
            return false;
        };
        // Lines drawn by hand look different each time.
        let mut capture = CaptureBoard::new(capture, frozen, look, now() as i32, color, Box::new(make));
        // It is not on the screen yet.
        let _ = capture.choose_tool(start.tool);
        let all = Rect::new(0, 0, area.w, area.h);
        STATE.with_borrow_mut(|s| {
            let s = s.as_mut().unwrap();
            capture.draw(&mut shown, &mut s.icons, all);
            s.number += 1;
        });

        let is_wanted = !was_escape_pressed();
        if is_wanted {
            if !is_early {
                surface::get_ready(self.window, area);
            }
            surface::draw(self.window, &shown, (area.w, area.h), all);
            surface::set_cursor(self.window, Some(capture.cursor()));
            surface::set_readable(self.window, capture.readable());
        }
        let open = Open { area, looking: false, capture, shown, due: None, is_pen: false, caret: None };
        STATE.with_borrow_mut(|s| s.as_mut().unwrap().open = Some(open));
        if let Some(windows) = early_windows.clone() {
            with(|open| open.capture.set_windows(windows));
        }
        if !is_wanted {
            // Nobody has seen it yet, and nobody will. It ends later, because the caller is not done.
            surface::set_timer(self.window, NEVER_MIND, 1);
            return true;
        }
        surface::show(self.window, true);
        drop(bar_first);
        // On a slow computer a second click is heard only now, however long ago it was.
        CLICKED.set(CLICKED.get().filter(|(when, _)| when.elapsed() < LONGEST_START).map(|(_, at)| (Instant::now(), at)));
        // Also while another program has the keyboard. Windows is asked in another way.
        if cfg!(unix) {
            shortcuts::take_for_now(&[(CANCEL, "_cancelCapture", ESCAPE, "Cancel")]);
        }
        // Not earlier, so nobody waits for it. No input can come in between.
        if settings.detect_windows && early_windows.is_none() {
            let windows = window_list::all(area, self.window);
            with(|open| open.capture.set_windows(windows));
        }
        true
    }

    /// What the window shows now.
    #[cfg(test)]
    pub fn picture(&self) -> Option<Image> {
        with(|open| Image { pixels: open.shown.clone(), width: open.area.w, height: open.area.h })
    }
}

/// Lets the capture screen handle something and draws what changed. False when it meant nothing, or without a capture.
fn handle(act: impl FnOnce(&mut CaptureBoard) -> Step) -> bool {
    let window = WINDOW.get();
    let step = caught::run(|| {
        STATE.with_borrow_mut(|s| {
            let s = s.as_mut()?;
            let open = s.open.as_mut()?;
            let step = act(&mut open.capture);
            if !step.redraw.is_empty() {
                open.capture.draw(&mut open.shown, &mut s.icons, step.redraw);
                surface::draw(window, &open.shown, (open.area.w, open.area.h), step.redraw);
            }
            let caret = open.capture.caret_area();
            let caret = (std::mem::replace(&mut open.caret, caret) != caret).then_some(caret);
            surface::set_cursor(window, Some(open.capture.cursor()));
            // A timer that is set again with every move of the mouse would never come.
            if let Some(next) = open.capture.next_tick().map(|wait| now() + wait).filter(|next| open.due.is_none_or(|due| due > *next)) {
                open.due = Some(next);
                surface::set_timer(window, TICK, next.saturating_sub(now()).clamp(1, 60_000) as u32);
            }
            let readable = (!step.redraw.is_empty()).then(|| open.capture.readable());
            Some((step, readable, caret))
        })
    });
    let Some(step) = step else {
        // It covers the whole screen, so it must not stay after a mistake.
        finish(Outcome::Cancelled);
        return false;
    };
    let Some((step, readable, caret)) = step else { return false };
    // What writes Chinese can end a word in it, and that comes here again.
    if let Some(caret) = caret {
        surface::set_caret(window, caret);
    }
    if let Some(readable) = readable {
        surface::set_readable(window, readable);
    }
    match step.want {
        Some(Want::CopyText(text)) => {
            // The log has it when that fails.
            let _ = clipboard::copy_text(&text);
        }
        Some(Want::PasteText) => paste(),
        None => {}
    }
    if let Some(outcome) = step.outcome {
        finish(outcome);
    }
    step.taken
}

fn paste() {
    if let Some(text) = clipboard::text() {
        handle(|capture| capture.text(&text));
    }
}

fn finish(outcome: Outcome) {
    let Some(mut open) = STATE.with_borrow_mut(|s| s.as_mut().and_then(|s| s.open.take())) else { return };
    let window = WINDOW.get();
    for timer in [TIP, TICK, NEVER_MIND] {
        surface::stop_timer(window, timer);
    }
    shortcuts::release(CANCEL..=CANCEL);
    surface::hide(window);
    surface::set_caret(window, None);
    caught::run(|| open.capture.finish());
    // It may show messages or start a new capture, so nothing can be borrowed while it runs.
    let done = STATE.with_borrow_mut(|s| s.as_mut().map(|s| std::mem::replace(&mut s.done, Box::new(|_, _| {}))));
    if let Some(mut done) = done {
        caught::run(|| done(outcome, &open.capture));
        STATE.with_borrow_mut(|s| s.as_mut().unwrap().done = done);
    }
    // The callback can have opened the next one already, which made its own.
    STATE.with_borrow_mut(|s| if let Some(s) = s { s.spare = open.shown });
    if surface::can_leave_out() {
        surface::set_timer(window, AGAIN, AGAIN_AFTER);
        READY_FOR.set(open.area);
    }
}

/// For Escape where it comes like a shortcut. False when it is something else.
pub fn shortcut(id: i32) -> bool {
    if id == CANCEL {
        handle(|capture| capture.key(ESCAPE, input::held(), now()));
    }
    id == CANCEL
}

fn mouse(what: What, at: Point) -> bool {
    let pen = with(|open| open.is_pen) == Some(true);
    handle(|capture| capture.mouse(Mouse { what, at, held: input::held(), pen, now: now() }))
}

/// Asks a program for the parts of its window when they are wanted.
fn look_for_parts() {
    let wanted = with(|open| {
        if open.looking {
            return None;
        }
        let wanted = open.capture.screen().wants_parts()?;
        open.looking = true;
        Some((wanted, open.area))
    });
    let Some(((of, at), area)) = wanted.flatten() else { return };
    let number = STATE.with_borrow(|s| s.as_ref().map(|s| s.number));
    std::thread::spawn(move || {
        let on_screen = Rect::new(of.x + area.x, of.y + area.y, of.w, of.h);
        let program = window_list::at(on_screen);
        let found = program.map(|program| window_list::parts_around(program, Point { x: at.x + area.x, y: at.y + area.y }));
        let parts: Vec<Rect> = found.unwrap_or_default().iter().map(|r| Rect::new(r.x - area.x, r.y - area.y, r.w, r.h)).collect();
        events::post(move || {
            if STATE.with_borrow(|s| s.as_ref().map(|s| s.number)) != number {
                return;
            }
            with(|open| open.looking = false);
            handle(|s| s.with_screen(|s| s.set_parts(of, at, &parts)));
            // The pointer can be somewhere else by now.
            look_for_parts();
        });
    });
}

fn hears(window: Handle, input: Input) -> bool {
    match input {
        Input::Move { at, .. } => {
            mouse(What::Move, at);
            if with(|open| open.capture.screen().waits_for_tip()) == Some(true) {
                surface::set_timer(window, TIP, TIP_DELAY);
            }
            look_for_parts();
        }
        Input::Leave => {
            // It also comes when something appears under the pointer. Then the pointer is still here.
            let at = input::pointer();
            if let Some(area) = with(|open| open.area).filter(|area| !area.contains(at)) {
                mouse(What::Leave, Point { x: at.x - area.x, y: at.y - area.y });
            }
        }
        Input::Press { button: oddsnap_editor::MouseButton::Left, on_screen, .. } if is_second_click(on_screen) => {}
        Input::Press { button, at, clicks, is_pen, .. } => {
            with(|open| open.is_pen = is_pen);
            mouse(What::Press(button, clicks), at);
        }
        Input::Release { button, at, .. } => {
            mouse(What::Release(button), at);
            with(|open| open.is_pen = false);
        }
        Input::Wheel { steps, at } => {
            for _ in 0..steps.abs() {
                mouse(What::Wheel(steps > 0), at);
            }
            look_for_parts();
        }
        Input::Key { code, held, .. } => return handle(|s| s.key(code, held, now())),
        Input::Text(text) => {
            handle(|s| s.text(&text));
        }
        Input::Composing(text, caret) => {
            handle(|s| s.compose(&text, caret));
        }
        Input::Timer(TIP) => {
            handle(|s| s.with_screen(|s| s.show_tip()));
        }
        Input::Timer(AGAIN) => Overlay { window }.get_ready(READY_FOR.get()),
        Input::Timer(TICK) => {
            with(|open| open.due = None);
            handle(|s| s.tick(now()));
        }
        Input::LostMouse => {
            handle(|s| s.let_go());
        }
        // The system lost what the window showed.
        Input::Draw => {
            with(|open| surface::draw(window, &open.shown, (open.area.w, open.area.h), Rect::new(0, 0, open.area.w, open.area.h)));
        }
        // The picture no longer fits the monitor.
        Input::Timer(NEVER_MIND) | Input::ScreensChanged | Input::CloseWanted => {
            handle(CaptureBoard::cancel);
        }
        _ => {}
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_desktop::system::surface::{look_at, send};
    use oddsnap_editor::MouseButton;
    use std::path::Path;

    thread_local!(static ENDED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) });

    fn start(overlay: &Overlay) -> Rect {
        let monitor = screen::monitors()[0];
        let area = monitor.area;
        let settings = Settings::from(&Value::Null, Path::new(""));
        let start = Start { tool: "rect", names: Vec::new(), right_to_left: false, adjust: None, prompt: None, settings: Rc::new(|| Value::Null), words: Rc::new(str::to_owned) };
        assert!(overlay.open(&monitor, area, || screen::grab(area, false).ok(), &settings, start));
        area
    }

    #[test]
    fn it_covers_the_screen_until_an_area_is_chosen_or_escape() {
        let overlay = Overlay::new(|outcome, _| {
            let what = match outcome {
                Outcome::Cancelled => "cancelled",
                _ => "taken",
            };
            ENDED.with_borrow_mut(|all| all.push(what.into()));
        })
        .unwrap();
        assert!(!look_at(overlay.window).unwrap().is_shown);
        let area = start(&overlay);
        let made = look_at(overlay.window).unwrap();
        assert!(made.is_shown && made.start.area == area && made.picture.pixels.len() == (area.w * area.h) as usize && !made.readable.is_empty());
        let (from, to) = (Point { x: area.w / 3, y: area.h / 2 }, Point { x: area.w / 3 + 200, y: area.h / 2 + 100 });
        send(overlay.window, Input::Move { at: from, on_screen: from });
        send(overlay.window, Input::Press { button: MouseButton::Left, at: from, on_screen: from, clicks: 1, is_pen: false });
        send(overlay.window, Input::Move { at: to, on_screen: to });
        assert_eq!(look_at(overlay.window).unwrap().picture.pixels, overlay.picture().unwrap().pixels);
        send(overlay.window, Input::Release { button: MouseButton::Left, at: to, on_screen: to });
        assert!(!overlay.is_open() && !look_at(overlay.window).unwrap().is_shown);
        start(&overlay);
        assert!(overlay.is_open());
        send(overlay.window, Input::Key { code: ESCAPE, held: Default::default(), repeats: false });
        assert!(!overlay.is_open() && !look_at(overlay.window).unwrap().is_shown);
        ENDED.with_borrow(|all| assert_eq!(*all, ["taken", "cancelled"]));
        // The second click of a double click on the icon.
        clicked(from);
        start(&overlay);
        for clicks in [1, 2] {
            send(overlay.window, Input::Press { button: MouseButton::Left, at: from, on_screen: from, clicks, is_pen: false });
            assert!(overlay.is_open());
            if clicks == 1 {
                send(overlay.window, Input::Release { button: MouseButton::Left, at: from, on_screen: from });
                assert!(overlay.is_open());
            }
        }
        send(overlay.window, Input::Key { code: ESCAPE, held: Default::default(), repeats: false });
        // Another picture than the area does not start.
        let monitor = screen::monitors()[0];
        let start = Start { tool: "rect", names: Vec::new(), right_to_left: false, adjust: None, prompt: None, settings: Rc::new(|| Value::Null), words: Rc::new(str::to_owned) };
        assert!(!overlay.open(&monitor, area, || Some(Image { pixels: Vec::new(), width: 0, height: 0 }), &Settings::from(&Value::Null, Path::new("")), start));
    }
}
