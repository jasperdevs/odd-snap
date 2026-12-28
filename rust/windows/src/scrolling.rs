//! A scrolling capture: pictures of an area are joined while the page in it moves. The user scrolls, or holds Down.

use crate::beside::Beside;
use oddsnap_core::controls::Button;
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;
use oddsnap_core::look::Color;
use oddsnap_pictures::scroll::{Added, Stitcher};
use oddsnap_pictures::scrolling::{Next, Progress, Says, READ_FIRST};
use oddsnap_recording::source::OpenFrames;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const EVERY: Duration = Duration::from_millis(100);
/// How far the page moves with each step while Down is held, of 120 for a whole turn of the wheel.
const STEP: i32 = 14;
const STEP_TIME: Duration = Duration::from_millis(16);
const FINISH: usize = 1;
/// A picture was looked at. It brings an `Added`, and how many there are.
const ADDED: u32 = WM_APP + 1;
/// The first pictures failed. The reason went to `done`.
const FAILED: u32 = WM_APP + 2;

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

struct Run {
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
    /// Also ends that while Down is still held.
    is_over: Arc<AtomicBool>,
}

impl Drop for Run {
    fn drop(&mut self) {
        self.is_over.store(true, Ordering::Relaxed);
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
    let text = text(says.text(manual, true));
    if let Says::Frames(count) = says { text.replace("{0}", &count.to_string()) } else { text }
}

/// False when Windows has no place for the bar.
pub fn start(start: Start) -> bool {
    if is_open() {
        return true;
    }
    let Start { area, manual, ui_scale, text, frames, stopped, done } = start;
    let first = status(&*text, Says::Begin, manual);
    let Some(mut windows) = Beside::new(area, Color::rgb(255, 255, 255), ui_scale, None, first, buttons(&*text, manual), Some(on_message)) else {
        return false;
    };
    windows.show();
    let bar = windows.bar.0;
    let (ask, asked) = mpsc::channel();
    let to = bar as isize;
    std::thread::spawn(move || {
        // The capture screen is gone from the monitor only after the next picture of Windows.
        // SAFETY: only waits.
        unsafe {
            DwmFlush();
            DwmFlush();
        }
        // SAFETY: only numbers. If the window is gone, nobody wants to know.
        let tell = |message, what: usize, count: usize| unsafe {
            PostMessageW(to as HWND, message, what, count as LPARAM);
        };
        collect((area.w, area.h), manual, frames, &asked, &|added, count| tell(ADDED, added as usize, count), &|| tell(FAILED, 0, 0), done);
    });
    RUN.set(Some(Run {
        windows, ask, manual, text, stopped, progress: Progress::default(), since: Instant::now(), scrolls: Arc::default(), is_over: Arc::default(),
    }));
    // It gets the keys, until the user clicks into the page.
    // SAFETY: the window belongs to this thread.
    unsafe {
        SetForegroundWindow(bar);
        SetFocus(bar);
    }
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
        let ask = if manual && page.is_some() { asked.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { asked.recv_timeout(EVERY) };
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
    let Some((area, scrolls, is_over)) = with(|run| (run.windows.area, run.scrolls.clone(), run.is_over.clone())) else { return };
    if scrolls.swap(true, Ordering::Relaxed) {
        return;
    }
    // The page has to be under the pointer.
    if !area.contains(crate::menu::pointer()) {
        // SAFETY: a plain call.
        unsafe { SetCursorPos(area.x + area.w / 2, area.y + area.h / 2) };
    }
    std::thread::spawn(move || {
        // SAFETY: plain calls.
        while !is_over.load(Ordering::Relaxed) && unsafe { GetAsyncKeyState(i32::from(VK_DOWN)) } < 0 {
            let wheel = INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: -STEP as u32, dwFlags: MOUSEEVENTF_WHEEL, time: 0, dwExtraInfo: 0 } },
            };
            // SAFETY: one structure of this size.
            unsafe { SendInput(1, &wheel, size_of::<INPUT>() as i32) };
            std::thread::sleep(STEP_TIME);
        }
        scrolls.store(false, Ordering::Relaxed);
    });
}

fn added(what: Added, count: usize) {
    let next = with(|run| {
        let (says, next) = run.progress.added(what, count, run.scrolls.load(Ordering::Relaxed), run.since.elapsed());
        if let Some(says) = says {
            run.windows.set_status(status(&*run.text, says, run.manual));
        }
        if next == Next::FinishSoon {
            run.is_over.store(true, Ordering::Relaxed);
            // SAFETY: the window belongs to this thread.
            unsafe { SetTimer(run.windows.bar.0, FINISH, READ_FIRST.as_millis() as u32, None) };
        }
        next
    });
    if next == Some(Next::Finish) {
        finish();
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let act = |button: &str| match button {
        "take" => take(),
        "finish" => finish(),
        _ => cancel(),
    };
    match message {
        ADDED => {
            let what = [Added::Yes, Added::NoChange, Added::NoMatch, Added::Full].into_iter().find(|added| *added as usize == w);
            if let Some(what) = what {
                added(what, l as usize);
            }
        }
        FAILED => cancel(),
        WM_TIMER if w == FINISH => finish(),
        WM_KEYDOWN => match (with(|run| run.windows.key(w as u16)).flatten(), w as u16) {
            (Some(Some(button)), _) => act(button),
            (Some(None), _) => {}
            (None, key) => match key {
                VK_RETURN => act("finish"),
                VK_ESCAPE => act("cancel"),
                VK_DOWN => hold(),
                VK_SPACE if with(|run| run.manual) == Some(true) => act("take"),
                _ => {}
            },
        },
        // Nothing to type into here, so nothing for Windows to beep about.
        WM_CHAR => {}
        _ => match with(|run| run.windows.takes(message, w, l)).flatten() {
            Some((answer, clicked)) => {
                if let Some(button) = clicked {
                    act(button);
                }
                return answer;
            }
            None => return DefWindowProcW(window, message, w, l),
        },
    }
    0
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
