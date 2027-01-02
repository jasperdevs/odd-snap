//! How long the capture screen and the editor take for one move of the mouse, without what the system does to show it:
//! `drag_speed [part of a name]`. Middle, nearly the slowest (95 of 100) and slowest in milliseconds, how much was drawn
//! again on average, and a number that only changes with the pixels.

#[path = "../../pictures/examples/made_up/mod.rs"]
#[allow(dead_code)]
mod made_up;

use made_up::{print_of, screenshot};
use oddsnap_core::bar::{Bar, Side};
use oddsnap_core::capture::{self, CaptureScreen, CenterShape, Window};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::icons::IconCache;
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, Look};
use oddsnap_core::text::Boxes;
use oddsnap_core::tools::{ALL, PINNED};
use oddsnap_drawing::{Document, Modifiers};
use oddsnap_editor::board::SharedFonts;
use oddsnap_editor::editor::Settings;
use oddsnap_editor::{toolset, CaptureBoard, Choices, Editor, Mouse, MouseButton, Options, What};
use serde_json::json;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

const NONE: Modifiers = Modifiers { shift: false, ctrl: false, alt: false };

fn look() -> Look {
    Look::new(true, Color::rgb(76, 194, 255), 1.0)
}

fn options(in_editor: bool) -> Options {
    let fonts: SharedFonts = Rc::new(RefCell::new(Boxes));
    Options { tools: ALL.to_vec(), shortcuts: toolset::shortcuts(&json!({})), choices: Choices::read(&json!({}), &["Segoe UI".into()]), in_editor, ui_scale: 1.0, fonts, words: Rc::new(str::to_owned) }
}

enum On {
    Capture(Box<CaptureBoard>, IconCache),
    Editor(Box<Editor>),
}

struct Rig {
    on: On,
    window: Vec<u32>,
    now: u64,
}

impl Rig {
    fn capture(image: Image, guides: bool) -> Self {
        let all = Rect::new(0, 0, image.width, image.height);
        let how = capture::Options {
            magnifier: true,
            guides,
            center_shape: CenterShape::Free,
            monitors: vec![all],
            works: vec![],
            looks: vec![],
            origin: Point { x: 0, y: 0 },
            right_to_left: false,
            adjust: None,
            prompt: None,
        };
        let bar = Bar::new(&ALL, &PINNED, all, Side::Top, &look());
        let mut screen = CaptureScreen::new(image.width, image.height, bar, look(), how, options(false).fonts);
        screen.set_windows(vec![Window { area: Rect::new(all.w / 10, all.h / 5, all.w / 2, all.h / 2), can_be_taken: true }]);
        let window = vec![0; image.pixels.len()];
        let board = CaptureBoard::new(screen, image, look(), 1, Color::rgb(255, 0, 0), Box::new(|| options(false)));
        let mut rig = Self { on: On::Capture(Box::new(board), IconCache::default()), window, now: 0 };
        rig.draw(all);
        rig
    }

    fn editor(image: Image, size: (i32, i32)) -> Self {
        let settings = Settings { options: options(true), look: look(), has_contrast: false, can_save_as_new: true, can_restore: true };
        let editor = Editor::new(Document::new(image, Vec::new()), size, settings, 3);
        let mut rig = Self { on: On::Editor(Box::new(editor)), window: vec![0; (size.0 * size.1) as usize], now: 0 };
        rig.draw(Rect::new(0, 0, size.0, size.1));
        rig
    }

    fn draw(&mut self, area: Rect) {
        match &mut self.on {
            On::Capture(capture, icons) => capture.draw(&mut self.window, icons, area),
            On::Editor(editor) => editor.draw(&mut self.window, area),
        }
    }

    fn tool(&mut self, id: &str) {
        let redraw = match &mut self.on {
            On::Capture(capture, _) => capture.choose_tool(id).redraw,
            On::Editor(editor) => editor.choose_tool(id).redraw,
        };
        self.draw(redraw);
    }

    fn mouse(&mut self, what: What, at: Point) -> Rect {
        self.now += 8;
        let mouse = Mouse { what, at, held: NONE, pen: false, now: self.now };
        let redraw = match &mut self.on {
            On::Capture(capture, _) => capture.mouse(mouse).redraw,
            On::Editor(editor) => editor.mouse(mouse).redraw,
        };
        if !redraw.is_empty() {
            self.draw(redraw);
        }
        redraw
    }

