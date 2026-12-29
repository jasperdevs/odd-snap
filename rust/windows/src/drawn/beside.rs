//! The small windows beside an area that is recorded or scrolled. None of them is in a picture of the screen, and only
//! the bar takes the mouse.

use super::{corner, fonts, monitor_at, monitor_of, put, Float};
use oddsnap_core::beside;
use oddsnap_core::controls::{Button, Controls};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::icons::IconCache;
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, Look, DIM};
use oddsnap_desktop::surface::{self, InCaptures, Input, Kind, Start};
use oddsnap_desktop::{input, screen, Handle, NO_WINDOW};
use oddsnap_editor::{Cursor, MouseButton};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Timers of the bar. Those of the others are smaller.
const TIP: usize = 100;
const ON_TOP: usize = 101;
const TIP_DELAY: u32 = 80;
const ON_TOP_EVERY: u32 = 100;
const NOWHERE: Point = Point { x: i32::MIN / 2, y: i32::MIN / 2 };

/// What the one who opened it has to know.
pub enum Heard {
    Clicked(&'static str),
    Timer(usize),
    /// Only when the bar has the keyboard.
    Key(u32),
}

/// The line, the dark screen around it, and the bar. They go when this is dropped.
pub struct Beside {
    pub area: Rect,
    pub scale: f32,
    inside: Rc<Inside>,
}

struct Inside {
    area: Rect,
    bar: Cell<Handle>,
    parts: RefCell<Parts>,
    hears: fn(Heard),
}

struct Parts {
    tip: Option<Float>,
    over: Option<Float>,
    sides: Vec<Float>,
    dark: Vec<Float>,
    controls: Controls,
    icons: IconCache,
}

impl Drop for Beside {
    fn drop(&mut self) {
        // The window could still say something, for example that it lost the mouse.
        let bar = self.inside.bar.replace(NO_WINDOW);
        if let Ok(mut parts) = self.inside.parts.try_borrow_mut() {
            (parts.tip, parts.over) = (None, None);
            (parts.sides, parts.dark) = (Vec::new(), Vec::new());
        }
        surface::close(bar);
    }
}

impl Beside {
    /// The bar is only seen after `show`. `put` is where the user put it before, if they did. None when a recording
    /// would have it.
    pub fn new(area: Rect, line: Color, ui_scale: f32, put: Option<Rect>, status: String, buttons: Vec<Button>, hears: fn(Heard)) -> Option<Self> {
        let monitor = monitor_of(area)?;
        let scale = monitor.scale * ui_scale;
        let mut controls = Controls::new(screen::look(scale), &mut *fonts().borrow_mut(), status, None, buttons, area, monitor.area);
        if let Some(put) = put {
            let middle = Point { x: put.x + put.w / 2, y: put.y + put.h / 2 };
            controls.stay_at(put, monitor_at(middle).unwrap_or(monitor).area);
        }
        let screens: Vec<Rect> = screen::monitors().iter().map(|monitor| monitor.area).collect();
        // The first ones are at the bottom. A missing pane or side is no reason to stop.
        let dark = beside::surroundings(area, &screens).into_iter().filter_map(|part| Float::color(part, DIM, InCaptures::Never)).collect();
        let sides = beside::sides(area, (2.0 * scale).round().max(1.0) as i32, line);
        let sides = sides.iter().filter_map(|side| Float::picture(corner(side.area), &side.picture, InCaptures::Never)).collect();
        let start = Start { kind: Kind::Float, area: controls.area, blends: true, is_click_through: false, in_captures: InCaptures::Never, right_to_left: false };
        let parts = Parts { tip: None, over: None, sides, dark, controls, icons: IconCache::default() };
        let inside = Rc::new(Inside { area, bar: Cell::default(), parts: RefCell::new(parts), hears });
        let hearing = Rc::downgrade(&inside);
        let bar = surface::open(start, Rc::new(move |_, input| hearing.upgrade().is_some_and(|inside| inside.hears(input))))?;
        inside.bar.set(bar);
        Some(Self { area, scale, inside })
    }

    pub fn show(&self) {
        self.inside.draw();
        surface::show(self.inside.bar.get(), false);
        surface::set_timer(self.inside.bar.get(), ON_TOP, ON_TOP_EVERY);
    }

    /// The keys go to the bar, until the user clicks elsewhere.
    pub fn take_keyboard(&self) {
        surface::activate(self.inside.bar.get());
    }

    #[cfg(test)]
    pub fn bar(&self) -> Handle {
        self.inside.bar.get()
    }

    pub fn look(&self) -> Look {
        screen::look(self.scale)
    }

    /// Something in the middle, such as the seconds until it starts.
    pub fn set_over(&self, over: Option<(Point, &Image)>) {
        let mut parts = self.inside.parts.borrow_mut();
        match (over, &parts.over) {
            (Some((at, picture)), Some(float)) => float.show(at, picture),
            (over, _) => parts.over = over.and_then(|(at, picture)| Float::picture(at, picture, InCaptures::Never)),
        }
    }

