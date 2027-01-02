//! No system: windows are only in memory, and a test says what happens to them.

pub mod events {
    use crate::events::Event;
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    /// Only Windows has this.
    pub fn look_first<F>(_takes: F) {}

    type Act = Box<dyn FnOnce() + Send>;
    static WAITING: Mutex<Vec<(std::thread::ThreadId, Act)>> = Mutex::new(Vec::new());
    static MAIN: Mutex<Option<std::thread::ThreadId>> = Mutex::new(None);

    thread_local! {
        static HAPPENED: Cell<Option<fn(Event)>> = const { Cell::new(None) };
        static TIMERS: RefCell<BTreeMap<usize, u32>> = const { RefCell::new(BTreeMap::new()) };
    }

    pub fn start(happened: fn(Event)) -> Result<(), String> {
        HAPPENED.set(Some(happened));
        *MAIN.lock().unwrap() = Some(std::thread::current().id());
        Ok(())
    }

    pub fn happen(event: Event) {
        if let Some(happened) = HAPPENED.get() {
            happened(event);
        }
    }

    pub fn run() {
        do_waiting();
    }

    pub fn quit() {}

    /// Each test has a thread of its own, and is the main one for what it posts itself.
    pub fn post(act: Act) {
        let here = std::thread::current().id();
        WAITING.lock().unwrap().push((here, act));
    }

    pub fn do_waiting() {
        let (here, main) = (std::thread::current().id(), *MAIN.lock().unwrap());
        loop {
            let next = {
                let mut all = WAITING.lock().unwrap();
                let at = all.iter().position(|(from, _)| *from == here || main == Some(here));
                at.map(|at| all.remove(at).1)
            };
            let Some(act) = next else { return };
            act();
        }
    }

    pub fn timer(which: usize, milliseconds: u32) {
        TIMERS.with_borrow_mut(|all| all.insert(which, milliseconds));
    }

    pub fn stop_timer(which: usize) -> bool {
        TIMERS.with_borrow_mut(|all| all.remove(&which)).is_some()
    }

    pub fn wait_until(is_done: &dyn Fn() -> bool) {
        while !is_done() {
            do_waiting();
            std::thread::yield_now();
        }
    }
}

pub mod surface {
    use crate::events::Handle;
    use crate::surface::{Input, Listener, Start};
    use oddsnap_core::geometry::{Point, Rect};
    use oddsnap_core::image::Image;
    use oddsnap_core::look::Color;
    use oddsnap_core::readable::Readable;
    use oddsnap_editor::Cursor;
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;
    use std::path::Path;
    use std::rc::Rc;

    #[derive(Clone)]
    pub struct Made {
        pub start: Start,
        pub title: String,
        pub picture: Image,
        pub is_shown: bool,
        pub opacity: f32,
        pub color: Option<Color>,
        pub cursor: Option<Cursor>,
        pub caret: Option<Rect>,
        pub timers: BTreeMap<usize, u32>,
        pub readable: Vec<Readable>,
        pub wants_draw: bool,
        listener: Rc<Listener>,
    }

    thread_local! {
        static OPEN: RefCell<BTreeMap<u64, Made>> = const { RefCell::new(BTreeMap::new()) };
        static NEXT: Cell<u64> = const { Cell::new(1) };
        static ACTIVE: Cell<Handle> = const { Cell::new(crate::events::NO_WINDOW) };
    }

    fn with<T>(window: Handle, act: impl FnOnce(&mut Made) -> T) -> Option<T> {
        OPEN.with_borrow_mut(|open| open.get_mut(&window.0).map(act))
    }

    pub fn look_at(window: Handle) -> Option<Made> {
        with(window, |made| made.clone())
    }

    pub fn all() -> Vec<Handle> {
        OPEN.with_borrow(|open| open.keys().map(|id| Handle(*id)).collect())
    }

    /// As if the system said it.
    pub fn send(window: Handle, input: Input) -> bool {
        let listener = with(window, |made| made.listener.clone());
        listener.is_some_and(|listener| listener(window, input))
    }

