//! A scrolling capture: pictures of an area are joined while the page in it moves. The user scrolls, or holds Down.

use super::beside::{Beside, Heard};
use oddsnap_core::controls::Button;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::Color;
use oddsnap_desktop::{events, input, shortcuts};
use oddsnap_pictures::scroll::{Added, Stitcher};
use oddsnap_pictures::scrolling::{Next, Progress, Says, READ_FIRST};
use oddsnap_recording::source::OpenFrames;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_millis(100);
/// How far the page moves with each step while Down is held, of 120 for a whole turn of the wheel.
const STEP: i32 = 14;
const STEP_TIME: Duration = Duration::from_millis(16);
const FINISH: usize = 1;
/// Some pages only move by whole turns.
const TWO_TURNS: i32 = 240;
/// The capture screen is gone from the monitor only after the next picture of the system.
const UNTIL_GONE: Duration = Duration::from_millis(50);
const DOWN: u32 = 0x28;
const ENTER: u32 = 0x0D;
const ESCAPE: u32 = 0x1B;
const SPACE: u32 = 0x20;
/// Below those of the app and of the recording. No two of these are used at once.
const FIRST_KEY: i32 = -10;
const LAST_KEY: i32 = FIRST_KEY + 3;

/// Gets the page, or why there is none, on another thread. Not called when the user cancels.
pub type Done = Box<dyn FnOnce(Result<Image, String>) + Send>;

pub struct Start {
    /// On the screen.
    pub area: Rect,
    /// A picture only when the user asks for one.
    pub manual: bool,
    pub ui_scale: f32,
    pub text: Box<dyn Fn(&str) -> String>,
    pub frames: OpenFrames,
    /// No more pictures are taken. The page comes a moment later.
    pub stopped: Box<dyn Fn()>,
    pub done: Done,
}

