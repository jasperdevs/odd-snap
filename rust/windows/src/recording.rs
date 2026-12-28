//! The small windows while something is recorded. None of them is in the recording, and only the bar takes the mouse.

use crate::screen::{self, Monitor, Picture};
use crate::text::WindowsFonts;
use oddsnap_core::beside;
use oddsnap_core::controls::{Button, Controls};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::icons::IconCache;
use oddsnap_core::image::Image;
use oddsnap_core::look::DIM;
use oddsnap_recording::session::Session;
use oddsnap_recording::windows::input::Watcher;
use oddsnap_recording::{Error, Result};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const TICK: usize = 1;
const TIP: usize = 2;
const ON_TOP: usize = 3;
const TIP_DELAY: u32 = 80;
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

/// A window that shows one picture. It goes when this is dropped.
struct Float(HWND);

impl Drop for Float {
    fn drop(&mut self) {
        // SAFETY: made on this thread.
        unsafe { DestroyWindow(self.0) };
    }
}

impl Float {
    /// Not shown yet. None when Windows would have it in the recording.
    fn new(area: Rect, takes_mouse: bool) -> Option<Self> {
        let class = crate::wide("OddSnapRustBeside");
        let through = if takes_mouse { 0 } else { WS_EX_TRANSPARENT };
        // SAFETY: the name lives until the window is made.
        unsafe {
            let module = GetModuleHandleW(null());
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(on_message),
                hInstance: module,
                hbrBackground: GetStockObject(BLACK_BRUSH) as HBRUSH,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            });
            let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | through;
            let window = CreateWindowExW(style, class.as_ptr(), null(), WS_POPUP, area.x, area.y, area.w, area.h, null_mut(), null_mut(), module, null());
            if window.is_null() {
                return None;
            }
            let float = Self(window);
            (SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE) != 0).then_some(float)
        }
    }

    fn dark(area: Rect) -> Option<Self> {
        let float = Self::new(area, false)?;
        // SAFETY: the window belongs to this thread.
        unsafe { SetLayeredWindowAttributes(float.0, 0, DIM.a, LWA_ALPHA) };
        float.appear();
        Some(float)
    }

    fn picture(at: Point, picture: &Image) -> Option<Self> {
        let float = Self::new(Rect::new(at.x, at.y, picture.width, picture.height), false)?;
        float.show(at, picture);
        float.appear();
        Some(float)
    }

    fn appear(&self) {
        // SAFETY: the window belongs to this thread.
        unsafe { ShowWindow(self.0, SW_SHOWNOACTIVATE) };
    }

    /// The window becomes as large as the picture.
    fn show(&self, at: Point, picture: &Image) {
        let Some(mut shown) = Picture::new(picture.width, picture.height) else { return };
        shown.pixels_mut().copy_from_slice(&picture.pixels);
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let (at, size) = (POINT { x: at.x, y: at.y }, SIZE { cx: picture.width, cy: picture.height });
        // SAFETY: the picture has this size.
        unsafe { UpdateLayeredWindow(self.0, null_mut(), &at, &size, shown.dc, &POINT { x: 0, y: 0 }, 0, &blend, ULW_ALPHA) };
    }
}

enum Step {
    Countdown { left: u32, make: Box<dyn FnOnce() -> Result<Running>> },
    Recording(Running),
}

struct Run {
    // The order in which they go.
    tip: Option<Float>,
    bar: Float,
    seconds: Option<Float>,
    sides: Vec<Float>,
    dark: Vec<Float>,
    area: Rect,
    scale: f32,
    controls: Controls,
    /// None only while it changes.
    step: Option<Step>,
    behind: HWND,
    text: Box<dyn Fn(&str) -> String>,
    ended: fn(End),
    fonts: WindowsFonts,
    icons: IconCache,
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
    let ended = start.ended;
    let countdown = start.countdown;
    let Some(run) = open(start) else {
        return ended(End::Failed(Error::new("OddSnap could not show its controls.")));
    };
    let bar = run.bar.0;
    RUN.set(Some(run));
    with(Run::draw);
    // SAFETY: the window belongs to this thread.
    unsafe {
        ShowWindow(bar, SW_SHOWNOACTIVATE);
        SetTimer(bar, ON_TOP, 100, None);
        if countdown > 0 {
            SetTimer(bar, TICK, 1000, None);
            // Only until it records. From then on these keys belong to what is recorded.
            RegisterHotKey(bar, START_NOW, MOD_NOREPEAT, u32::from(VK_RETURN));
            RegisterHotKey(bar, CANCEL, MOD_NOREPEAT, u32::from(VK_ESCAPE));
        }
    }
    if countdown == 0 {
        begin();
    }
}