    /// The time is over. False when it was not running.
    pub fn ring(window: Handle, which: usize) -> bool {
        let was_there = with(window, |made| made.timers.remove(&which).is_some()) == Some(true);
        if was_there {
            send(window, Input::Timer(which));
        }
        was_there
    }

    pub fn active() -> Handle {
        ACTIVE.get()
    }

    pub fn open(start: Start, listener: Rc<Listener>) -> Option<Handle> {
        let id = NEXT.replace(NEXT.get() + 1);
        let title = if let crate::surface::Kind::Titled { title, .. } = &start.kind { title.clone() } else { String::new() };
        let picture = Image { pixels: Vec::new(), width: 0, height: 0 };
        let made = Made {
            start, title, picture, is_shown: false, opacity: 1.0, color: None, cursor: None, caret: None, timers: BTreeMap::new(), readable: Vec::new(), wants_draw: false, listener,
        };
        OPEN.with_borrow_mut(|open| open.insert(id, made));
        Some(Handle(id))
    }

    pub fn close(window: Handle) {
        let gone = OPEN.with_borrow_mut(|open| open.remove(&window.0));
        if let Some(gone) = gone {
            (gone.listener)(window, Input::Gone);
        }
    }

    pub fn show(window: Handle, activates: bool) {
        with(window, |made| made.is_shown = true);
        if activates {
            activate(window);
        }
    }

    pub fn hide(window: Handle) {
        with(window, |made| made.is_shown = false);
    }

    pub fn draw(window: Handle, pixels: &[u32], size: (i32, i32), _part: Rect) {
        assert_eq!(pixels.len(), size.0 as usize * size.1 as usize);
        with(window, |made| {
            made.picture = Image { pixels: pixels.to_vec(), width: size.0, height: size.1 };
            (made.start.area.w, made.start.area.h) = size;
        });
    }

    pub fn want_draw(window: Handle) {
        with(window, |made| made.wants_draw = true);
    }

    /// The next picture of the monitor. False when nobody waited for it.
    pub fn next_picture(window: Handle) -> bool {
        let wanted = with(window, |made| std::mem::take(&mut made.wants_draw)) == Some(true);
        if wanted {
            send(window, Input::Draw);
        }
        wanted
    }

    pub fn fill(window: Handle, color: Color) {
        with(window, |made| made.color = Some(color));
    }

    pub fn add_shadow(_window: Handle) {}

    pub fn set_glass(_window: Handle, _look: &oddsnap_core::look::Look, _area: Rect, _solid: &[Rect]) {}

    pub fn keep_out(_keeps: bool) {}

    pub fn set_opacity(window: Handle, opacity: f32) {
        with(window, |made| made.opacity = opacity);
    }

    pub fn place(window: Handle, area: Rect) {
        let before = with(window, |made| std::mem::replace(&mut made.start.area, area));
        if before.is_some_and(|before| (before.w, before.h) != (area.w, area.h)) {
            send(window, Input::Resized(area.w, area.h));
        }
    }

    pub fn area(window: Handle) -> Rect {
        with(window, |made| made.start.area).unwrap_or(Rect::EMPTY)
    }

    pub fn frame(_scale: f32, _can_be_sized: bool) -> [i32; 4] {
        [1, 31, 1, 1]
    }

    pub fn scale(_window: Handle) -> f32 {
        1.0
    }

    pub fn activate(window: Handle) {
        let before = ACTIVE.replace(window);
        if before != window {
            send(before, Input::Focus(false));
            send(window, Input::Focus(true));
        }
    }

    pub fn raise(_window: Handle) {}

    pub fn set_title(window: Handle, title: &str) {
        with(window, |made| made.title = title.to_owned());
    }

    pub fn color_title(_window: Handle, _color: Color, _is_dark: bool) {}

    pub fn set_cursor(window: Handle, cursor: Option<Cursor>) {
        with(window, |made| made.cursor = cursor);
    }

