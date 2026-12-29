//! Runs a recording with the small windows beside it: the countdown, and the bar with its buttons.

use super::beside::{Beside, Heard};
use super::fonts;
use oddsnap_core::beside;
use oddsnap_core::controls::Button;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_recording::session::Session;
use oddsnap_desktop::input::Watcher;
use oddsnap_desktop::{shortcuts, window_list, Handle};
use oddsnap_recording::{Error, Result};
use std::cell::RefCell;

const TICK: usize = 1;
/// While it counts down, and while it records.
const SECOND: u32 = 1000;
const MOMENT: u32 = 200;
/// Smaller than those of the app, so they can be given back alone.
const START_NOW: i32 = -2;
const CANCEL: i32 = -1;
const ENTER: u32 = 0x0D;
const ESCAPE: u32 = 0x1B;

/// What runs, with what has to go on as long as it does.
pub type Running = Box<(Session, Option<Watcher>, Option<Box<dyn Send>>)>;

pub struct Start {
    /// On the screen.
    pub area: Rect,
    /// Where the user put the bar before, if they did.
    pub put: Option<Rect>,
    pub countdown: u32,
    pub ui_scale: f32,
    /// What had the keyboard before. It gets it back.
    pub behind: Handle,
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
    behind: Handle,
    text: Box<dyn Fn(&str) -> String>,
    ended: fn(End),
}

thread_local! {
    static RUN: RefCell<Option<Run>> = const { RefCell::new(None) };
}

fn with<T>(act: impl FnOnce(&mut Run) -> T) -> Option<T> {
    // The system can say something while something else is handled.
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
    let button = |id, icon, label: &str, shortcut, primary| Button { id, icon, label: text(label), shortcut, primary, shows_label: paused.is_none() && primary };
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
    let Some(windows) = Beside::new(area, beside::RED, ui_scale, put, text("Get ready"), buttons(&*text, None), hears) else {
        return ended(End::Failed(Error::new("OddSnap could not show its controls.")));
    };
    let run = Run { windows, step: Some(Step::Countdown { left: countdown, make }), behind, text, ended };
    if countdown > 0 {
        run.count(countdown);
    }
    run.windows.show();
    RUN.set(Some(run));
    if countdown == 0 {
        return begin();
    }
    with(|run| run.windows.set_timer(TICK, SECOND));
    // Only until it records. From then on these keys belong to what is recorded.
    if !shortcuts::take_for_now(&[(START_NOW, "_startNow", ENTER, "Start now"), (CANCEL, "_cancelStart", ESCAPE, "Cancel")]) {
        // Its buttons say these keys, so they have to come here some other way.
        with(|run| run.windows.take_keyboard());
    }
}

impl Run {
    fn count(&self, left: u32) {
        let place = beside::countdown_place(self.windows.area, self.windows.scale);
        let picture = beside::countdown(left, place.w, &mut *fonts().borrow_mut());
        self.windows.set_over(Some((Point { x: place.x, y: place.y }, &picture)));
    }

    fn show_state(&self) {
        let Some(Step::Recording(running)) = &self.step else { return };
        let (paused, status) = (running.0.is_paused(), running.0.status(&(self.text)("Paused")));
        let dot = if paused { self.windows.look().muted } else { beside::RED };
        self.windows.set_buttons(Some(dot), buttons(&*self.text, Some(paused)), status);
    }
}

/// For the keys of the countdown, which come like those of the app. False when it is none of them.
pub fn shortcut(id: i32) -> bool {
    match id {
        START_NOW => begin(),
        CANCEL => press("cancel"),
        _ => return false,
    }
    true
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
        shortcuts::release(CANCEL);
        run.windows.set_over(None);
        Some((make, run.behind))
    });
    let Some((make, behind)) = taken.flatten() else { return };
    if !behind.is_null() {
        window_list::activate(behind);
    }
    match make() {
        Ok(running) => {
            with(|run| {
                run.step = Some(Step::Recording(running));
                run.show_state();
                run.windows.set_timer(TICK, MOMENT);
            });
        }
        Err(why) => end(|_| End::Failed(why)),
    }
}

/// Takes all windows away first.
fn end(how: impl FnOnce(Option<Session>) -> End) {
    let Some(mut run) = RUN.with(|run| run.try_borrow_mut().ok()?.take()) else { return };
    shortcuts::release(CANCEL);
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
            run.windows.set_timer(TICK, SECOND);
            Next::Nothing
        }
        // It ended by itself, for example at the longest time.
        Some(Step::Recording(running)) if !running.0.is_recording() => Next::Stop,
        Some(Step::Recording(running)) => {
            let status = running.0.status(&(run.text)("Paused"));
            run.windows.set_status(status);
            run.windows.set_timer(TICK, MOMENT);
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

fn hears(heard: Heard) {
    match heard {
        Heard::Clicked(button) => press(button),
        Heard::Timer(_) => tick(),
        Heard::Key(ENTER) if is_paused().is_none() => begin(),
        Heard::Key(ESCAPE) if is_paused().is_none() => press("cancel"),
        Heard::Key(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_desktop::system::surface::{all, look_at, ring};
    use oddsnap_desktop::NO_WINDOW;
    use std::cell::Cell;

    thread_local! {
        static ENDED: Cell<Option<String>> = const { Cell::new(None) };
    }

    fn open(countdown: u32) {
        ENDED.set(None);
        start(Start {
            area: Rect::new(200, 200, 400, 300),
            put: None,
            countdown,
            ui_scale: 1.0,
            behind: NO_WINDOW,
            text: Box::new(str::to_owned),
            make: Box::new(|| Err(Error::new("made up"))),
            ended: |end| {
                ENDED.set(Some(match end {
                    End::Cancelled => "cancelled".into(),
                    End::Failed(why) => why.to_string(),
                    _ => "recorded".into(),
                }));
            },
        });
    }

    #[test]
    fn it_counts_down_and_then_begins() {
        open(2);
        let bar = with(|run| run.windows.bar()).unwrap();
        // Four dark panes, four sides, the bar and the seconds.
        assert_eq!(all().len(), 10);
        assert!(all().iter().all(|window| look_at(*window).unwrap().is_shown));
        assert!(ring(bar, TICK) && is_open() && is_paused().is_none());
        assert!(ring(bar, TICK) && !is_open());
        assert_eq!((ENDED.take().as_deref(), all().len()), (Some("made up"), 0));
    }

    #[test]
    fn a_key_or_the_shortcut_ends_the_countdown() {
        open(3);
        assert!(shortcut(CANCEL) && !shortcut(1));
        assert_eq!((ENDED.take().as_deref(), all().len(), is_open()), (Some("cancelled"), 0, false));
        open(3);
        stop();
        assert_eq!(ENDED.take().as_deref(), Some("cancelled"));
    }
}