    pub fn set_status(&self, status: String) {
        if self.inside.parts.borrow_mut().controls.set_status(&mut *fonts().borrow_mut(), status) {
            self.inside.draw();
        }
    }

    pub fn set_buttons(&self, dot: Option<Color>, buttons: Vec<Button>, status: String) {
        {
            let (parts, fonts) = (&mut *self.inside.parts.borrow_mut(), fonts());
            parts.controls.set_buttons(&mut *fonts.borrow_mut(), dot, buttons);
            parts.controls.set_status(&mut *fonts.borrow_mut(), status);
            parts.tip = None;
        }
        self.inside.draw();
    }

    /// `Heard::Timer` comes once.
    pub fn set_timer(&self, which: usize, milliseconds: u32) {
        surface::set_timer(self.inside.bar.get(), which, milliseconds);
    }
}

impl Inside {
    fn draw(&self) {
        let parts = &mut *self.parts.borrow_mut();
        let picture = parts.controls.picture(&mut parts.icons, &mut *fonts().borrow_mut());
        let bar = corner(parts.controls.area);
        surface::set_glass(self.bar.get(), &parts.controls.look, Rect::new(0, 0, picture.width, picture.height), &[]);
        put(self.bar.get(), bar, &picture);
        surface::set_readable(self.bar.get(), parts.controls.readable(bar));
    }

    /// Something can come above the windows that stay on top, also one of the program that is captured.
    fn stay_on_top(&self) {
        let parts = self.parts.borrow();
        // Not the dark panes: a message that says that something is wrong has to stay above those.
        let floats = parts.sides.iter().chain(&parts.over).map(|float| float.0);
        // The last one is the highest.
        floats.chain([self.bar.get()]).chain(parts.tip.as_ref().map(|tip| tip.0)).for_each(surface::raise);
        surface::set_timer(self.bar.get(), ON_TOP, ON_TOP_EVERY);
    }

    fn moved(&self, to: Point) {
        let is_over = {
            let parts = &mut *self.parts.borrow_mut();
            let Some(screen) = monitor_at(to).map(|monitor| monitor.area).or(Some(self.area)) else { return };
            if !parts.controls.pointer_moved(to, screen) {
                return;
            }
            parts.tip = None;
            parts.controls.is_over_button()
        };
        self.draw();
        let bar = self.bar.get();
        // Anywhere else the bar can be dragged.
        surface::set_cursor(bar, Some(if is_over { Cursor::Hand } else { Cursor::Move }));
        if is_over { surface::set_timer(bar, TIP, TIP_DELAY) } else { surface::stop_timer(bar, TIP) }
    }

    fn hears(&self, input: Input) -> bool {
        // It is on its way out, or not there yet.
        if self.bar.get().is_null() {
            return false;
        }
        match input {
            Input::Timer(ON_TOP) => self.stay_on_top(),
            Input::Timer(TIP) => {
                let parts = &mut *self.parts.borrow_mut();
                let tip = parts.controls.tip_picture(&mut *fonts().borrow_mut());
                parts.tip = tip.and_then(|(at, picture)| Float::picture(corner(at), &picture, InCaptures::Never));
            }
            Input::Timer(which) => (self.hears)(Heard::Timer(which)),
            // Asked again, because the bar moves under the pointer.
            Input::Move { .. } => self.moved(input::pointer()),
            Input::Leave => self.moved(NOWHERE),
            Input::Press { button: MouseButton::Left, on_screen, .. } => {
                {
                    let parts = &mut *self.parts.borrow_mut();
                    parts.tip = None;
                    parts.controls.pointer_pressed(on_screen);
                }
                self.draw();
            }
            Input::Release { button: MouseButton::Left, on_screen, .. } => {
                let clicked = self.parts.borrow_mut().controls.pointer_released(on_screen);
                self.draw();
                if let Some(button) = clicked {
                    (self.hears)(Heard::Clicked(button));
                }
            }
            Input::Focus(false) => {
                let had_it = self.parts.borrow_mut().controls.lose_keyboard();
                if had_it {
                    self.draw();
                }
            }
            Input::Key { code, held, .. } => {
                if let Some(forwards) = match code {
                    0x09 => Some(!held.shift),
                    0x25 | 0x27 => Some(code == 0x27),
                    _ => None,
                } {
                    self.parts.borrow_mut().controls.step(forwards);
                    self.draw();
                    return true;
                }
                let focused = self.parts.borrow().controls.focused().filter(|_| matches!(code, 0x0D | 0x20));
                (self.hears)(focused.map_or(Heard::Key(code), Heard::Clicked));
                return true;
            }
            _ => {}
        }
        false
    }
}