    pub fn set_caret(window: Handle, caret: Option<Rect>) {
        with(window, |made| made.caret = caret);
    }

    pub fn take_files(_window: Handle) {}

    pub fn set_timer(window: Handle, which: usize, milliseconds: u32) {
        with(window, |made| made.timers.insert(which, milliseconds));
    }

    pub fn next_frame(window: Handle, which: usize) {
        set_timer(window, which, 16);
    }

    pub fn stop_timer(window: Handle, which: usize) {
        with(window, |made| made.timers.remove(&which));
    }

    pub fn set_readable(window: Handle, parts: Vec<Readable>) {
        with(window, |made| made.readable = parts);
    }

    pub fn drag(_window: Handle, _file: &Path, _picture: Option<&Image>) -> Result<bool, String> {
        Ok(true)
    }

    pub fn hide_from_picture() -> Vec<Handle> {
        Vec::new()
    }

    pub fn show_again(_windows: &[Handle]) {}

    pub fn flash(_area: Rect, _outline: Option<Vec<Point>>, _is_window: bool, _length: f64, _level: fn(f64) -> f64) {}

    pub fn can_blend() -> bool {
        true
    }
}

pub mod screen {
    use crate::events::Handle;
    use crate::screen::Monitor;
    use oddsnap_core::geometry::{Point, Rect};
    use oddsnap_core::image::Image;
    use oddsnap_core::look::Color;

    pub fn monitors() -> Vec<Monitor> {
        vec![Monitor { id: 1, area: Rect::new(0, 0, 1920, 1080), work: Rect::new(0, 0, 1920, 1040), scale: 1.0, is_main: true, refresh_rate: 60 }]
    }

    pub fn can_capture() -> bool {
        true
    }

    pub fn ask_to_capture() {}

    pub fn grab(area: Rect, _pointer: bool) -> Result<Image, String> {
        let pixel = |i: i32| 0xFF00_0000 | (((area.x + i % area.w) as u32 & 255) << 16) | (((area.y + i / area.w) as u32 & 255) << 8);
        Ok(Image { pixels: (0..area.w * area.h).map(pixel).collect(), width: area.w, height: area.h })
    }

    pub fn grab_window(_window: Handle) -> Result<Image, String> {
        Err("There are no windows.".into())
    }

    pub fn pointer_picture() -> Option<(Image, Point)> {
        None
    }

    pub fn draw_pointer(pixels: &mut [u32], area: Rect) {
        if let Some(pointer) = pointer_picture() {
            crate::screen::put_pointer(pixels, area, pointer);
        }
    }

    pub const STYLE: oddsnap_core::look::Style = oddsnap_core::look::Style::Windows;

    pub fn is_dark() -> bool {
        true
    }

    pub fn accent() -> Option<Color> {
        None
    }

    pub fn has_contrast() -> bool {
        false
    }

    pub fn contrast_theme(_scale: f32) -> Option<oddsnap_core::look::Look> {
        None
    }

    pub fn reduces_motion() -> bool {
        false
    }

    pub fn can_span() -> bool {
        true
    }

    pub fn wallpaper() -> Option<std::path::PathBuf> {
        None
    }

    pub fn asks_for_wallpaper() -> bool {
        false
    }

    pub fn wallpaper_anyway() -> Option<std::path::PathBuf> {
        wallpaper()
    }
}

pub mod menu {
    use crate::events::Handle;
    use crate::menu::{Corner, Row};
    use oddsnap_core::geometry::Point;
    use oddsnap_core::look::Look;
    use std::cell::{Cell, RefCell};

    thread_local! {
        static NEXT: Cell<Option<usize>> = const { Cell::new(None) };
        static SHOWN: RefCell<Vec<Row>> = const { RefCell::new(Vec::new()) };
    }

    /// What is chosen in the next menu.
    pub fn choose(id: Option<usize>) {
        NEXT.set(id);
    }

    pub fn shown() -> Vec<Row> {
        SHOWN.with_borrow(Clone::clone)
    }