fn open(start: Start) -> Option<Run> {
    let Start { area, put, countdown, ui_scale, behind, text, make, ended } = start;
    let monitors = Monitor::all();
    let shared = |monitor: &&Monitor| {
        let part = monitor.area.intersect(area);
        i64::from(part.w) * i64::from(part.h)
    };
    let monitor = monitors.iter().max_by_key(shared)?;
    let scale = monitor.scale * ui_scale;
    let look = screen::look(scale);
    let mut fonts = WindowsFonts::default();
    let status = text("Get ready");
    let mut controls = Controls::new(look, &mut fonts, status, None, buttons(&*text, None), area, monitor.area);
    if let Some(put) = put {
        let middle = Point { x: put.x + put.w / 2, y: put.y + put.h / 2 };
        controls.stay_at(put, monitors.iter().find(|m| m.area.contains(middle)).unwrap_or(monitor).area);
    }
    let screens: Vec<Rect> = monitors.iter().map(|m| m.area).collect();
    // The first ones are at the bottom. A missing pane or side is no reason to record nothing.
    let dark = beside::surroundings(area, &screens).into_iter().filter_map(Float::dark).collect();
    let line = (2.0 * scale).round().max(1.0) as i32;
    let sides = beside::sides(area, line, beside::RED);
    let sides = sides.iter().filter_map(|side| Float::picture(Point { x: side.area.x, y: side.area.y }, &side.picture)).collect();
    let bar = Float::new(controls.area, true)?;
    let mut run = Run {
        tip: None, bar, seconds: None, sides, dark, area, scale, controls, behind, text, ended, fonts,
        step: Some(Step::Countdown { left: countdown, make }),
        icons: IconCache::default(),
    };
    if countdown > 0 {
        run.count(countdown);
    }
    Some(run)
}

impl Run {
    fn draw(&mut self) {
        let picture = self.controls.picture(&mut self.icons, &mut self.fonts);
        self.bar.show(Point { x: self.controls.area.x, y: self.controls.area.y }, &picture);
    }

    fn count(&mut self, left: u32) {
        let place = beside::countdown_place(self.area, self.scale);
        let at = Point { x: place.x, y: place.y };
        let picture = beside::countdown(left, place.w, &mut self.fonts);
        match &self.seconds {
            Some(seconds) => seconds.show(at, &picture),
            None => self.seconds = Float::picture(at, &picture),
        }
    }

    fn show_state(&mut self) {
        let Some(Step::Recording(running)) = &self.step else { return };
        let session = &running.0;
        let (paused, status) = (session.is_paused(), session.status(&(self.text)("Paused")));
        let dot = if paused { screen::look(self.scale).muted } else { beside::RED };
        self.controls.set_buttons(&mut self.fonts, Some(dot), buttons(&*self.text, Some(paused)));
        self.controls.set_status(&mut self.fonts, status);
        self.tip = None;
        self.draw();
    }

    /// Something can come above the windows that stay on top, also one of the program that is recorded.
    fn stay_on_top(&self) {
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        // The last one is the highest.
        let all = self.dark.iter().chain(&self.sides).chain(&self.seconds).chain([&self.bar]).chain(&self.tip);
        for float in all {
            // SAFETY: the window belongs to this thread.
            unsafe { SetWindowPos(float.0, HWND_TOPMOST, 0, 0, 0, 0, flags) };
        }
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
        free_keys(run.bar.0);
        run.seconds = None;
        Some((make, run.bar.0, run.behind))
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
    free_keys(run.bar.0);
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
            if run.controls.set_status(&mut run.fonts, status) {
                run.draw();
            }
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
    // On the screen. Taken from Windows, because the bar moves under the pointer.
    let pointer = || {
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        Point { x: p.x, y: p.y }
    };
    match message {
        WM_TIMER if w == TICK => tick(),
        WM_TIMER if w == ON_TOP => {
            with(|run| run.stay_on_top());
        }
        WM_TIMER if w == TIP => {
            KillTimer(window, TIP);
            with(|run| {
                let tip = run.controls.tip_picture(&mut run.fonts);
                run.tip = tip.and_then(|(at, picture)| Float::picture(Point { x: at.x, y: at.y }, &picture));
            });
        }
        WM_HOTKEY if w == START_NOW as usize => begin(),
        WM_HOTKEY => press("cancel"),
        WM_MOUSEMOVE => {
            let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: window, dwHoverTime: 0 };
            TrackMouseEvent(&mut track);
            let area = Monitor::under_pointer().map(|monitor| monitor.area);
            with(|run| {
                if area.is_some_and(|area| run.controls.pointer_moved(pointer(), area)) {
                    run.tip = None;
                    run.draw();
                    if run.controls.is_over_button() {
                        SetTimer(window, TIP, TIP_DELAY, None);
                    }
                }
            });
        }
        WM_MOUSELEAVE => {
            with(|run| {
                run.tip = None;
                if run.controls.pointer_moved(Point { x: i32::MIN / 2, y: i32::MIN / 2 }, run.area) {
                    run.draw();
                }
            });
        }
        WM_LBUTTONDOWN => {
            SetCapture(window);
            with(|run| {
                run.tip = None;
                run.controls.pointer_pressed(pointer());
                run.draw();
            });
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            let pressed = with(|run| {
                let pressed = run.controls.pointer_released(pointer());
                run.draw();
                pressed
            });
            if let Some(button) = pressed.flatten() {
                press(button);
            }
        }
        WM_SETCURSOR => {
            let hand = with(|run| run.controls.is_over_button()).unwrap_or(false);
            SetCursor(LoadCursorW(null_mut(), if hand { IDC_HAND } else { IDC_ARROW }));
            return 1;
        }
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        _ => return DefWindowProcW(window, message, w, l),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::canvas::Canvas;
    use oddsnap_core::look::{Color, Look};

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