    /// Moves along and says how long each move took.
    fn along(&mut self, name: &str, presses: bool, path: impl Iterator<Item = Point>) {
        let path: Vec<Point> = path.collect();
        self.mouse(What::Move, path[0]);
        if presses {
            self.mouse(What::Press(MouseButton::Left, 1), path[0]);
        }
        let mut drawn = 0i64;
        let mut times: Vec<f64> = path[1..]
            .iter()
            .map(|at| {
                let began = Instant::now();
                let redraw = self.mouse(What::Move, *at);
                drawn += i64::from(redraw.w) * i64::from(redraw.h);
                began.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        let count = times.len();
        times.sort_by(f64::total_cmp);
        let print = print_of(self.window.iter().copied());
        println!("{name:<40} {:>8.3} {:>8.3} {:>8.3}  {:>9}  {print:016x}", times[count / 2], times[count * 95 / 100], times[count - 1], drawn / count as i64);
    }
}

fn between(from: (i32, i32), to: (i32, i32), count: i32) -> impl Iterator<Item = Point> {
    (0..=count).map(move |i| Point { x: from.0 + (to.0 - from.0) * i / count, y: from.1 + (to.1 - from.1) * i / count })
}

fn scribble(w: i32, h: i32, count: i32) -> impl Iterator<Item = Point> {
    (0..=count).map(move |i| {
        let t = i as f32 / 40.0;
        Point { x: w / 2 + (t.cos() * (w as f32 * 0.35) * (0.5 + 0.5 * (t * 0.37).sin())) as i32, y: h / 2 + (t.sin() * h as f32 * 0.35) as i32 }
    })
}

fn main() {
    let wanted = std::env::args().nth(1).unwrap_or_default();
    for (w, h) in [(2560, 1440), (3840, 2160)] {
        let image = screenshot("desktop", w, h);
        let (from, to) = ((w / 20, h / 8), (w * 19 / 20, h * 19 / 20));
        let is_wanted = |name: &str| format!("{name} {h}").contains(&wanted);
        for (name, guides, tool, press) in [
            ("capture move", false, "rect", false),
            ("capture move guides", true, "rect", false),
            ("capture area", false, "rect", true),
            ("capture area guides", true, "rect", true),
            ("capture center", false, "center", true),
            ("capture picker", false, "picker", false),
        ] {
            if is_wanted(name) {
                let mut rig = Rig::capture(image.clone(), guides);
                rig.tool(tool);
                rig.along(&format!("{name} {h}"), press, between(if tool == "center" { (w / 2, h / 2) } else { from }, to, 150));
            }
        }
        if is_wanted("capture freeform") {
            let mut rig = Rig::capture(image.clone(), false);
            rig.tool("free");
            rig.along(&format!("capture freeform {h}"), true, scribble(w, h, 600));
        }
        for tool in ["rectShape", "circleShape", "arrow", "line", "blur", "highlight", "blackout", "spotlight", "ruler", "draw"] {
            for (place, size) in [("capture", None), ("editor", Some((w, h))), ("editor-small", Some((w / 2, h / 2)))] {
                let name = format!("{place} {tool}");
                if !is_wanted(&name) {
                    continue;
                }
                let (mut rig, (w, h)) = match size {
                    None => (Rig::capture(image.clone(), false), (w, h)),
                    Some(size) => (Rig::editor(image.clone(), size), size),
                };
                rig.tool(tool);
                if tool == "draw" {
                    rig.along(&format!("{name} {}", image.height), true, scribble(w, h, 3000));
                } else {
                    rig.along(&format!("{name} {}", image.height), true, between((w / 6, h / 6), (w * 5 / 6, h * 5 / 6), 150));
                }
            }
        }
        if is_wanted("start capture") {
            for _ in 0..3 {
                let began = Instant::now();
                let copy = image.clone();
                let cloned = began.elapsed().as_secs_f64() * 1000.0;
                let rig = Rig::capture(copy, false);
                println!("{:<40} {:>8.3} {cloned:>8.3}  {:016x}", format!("start capture {h}"), began.elapsed().as_secs_f64() * 1000.0 - cloned, print_of(rig.window.iter().copied()));
            }
        }
        if is_wanted("start editor") {
            for _ in 0..3 {
                let copy = image.clone();
                let began = Instant::now();
                let rig = Rig::editor(copy, (w * 3 / 4, h * 3 / 4));
                println!("{:<40} {:>8.3}  {:016x}", format!("start editor {h}"), began.elapsed().as_secs_f64() * 1000.0, print_of(rig.window.iter().copied()));
            }
        }
    }
}