    pub fn show(_owner: Handle, rows: &[Row], _at: Point, _corner: Corner, _right_to_left: bool, _look: &Look) -> Option<usize> {
        SHOWN.set(rows.to_vec());
        NEXT.take()
    }

    pub fn close() {}
}

pub mod tray {
    use crate::menu::Row;

    pub struct Tray;

    impl Tray {
        pub fn new(_tip: &str) -> Self {
            Self
        }

        pub fn add(&self) {}

        pub fn change(&mut self, _tip: &str, _dot: bool) {}

        pub fn set_menu(&self, _rows: Vec<Row>) {}

        pub fn tell(&self, _title: &str, _text: &str) {}
    }
}

pub mod shortcuts {
    pub fn listen(_starts: bool) {}

    pub fn release(_ids: std::ops::RangeInclusive<i32>) {}

    pub fn can_take_for_now() -> bool {
        true
    }

    pub fn take(_id: i32, _word: &'static str, _modifiers: u32, _key: u32, _name: &str) -> bool {
        true
    }

    pub fn update() -> bool {
        true
    }
}

pub mod clipboard {
    use oddsnap_core::image::Image;
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};

    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct Copied {
        pub picture: Option<Image>,
        pub text: Option<String>,
        pub file: Option<PathBuf>,
    }

    thread_local! {
        static NOW: RefCell<Copied> = RefCell::default();
    }

    pub fn now() -> Copied {
        NOW.with_borrow(Clone::clone)
    }

    pub fn is_own() -> bool {
        now() != Copied::default()
    }

    pub fn copy(image: &Image, path: Option<&Path>) -> bool {
        NOW.set(Copied { picture: Some(image.clone()), text: None, file: path.map(Path::to_owned) });
        true
    }

    pub fn copy_text(text: &str) -> bool {
        NOW.set(Copied { text: Some(text.to_owned()), ..Copied::default() });
        true
    }

    pub fn copy_file(path: &Path) -> bool {
        NOW.set(Copied { file: Some(path.to_owned()), ..Copied::default() });
        true
    }

    pub fn text() -> Option<String> {
        now().text
    }

    pub fn has_picture() -> bool {
        now().picture.is_some()
    }

    pub fn picture() -> Result<Option<Image>, String> {
        Ok(now().picture)
    }
}

pub mod files {
    use crate::events::Handle;
    use crate::files::Types;
    use std::path::{Path, PathBuf};

    pub fn ask_where_to_save(_owner: Handle, _now: Option<&Path>, _is_new: bool) -> Option<PathBuf> {
        None
    }

    pub fn ask_to_save(_owner: Handle, _name: &str, _types: Types, _ending: &str) -> Option<PathBuf> {
        None
    }

    pub fn ask_to_open(_owner: Handle, _title: &str, _types: Types) -> Option<PathBuf> {
        None
    }

    pub fn open(_what: &str) -> bool {
        false
    }

    pub fn show_in_folder(_path: &Path) {}

    pub fn delete_asked(_path: &Path) -> Result<bool, i32> {
        Ok(true)
    }

    pub fn is_in_use(_path: &Path) -> bool {
        false
    }

    pub fn recycle(_path: &Path) -> std::io::Result<bool> {
        Ok(false)
    }

    pub fn process_in_front() -> String {
        String::new()
    }

    pub fn seconds_here(moment: std::time::SystemTime) -> (i64, i32) {
        (moment.duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64), 0)
    }
}

pub mod this_pc {
    use crate::events::{Handle, NO_WINDOW};

    pub fn language() -> String {
        "en-US".into()
    }

    pub fn set_direction(_right_to_left: bool) {}

    pub fn date(moment: std::time::SystemTime) -> String {
        format!("{} days", super::files::seconds_here(moment).0 / 86400)
    }

    pub fn time(moment: std::time::SystemTime) -> String {
        format!("{} s", super::files::seconds_here(moment).0 % 86400)
    }