enum Ask {
    Take,
    Finish,
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Run {
    /// Another one has another number.
    number: usize,
    windows: Beside,
    /// Gone means that nobody wants the page.
    ask: Sender<Ask>,
    manual: bool,
    text: Box<dyn Fn(&str) -> String>,
    stopped: Box<dyn Fn()>,
    progress: Progress,
    since: Instant,
    /// Down is held, and the page is scrolled.
    scrolls: Arc<AtomicBool>,
    /// How far that went since the last picture that was joined.
    ahead: Arc<AtomicI32>,
    /// Also ends that while Down is still held.
    is_over: Arc<AtomicBool>,
}

impl Drop for Run {
    fn drop(&mut self) {
        self.is_over.store(true, Ordering::Relaxed);
        shortcuts::release(FIRST_KEY..=LAST_KEY);
    }
}

thread_local! {
    static RUN: RefCell<Option<Run>> = const { RefCell::new(None) };
}

fn with<T>(act: impl FnOnce(&mut Run) -> T) -> Option<T> {
    RUN.with(|run| run.try_borrow_mut().ok()?.as_mut().map(act))
}

pub fn is_open() -> bool {
    with(|_| ()).is_some()
}

fn buttons(text: &dyn Fn(&str) -> String, manual: bool) -> Vec<Button> {
    let button = |id, icon, label: &str, shortcut, primary| Button { id, icon, label: text(label), shortcut, primary, shows_label: true };
    let mut buttons = vec![button("finish", "check", "Finish", "Enter", true), button("cancel", "close", "Cancel", "Esc", false)];
    if manual {
        buttons.insert(0, button("take", "scrollCapture", "Capture frame", "Space", false));
    }
    buttons
}

fn status(text: &dyn Fn(&str) -> String, says: Says, manual: bool) -> String {
    let text = text(says.text(manual, input::can_scroll()));
    if let Says::Frames(count) = says { text.replace("{0}", &count.to_string()) } else { text }
}

/// False when the system has no place for the bar.
pub fn start(start: Start) -> bool {
    if is_open() {
        return true;
    }
    let Start { area, manual, ui_scale, text, frames, stopped, done } = start;
    let first = status(&*text, Says::Begin, manual);
    let Some(windows) = Beside::new(area, Color::rgb(255, 255, 255), ui_scale, None, first, buttons(&*text, manual), hears) else {
        return false;
    };
    windows.show();
    // On Linux a page can get the keyboard when it is scrolled, and a bar that has it goes below the windows around it.
    let keys = [(ENTER, "Finish"), (ESCAPE, "Cancel"), (DOWN, "Scroll"), (SPACE, "Capture frame")];
    let keys: Vec<_> = keys.into_iter().zip(["_finishScroll", "_cancelScroll", "_scrollDown", "_takeFrame"]).enumerate()
        .map(|(i, ((key, name), word))| (FIRST_KEY + i as i32, word, key, name)).take(if manual { 4 } else { 3 }).collect();
    if !cfg!(target_os = "linux") || !shortcuts::take_for_now(&keys) {
        // It gets the keys, until the user clicks into the page. Escape always cancels.
        shortcuts::take_for_now(&keys[1..2]);
        windows.take_keyboard();
    }
    let (ask, asked) = mpsc::channel();
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    std::thread::spawn(move || {
        std::thread::sleep(UNTIL_GONE);
        // When another one runs by then, nobody wants to know.
        let here = move |act: fn(Option<(Added, usize)>), what| {
            events::post(move || {
                if with(|run| run.number) == Some(number) {
                    act(what);
                }
            });
        };
        let tell = |what, count| {
            let act = |what| {
                if let Some((what, count)) = what {
                    added(what, count);
                }
            };
            here(act, Some((what, count)));
        };
        collect((area.w, area.h), manual, frames, &asked, &tell, &|| here(|_| cancel(), None), done);
    });
    RUN.set(Some(Run {
        number, windows, ask, manual, text, stopped, progress: Progress::default(), since: Instant::now(), scrolls: Arc::default(), ahead: Arc::default(), is_over: Arc::default(),
    }));
    true
}

/// Takes the pictures and joins them, until someone asks for the page or nobody is there any more.
fn collect(size: (i32, i32), manual: bool, open: OpenFrames, asked: &Receiver<Ask>, tell: &dyn Fn(Added, usize), fail: &dyn Fn(), done: Done) {
    let mut frames = match open() {
        Ok(frames) => frames,
        Err(why) => {
            fail();
            return done(Err(why.to_string()));
        }
    };
    let mut page: Option<Stitcher> = None;
    let (mut failed, mut is_full) = (0, false);
    let mut wants_one = true;
    loop {
        if wants_one && !is_full {
            let mut pixels = vec![0; size.0 as usize * size.1 as usize];
            match frames.take(&mut pixels) {
                Ok(()) => {
                    pixels.iter_mut().for_each(|pixel| *pixel |= 0xFF00_0000);
                    let image = Image { pixels, width: size.0, height: size.1 };
                    match &mut page {
                        None => page = Some(Stitcher::new(image)),
                        Some(page) => {
                            let added = page.add(image);
                            is_full = added == Added::Full;
                            tell(added, page.count() + 1);
                        }
                    }
                }
                // Later ones that fail are skipped: the next one has it all.
                Err(why) if page.is_none() => {
                    failed += 1;
                    if failed == 3 {
                        fail();
                        return done(Err(why.to_string()));
                    }
                }
                Err(_) => {}
            }
        }
        // A first one that failed is tried again also when the user takes them.
        let ask = loop {
            match asked.recv_timeout(EVERY) {
                // Windows keeps the first pictures that nobody takes, and then the next one would be from long ago.
                Err(RecvTimeoutError::Timeout) if manual && page.is_some() => {
                    frames.keep_up();
                }
                ask => break ask,
            }
        };
        wants_one = match ask {
            Ok(Ask::Take) | Err(RecvTimeoutError::Timeout) => true,
            Ok(Ask::Finish) => return done(page.map(Stitcher::finish).ok_or_else(|| "No frames captured.".into())),
            Err(RecvTimeoutError::Disconnected) => return,
        };
    }
}

/// For the end of the program too.
pub fn cancel() {
    let run = RUN.with(|run| run.try_borrow_mut().ok()?.take());
    drop(run);
}

fn finish() {
    // The windows go now. The page comes when it is ready.
    if let Some(run) = RUN.with(|run| run.try_borrow_mut().ok()?.take()) {
        let _ = run.ask.send(Ask::Finish);
        (run.stopped)();
    }
}

fn take() {
    with(|run| run.ask.send(Ask::Take));
}

/// Scrolls the page at a steady pace as long as Down is held, like a wheel that is turned slowly.
fn hold() {
    let Some((area, scrolls, ahead, is_over)) = with(|run| (run.windows.area, run.scrolls.clone(), run.ahead.clone(), run.is_over.clone())) else { return };
    if scrolls.swap(true, Ordering::Relaxed) {
        return;
    }
    ahead.store(0, Ordering::Relaxed);
    // The page has to be under the pointer.
    if !area.contains(input::pointer()) {
        input::move_pointer(Point { x: area.x + area.w / 2, y: area.y + area.h / 2 });
    }
    std::thread::spawn(move || {
        while !is_over.load(Ordering::Relaxed) && input::is_key_down(DOWN) {
            // When the computer or the page stops for a moment, this waits too. Two pictures without a part in common
            // cannot be joined.
            if ahead.load(Ordering::Relaxed) < most_ahead(area.h) {
                input::scroll(-STEP);
                ahead.fetch_add(STEP, Ordering::Relaxed);
            }
            std::thread::sleep(STEP_TIME);
        }
        scrolls.store(false, Ordering::Relaxed);
    });
}

/// In most programs a turn of the wheel, 120, is 100 pixels or a little more.
fn most_ahead(height: i32) -> i32 {
    (height / 2).max(TWO_TURNS)
}

fn added(what: Added, count: usize) {
    let next = with(|run| {
        // Before the first one is joined nobody knows whether the page moved before the first picture.
        if what == Added::Yes || count < 2 {
            run.ahead.store(0, Ordering::Relaxed);
        }
        let (says, next) = run.progress.added(what, count, run.scrolls.load(Ordering::Relaxed), run.since.elapsed());
        if let Some(says) = says {
            run.windows.set_status(status(&*run.text, says, run.manual));
        }
        if next == Next::FinishSoon {
            run.is_over.store(true, Ordering::Relaxed);
            run.windows.set_timer(FINISH, READ_FIRST.as_millis() as u32);
        }
        next
    });
    if next == Some(Next::Finish) {
        finish();
    }
}

/// For the keys of it that come like shortcuts. False when it is none of them.
pub fn shortcut(id: i32) -> bool {
    let key = match id - FIRST_KEY {
        0 => ENTER,
        1 => ESCAPE,
        2 => DOWN,
        3 => SPACE,
        _ => return false,
    };
    hears(Heard::Key(key));
    true
}

fn hears(heard: Heard) {
    match heard {
        Heard::Clicked("take") => take(),
        Heard::Clicked("finish") | Heard::Timer(FINISH) | Heard::Key(ENTER) => finish(),
        Heard::Clicked(_) | Heard::Key(ESCAPE) => cancel(),
        Heard::Key(DOWN) => hold(),
        Heard::Key(SPACE) if with(|run| run.manual) == Some(true) => take(),
        Heard::Key(_) | Heard::Timer(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_recording::source::FrameSource;
    use std::cell::{Cell, RefCell};
    use std::sync::Mutex;

    /// A page that moves up with every picture, until its end.
    struct Page {
        top: i32,
        fails: u32,
    }

    fn line(y: i32, x: i32) -> u32 {
        let mixed = (y as u32 / 3).wrapping_mul(2_654_435_761) ^ ((x as u32 / 9).wrapping_mul(y as u32 / 3 + 7)).wrapping_mul(40_503);
        0xFF00_0000 | mixed & 0x00FF_FFFF
    }

    impl FrameSource for Page {
        fn take(&mut self, pixels: &mut [u32]) -> oddsnap_recording::Result<()> {
            if self.fails > 0 {
                self.fails -= 1;
                return Err(oddsnap_recording::Error::new("busy"));
            }
            for (i, pixel) in pixels.iter_mut().enumerate() {
                *pixel = line(self.top + i as i32 / 200, i as i32 % 200) & 0x00FF_FFFF;
            }
            self.top = (self.top + 40).min(200);
            Ok(())
        }
    }

    type Ran = (Vec<(Added, usize)>, u32, Option<Result<Image, String>>);

    fn run(manual: bool, fails: u32, asks: Vec<Ask>, stop_after: usize) -> Ran {
        let (ask, asked) = mpsc::channel();
        asks.into_iter().for_each(|each| ask.send(each).unwrap());
        let (told, failed) = (RefCell::new(Vec::new()), Cell::new(0));
        let result = Arc::new(Mutex::new(None));
        let to = result.clone();
        let tell = |added, count| {
            told.borrow_mut().push((added, count));
            if told.borrow().len() == stop_after {
                ask.send(Ask::Finish).unwrap();
            }
        };
        collect((200, 150), manual, Box::new(move || Ok(Box::new(Page { top: 0, fails }))), &asked, &tell, &|| failed.set(failed.get() + 1), Box::new(move |page| *to.lock().unwrap() = Some(page)));
        let page = result.lock().unwrap().take();
        (told.into_inner(), failed.get(), page)
    }

    #[test]
    fn a_page_is_joined_until_it_ends() {
        let (told, failed, page) = run(false, 2, Vec::new(), 6);
        assert_eq!(told, [(Added::Yes, 2), (Added::Yes, 3), (Added::Yes, 4), (Added::Yes, 5), (Added::Yes, 6), (Added::NoChange, 6)]);
        let page = page.unwrap().unwrap();
        assert_eq!((failed, page.width, page.height), (0, 200, 350));
        assert!(page.pixels.iter().enumerate().all(|(i, pixel)| *pixel == line(i as i32 / 200, i as i32 % 200)));
    }

    #[test]
    fn by_hand_only_what_was_asked_for_is_taken() {
        let (told, _, page) = run(true, 0, vec![Ask::Take, Ask::Finish], 0);
        assert_eq!((told.len(), page.unwrap().unwrap().height), (1, 190));
    }

    #[test]
    fn it_gives_up_only_when_the_first_pictures_fail() {
        let (told, failed, page) = run(false, 3, Vec::new(), 0);
        assert_eq!((told.len(), failed, page.unwrap().unwrap_err().as_str()), (0, 1, "busy"));
        let (_, _, page) = run(false, 1, vec![Ask::Finish], 0);
        assert_eq!(page.unwrap().unwrap_err(), "No frames captured.");
    }
}
