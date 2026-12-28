//! Runs a recording with the small windows beside it: the countdown, and the bar with its buttons.

use crate::beside::{Beside, Float};
use crate::screen;
use oddsnap_core::beside;
use oddsnap_core::controls::Button;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_recording::session::Session;
use oddsnap_recording::windows::input::Watcher;
use oddsnap_recording::{Error, Result};
use std::cell::RefCell;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const TICK: usize = 1;
const START_NOW: i32 = 1;
const CANCEL: i32 = 2;

/// What runs, with what has to go on as long as it does.
pub type Running = Box<(Session, Option<Watcher>)>;

pub struct Start {
    /// On the screen.
    pub area: Rect,
    /// Where the user put the bar before, if they did.
    pub put: Option<Rect>,
    pub countdown: u32,
    pub ui_scale: f32,
    /// What had the keyboard before. It gets it back.
    pub behind: HWND,
    pub text: Box<dyn Fn(&str) -> String>,
    /// Called when the countdown is over.
    pub make: Box<dyn FnOnce() -> Result<Running>>,
    /// Called when all windows are gone.
    pub ended: fn(End),
}

pub enum End {
    /// Nothing is kept.
    Cancelled,
    Failed(Error),
    /// Has to be thrown away, on a thread that can wait.
    Discarded(Session),
    /// Has to be finished, on a thread that can wait.
    Stopped(Session),
}

enum Step {
    Countdown { left: u32, make: Box<dyn FnOnce() -> Result<Running>> },
    Recording(Running),
}

struct Run {
    windows: Beside,
    /// None only while it changes.
    step: Option<Step>,
    behind: HWND,
    text: Box<dyn Fn(&str) -> String>,
    ended: fn(End),
}

thread_local! {
    static RUN: RefCell<Option<Run>> = const { RefCell::new(None) };
}

fn with<T>(act: impl FnOnce(&mut Run) -> T) -> Option<T> {
    // Windows can send a message while another one is handled.
    RUN.with(|run| run.try_borrow_mut().ok()?.as_mut().map(act))
}

pub fn is_open() -> bool {
    with(|_| ()).is_some()
}

/// None when nothing is recorded yet, else whether it is paused.
pub fn is_paused() -> Option<bool> {
    with(|run| match &run.step {
        Some(Step::Recording(running)) => Some(running.0.is_paused()),
        _ => None,
    })
    .flatten()
}

fn buttons(text: &dyn Fn(&str) -> String, paused: Option<bool>) -> Vec<Button> {
    let button = |id, icon, label: &str, shortcut, primary| Button { id, icon, label: text(label), shortcut, primary, shows_label: paused.is_none() };
    match paused {
        None => vec![button("start", "record", "Start now", "Enter", true), button("cancel", "close", "Cancel", "Esc", false)],
        Some(paused) => vec![
            button("stop", "stopSquare", "Stop", "", true),
            if paused { button("pause", "play", "Resume", "", false) } else { button("pause", "pause", "Pause", "", false) },
            button("discard", "trash", "Discard", "", false),
        ],
    }
}

/// Shows everything and begins, or counts down first.
pub fn start(start: Start) {
    if is_open() {
        return;
    }
    let Start { area, put, countdown, ui_scale, behind, text, make, ended } = start;
    let Some(windows) = Beside::new(area, beside::RED, ui_scale, put, text("Get ready"), buttons(&*text, None), Some(on_message)) else {
        return ended(End::Failed(Error::new("OddSnap could not show its controls.")));
    };
    let bar = windows.bar.0;
    let mut run = Run { windows, step: Some(Step::Countdown { left: countdown, make }), behind, text, ended };
    if countdown > 0 {
        run.count(countdown);
    }
    run.windows.show();
    RUN.set(Some(run));
    if countdown == 0 {
        return begin();
    }
    // SAFETY: the window belongs to this thread.
    unsafe {
        SetTimer(bar, TICK, 1000, None);
        // Only until it records. From then on these keys belong to what is recorded.
        RegisterHotKey(bar, START_NOW, MOD_NOREPEAT, u32::from(VK_RETURN));
        RegisterHotKey(bar, CANCEL, MOD_NOREPEAT, u32::from(VK_ESCAPE));
    }
}

impl Run {
    fn count(&mut self, left: u32) {
        let place = beside::countdown_place(self.windows.area, self.windows.scale);
        let at = Point { x: place.x, y: place.y };
        let picture = beside::countdown(left, place.w, &mut self.windows.fonts);
        match &self.windows.over {
            Some(seconds) => seconds.show(at, &picture),
            None => self.windows.over = Float::picture(at, &picture),
        }
    }

    fn show_state(&mut self) {
        let Some(Step::Recording(running)) = &self.step else { return };
        let (paused, status) = (running.0.is_paused(), running.0.status(&(self.text)("Paused")));
        let dot = if paused { screen::look(self.windows.scale).muted } else { beside::RED };
        self.windows.set_buttons(Some(dot), buttons(&*self.text, Some(paused)), status);
    }
}

fn free_keys(bar: HWND) {
    // SAFETY: the window belongs to this thread. Keys it does not have are no problem.
    unsafe {
        UnregisterHotKey(bar, START_NOW);
        UnregisterHotKey(bar, CANCEL);
    }
}

/// The countdown is over, or there is none.
fn begin() {
    let taken = with(|run| {
        let make = match run.step.take() {
            Some(Step::Countdown { make, .. }) => make,
            other => {
                run.step = other;
                return None;
            }
        };
        free_keys(run.windows.bar.0);
        run.windows.over = None;
        Some((make, run.windows.bar.0, run.behind))
    });
    let Some((make, bar, behind)) = taken.flatten() else { return };
    // SAFETY: a window that is gone by now only makes this fail.
    unsafe {
        if !behind.is_null() {
            SetForegroundWindow(behind);
        }
    }
    match make() {
        Ok(running) => {
            with(|run| {
                run.step = Some(Step::Recording(running));
                run.show_state();
            });
            // SAFETY: the window belongs to this thread.
            unsafe { SetTimer(bar, TICK, 200, None) };
        }
        Err(why) => end(|_| End::Failed(why)),
    }
}