    pub fn has_game() -> bool {
        false
    }

    pub fn end_now() -> ! {
        std::process::exit(0)
    }

    pub fn is_in_front() -> bool {
        true
    }

    pub fn window_in_front() -> Handle {
        NO_WINDOW
    }

    pub fn set_language(_chosen: &str) {}

    pub fn give_memory_back() {}

    pub fn memory_in_use() -> Option<u64> {
        None
    }

    pub fn keep_awake(_why: &str) -> impl Send + 'static {}
}

pub mod window_list {
    use crate::events::Handle;
    use oddsnap_core::capture::Window;
    use oddsnap_core::geometry::{Point, Rect};

    pub fn all(_area: Rect, _except: Handle) -> Vec<Window> {
        Vec::new()
    }

    pub fn at(_area: Rect) -> Option<Handle> {
        None
    }

    pub fn in_front(_except: Handle) -> Result<(Handle, Rect), &'static str> {
        Err("Couldn't find the active window. Focus a visible app window and try again.")
    }

    pub fn parts_around(_window: Handle, _at: Point) -> Vec<Rect> {
        Vec::new()
    }

    pub fn activate(_window: Handle) {}
}

pub mod input {
    use oddsnap_core::geometry::Point;
    use oddsnap_drawing::Modifiers;
    use oddsnap_recording::overlay::InputOverlay;
    use std::cell::Cell;
    use std::sync::Arc;

    thread_local! {
        static POINTER: Cell<Point> = const { Cell::new(Point { x: 0, y: 0 }) };
        static HELD: Cell<Modifiers> = const { Cell::new(Modifiers { shift: false, ctrl: false, alt: false }) };
    }

    pub fn pointer() -> Point {
        POINTER.get()
    }

    pub fn move_pointer(to: Point) {
        POINTER.set(to);
    }

    pub fn is_key_down(_key: u32) -> bool {
        false
    }

    pub fn held() -> Modifiers {
        HELD.get()
    }

    pub fn hold(keys: Modifiers) {
        HELD.set(keys);
    }

    pub fn can_scroll() -> bool {
        true
    }

    pub fn scroll(_amount: i32) {}

    pub struct Watcher;

    impl Watcher {
        pub fn start(_overlay: Arc<InputOverlay>) -> oddsnap_recording::Result<Self> {
            Ok(Self)
        }
    }
}

pub mod recorded {
    use crate::recorded::Device;
    use oddsnap_core::geometry::Rect;
    use oddsnap_recording::source::{Heard, OpenCamera, OpenFrames, SoundSource};
    use oddsnap_recording::sound::SoundFormat;
    use oddsnap_recording::{Error, Report, Result};

    struct Silence;

    impl SoundSource for Silence {
        fn start(&mut self, _format: SoundFormat, _hear: Box<dyn FnMut(Heard) + Send>) -> Result<()> {
            Ok(())
        }

        fn stop(&mut self) {}
    }

    struct Still(Rect);

    impl oddsnap_recording::source::FrameSource for Still {
        fn take(&mut self, pixels: &mut [u32]) -> Result<()> {
            pixels.copy_from_slice(&super::screen::grab(self.0, false).map_err(Error::new)?.pixels);
            Ok(())
        }
    }

    pub fn prepare(_pointer: bool) -> std::result::Result<(), String> {
        Ok(())
    }

    pub fn cancel() {}

    pub fn screen(area: Rect, _pointer: bool, _compatible: bool, _report: Report) -> (OpenFrames, bool) {
        (Box::new(move || Ok(Box::new(Still(area)))), false)
    }

    pub fn microphones() -> Vec<Device> {
        Vec::new()
    }

    pub fn speakers() -> Vec<Device> {
        Vec::new()
    }

    pub fn microphone(_device: Option<String>) -> Box<dyn SoundSource> {
        Box::new(Silence)
    }

    pub fn desktop_sound(_device: Option<String>) -> Box<dyn SoundSource> {
        Box::new(Silence)
    }

    pub fn cameras() -> Result<Vec<Device>> {
        Ok(Vec::new())
    }

    pub fn camera(_device: Option<String>) -> OpenCamera {
        Box::new(|| Err(Error::new("There is no camera.")))
    }
}

pub mod open_with {
    use crate::events::Handle;
    use oddsnap_core::geometry::Rect;
    use oddsnap_core::image::Image;
    use std::path::Path;

    pub fn can_share() -> bool {
        true
    }

    pub fn share(_path: &Path, _beside: Rect, _words: &dyn Fn(&str) -> String) -> Result<(), String> {
        Ok(())
    }

    pub fn choose(_path: &Path) -> Result<bool, String> {
        Ok(false)
    }

    pub fn with(_path: &Path, _program: &Path) -> Result<(), String> {
        Ok(())
    }

    pub fn whole_path(path: &str) -> std::path::PathBuf {
        path.into()
    }

    pub fn print(_owner: Handle, _picture: Image, _failed: Box<dyn FnOnce(String) + Send>) -> Result<bool, String> {
        Ok(false)
    }
}

pub mod letters {
    pub use oddsnap_core::text::Boxes as SystemFonts;
}

pub mod reading {
    use oddsnap_core::image::Image;
    use oddsnap_core::read_text::Line;

    pub const NAME: &str = "winocr-v2";

    pub fn read(_image: &Image, _chosen: &str, _own: &str) -> Result<String, String> {
        Ok(String::new())
    }

    /// What tests want to be found in pictures.
    pub static FOUND: std::sync::Mutex<Vec<Line>> = std::sync::Mutex::new(Vec::new());

    pub fn lines(_image: &Image, _chosen: &str, _own: &str) -> Result<Vec<Line>, String> {
        Ok(FOUND.lock().unwrap().clone())
    }

    pub fn language(_chosen: &str, _own: &str) -> Option<(String, bool)> {
        Some(("en-US".into(), false))
    }

    pub fn longest_side() -> i32 {
        16384
    }

    pub fn languages() -> Vec<(String, String)> {
        vec![("en-US".into(), "English".into())]
    }
}

pub mod secrets {
    pub struct ThisUser;

    /// Everybody could read these.
    impl oddsnap_pages::Secrets for ThisUser {
        fn protect(&self, plain: &[u8]) -> Option<Vec<u8>> {
            Some(plain.iter().rev().copied().collect())
        }

        fn unprotect(&self, kept: &[u8]) -> Option<Vec<u8>> {
            self.protect(kept)
        }
    }
}

pub mod sounds {
    pub struct SystemSounds;

    /// It never makes a sound.
    impl oddsnap_sounds::System for SystemSounds {
        fn play(&self, _sound: &oddsnap_sounds::Sound, _enough: &dyn Fn(std::time::Duration) -> bool) -> oddsnap_sounds::Result<()> {
            Ok(())
        }

        fn read(&self, _path: &std::path::Path, _longest: std::time::Duration) -> oddsnap_sounds::Result<oddsnap_sounds::Sound> {
            Ok(oddsnap_sounds::Sound { rate: oddsnap_sounds::sound::RATE, channels: 1, samples: Vec::new() })
        }
    }
}

pub mod speaker {
    use crate::speaker::{Plays, PIECES};

    /// Takes what it is given, and nothing is heard. It never gets on with it, so it is full after a while.
    #[derive(Default)]
    pub struct Speaker {
        pieces: usize,
        bytes: u64,
    }

    impl Speaker {
        pub fn open() -> Option<Self> {
            Some(Self::default())
        }
    }

    impl Plays for Speaker {
        fn has_room(&self) -> bool {
            self.pieces < PIECES
        }

        fn write(&mut self, piece: &[u8]) -> bool {
            self.pieces += 1;
            self.bytes += piece.len() as u64;
            true
        }

        fn reset(&mut self) {
            *self = Self::default();
        }

        fn played(&self) -> u64 {
            self.bytes
        }
    }
}