/// Takes all windows away first.
fn end(how: impl FnOnce(Option<Session>) -> End) {
    let Some(mut run) = RUN.with(|run| run.try_borrow_mut().ok()?.take()) else { return };
    free_keys(run.windows.bar.0);
    let session = match run.step.take() {
        Some(Step::Recording(running)) => Some(running.0),
        _ => None,
    };
    let ended = run.ended;
    drop(run);
    ended(how(session));
}

/// Keeps what there is. Before it records that is nothing.
pub fn stop() {
    end(|session| session.map_or(End::Cancelled, End::Stopped));
}

pub fn toggle_pause() {
    with(|run| {
        if let Some(Step::Recording(running)) = &run.step {
            running.0.set_paused(!running.0.is_paused());
        }
        run.show_state();
    });
}

fn tick() {
    enum Next {
        Nothing,
        Begin,
        Stop,
    }
    let next = with(|run| match &mut run.step {
        Some(Step::Countdown { left, .. }) => {
            *left = left.saturating_sub(1);
            let left = *left;
            if left == 0 {
                return Next::Begin;
            }
            run.count(left);
            Next::Nothing
        }
        // It ended by itself, for example at the longest time.
        Some(Step::Recording(running)) if !running.0.is_recording() => Next::Stop,
        Some(Step::Recording(running)) => {
            let status = running.0.status(&(run.text)("Paused"));
            run.windows.set_status(status);
            Next::Nothing
        }
        None => Next::Nothing,
    });
    match next {
        Some(Next::Begin) => begin(),
        Some(Next::Stop) => stop(),
        _ => {}
    }
}

fn press(button: &str) {
    match button {
        "start" => begin(),
        "stop" => stop(),
        "pause" => toggle_pause(),
        _ => end(|session| session.map_or(End::Cancelled, End::Discarded)),
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_TIMER if w == TICK => tick(),
        WM_HOTKEY if w == START_NOW as usize => begin(),
        WM_HOTKEY => press("cancel"),
        _ => match with(|run| run.windows.takes(message, w, l)).flatten() {
            Some((answer, clicked)) => {
                if let Some(button) = clicked {
                    press(button);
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
    use crate::text::WindowsFonts;
    use oddsnap_core::canvas::Canvas;
    use oddsnap_core::controls::Controls;
    use oddsnap_core::icons::IconCache;
    use oddsnap_core::image::Image;
    use oddsnap_core::look::{Color, Look, DIM};

    /// Only in a file, for whoever wants to look: `cargo test -p oddsnap-windows -- --ignored how_it_looks`.
    #[test]
    #[ignore]
    fn how_it_looks() {
        const SIZE: (i32, i32) = (900, 520);
        let (mut fonts, mut icons) = (WindowsFonts::default(), IconCache::default());
        let screen = Rect::new(0, 0, SIZE.0, SIZE.1);
        let mut pixels: Vec<u32> = (0..SIZE.0 * SIZE.1).map(|i| 0xFF60_90C0 + (i % SIZE.0 / 8) as u32).collect();
        let mut put = |picture: &Image, at: Point| {
            for (i, from) in picture.pixels.iter().enumerate() {
                let (x, y) = (at.x + i as i32 % picture.width, at.y + i as i32 / picture.width);
                if screen.contains(Point { x, y }) {
                    let to = &mut pixels[(y * SIZE.0 + x) as usize];
                    let part = |shift: u32| (from >> shift & 255) + (*to >> shift & 255) * (255 - (from >> 24)) / 255;
                    *to = 0xFF00_0000 | part(16) << 16 | part(8) << 8 | part(0);
                }
            }
        };
        let english = |text: &str| text.to_owned();
        for (left, dark, paused) in [(20, true, None), (460, false, Some(false))] {
            let look = Look::new(dark, Color::rgb(76, 194, 255), 1.0);
            let area = Rect::new(left + 60, 120, 300, 220);
            for side in beside::sides(area, 2, beside::RED) {
                put(&side.picture, Point { x: side.area.x, y: side.area.y });
            }
            let mut controls = Controls::new(look, &mut fonts, "Get ready".into(), None, buttons(&english, None), area, screen);
            if paused.is_some() {
                controls.set_buttons(&mut fonts, Some(beside::RED), buttons(&english, paused));
                controls.set_status(&mut fonts, "00:07".into());
                let last = Point { x: controls.area.right() - 12, y: controls.area.y + 20 };
                controls.pointer_moved(last, screen);
                let (at, tip) = controls.tip_picture(&mut fonts).unwrap();
                put(&tip, Point { x: at.x, y: at.y });
            } else {
                let place = beside::countdown_place(area, 1.0);
                put(&beside::countdown(3, place.w, &mut fonts), Point { x: place.x, y: place.y });
            }
            put(&controls.picture(&mut icons, &mut fonts), Point { x: controls.area.x, y: controls.area.y });
        }
        for part in beside::surroundings(Rect::new(0, 0, SIZE.0, 400), &[screen]) {
            Canvas::new(&mut pixels, SIZE.0, SIZE.1, screen).fill(part, DIM);
        }
        let file = std::env::temp_dir().join("oddsnap-rust-recording.png");
        std::fs::write(&file, Image { pixels, width: SIZE.0, height: SIZE.1 }.png().unwrap()).unwrap();
        println!("{}", file.display());
    }
}
