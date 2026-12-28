//! Captures that float above other windows. What they do and look like comes from `oddsnap_editor::pin`. The app keeps
//! one [`Pins`].

use super::{all_screens, corner, monitor_under_pointer};
use crate::editor_window::Host;
use oddsnap_core::geometry::Point;
use oddsnap_core::image::Image;
use oddsnap_core::look::Look;
use oddsnap_desktop::menu::{self, Corner, Entry, Row};
use oddsnap_desktop::surface::{self, InCaptures, Input, Kind, Start};
use oddsnap_desktop::{clipboard, input, open_with, screen, Handle, NO_WINDOW};
use oddsnap_editor::pin::{self, Moved, Pin, PinAsk};
use oddsnap_editor::MouseButton;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::{Rc, Weak};

/// The key for menus.
const MENU: u32 = 0x5D;

pub struct Pins {
    host: Rc<dyn Host>,
    open: RefCell<Vec<Rc<Pinned>>>,
}

struct Pinned {
    me: Weak<Pinned>,
    pins: Weak<Pins>,
    host: Rc<dyn Host>,
    window: Cell<Handle>,
    /// The saved capture, when there is one.
    path: Option<PathBuf>,
    pin: RefCell<Pin>,
}

fn look(scale: f32, host: &dyn Host) -> Look {
    screen::look(scale * host.ui_scale())
}

fn rows(all: Vec<pin::Row>) -> Vec<Row> {
    let entry = |(id, text): (usize, String)| Entry { id, text, ..Entry::default() };
    let row = |row| match row {
        pin::Row::Entry(id, text) => Row::Entry(entry((id, text))),
        pin::Row::Group(name, entries) => Row::Group(name, entries.into_iter().map(entry).collect()),
        pin::Row::Separator => Row::Line,
    };
    all.into_iter().map(row).collect()
}

impl Pins {
    pub fn new(host: Rc<dyn Host>) -> Rc<Self> {
        Rc::new(Self { host, open: RefCell::default() })
    }

    /// The language or the size for everything is another one.
    pub fn restyle_all(&self) {
        let all = self.open.borrow().clone();
        all.iter().for_each(|pinned| pinned.follow());
    }

    pub fn close_all(&self) {
        // Closing one takes it out of the list.
        let all = self.open.borrow().clone();
        all.iter().for_each(|pinned| surface::close(pinned.window.get()));
    }

    /// `path` is the saved capture, when there is one.
    pub fn open(self: &Rc<Self>, picture: Image, path: Option<PathBuf>) {
        if picture.width < 1 || picture.height < 1 {
            return;
        }
        let Some(monitor) = monitor_under_pointer() else { return };
        let pin = Pin::new(picture, look(monitor.scale, &*self.host), monitor.work, all_screens());
        let start = Start { kind: Kind::Float, area: pin.place(), blends: true, is_click_through: false, in_captures: InCaptures::Always, right_to_left: false };
        let pinned = Rc::new_cyclic(|me| Pinned {
            me: me.clone(),
            pins: Rc::downgrade(self),
            host: self.host.clone(),
            window: Cell::default(),
            path,
            pin: RefCell::new(pin),
        });
        let hears = pinned.clone();
        let Some(window) = surface::open(start, Rc::new(move |_, input| hears.hears(input))) else {
            self.host.tell_error("Pin failed", "OddSnap could not open this image.", "");
            return;
        };
        pinned.window.set(window);
        surface::set_title(window, &self.host.words()(pin::TITLE));
        self.open.borrow_mut().push(pinned.clone());
        pinned.draw();
        surface::add_shadow(window);
        surface::show(window, true);
    }
}

impl Pinned {
    fn follow(&self) {
        let look = look(surface::scale(self.window.get()), &*self.host);
        self.act(|pin| pin.set_look(look, all_screens()));
    }

    fn act(&self, act: impl FnOnce(&mut Pin) -> Moved) -> bool {
        // The system can say something while it moves the window, for what is done already.
        let Ok(mut pin) = self.pin.try_borrow_mut() else { return false };
        let moved = act(&mut pin);
        let (place, opacity) = (pin.place(), pin.opacity());
        drop(pin);
        let window = self.window.get();
        surface::set_opacity(window, opacity as f32);
        if moved.is_drawn {
            surface::want_draw(window);
        } else if moved.is_placed {
            surface::place(window, place);
        }
        self.tell_cursor();
        if let Some(ask) = moved.ask {
            self.answer(ask);
        }
        moved.taken
    }

    fn tell_cursor(&self) {
        if let Ok(pin) = self.pin.try_borrow() {
            surface::set_cursor(self.window.get(), Some(pin.cursor()));
        }
    }

    fn draw(&self) {
        let Ok(mut pin) = self.pin.try_borrow_mut() else { return };
        let place = pin.place();
        let mut pixels = vec![0; place.w as usize * place.h as usize];
        pin.draw(&mut pixels);
        drop(pin);
        super::put(self.window.get(), corner(place), &Image { pixels, width: place.w, height: place.h });
    }

    fn answer(&self, ask: PinAsk) {
        let picture = || self.pin.borrow().picture().clone();
        match ask {
            PinAsk::Close => surface::close(self.window.get()),
            PinAsk::CloseAll => {
                if let Some(pins) = self.pins.upgrade() {
                    pins.close_all();
                }
            }
            PinAsk::Copy => {
                if let Err(why) = clipboard::copy(&picture(), self.path.as_deref().filter(|path| path.is_file())) {
                    self.host.tell_error("Copy failed", why, "");
                }
            }
            PinAsk::Edit => {
                self.host.edit(picture(), self.path.clone().filter(|path| path.is_file()));
                surface::close(self.window.get());
            }
            PinAsk::Print => {
                if let Err(why) = open_with::print(self.window.get(), picture(), self.host.when_printing_fails()) {
                    self.host.tell_error("Printing failed", "", &why);
                }
            }
        }
    }

    fn show_menu(&self, at: Point) {
        self.pin.borrow_mut().let_go();
        let (words, look) = (self.host.words(), look(surface::scale(self.window.get()), &*self.host));
        let all = rows(Pin::menu(&*words));
        if let Some(id) = menu::show(self.window.get(), &all, at, Corner::Top, self.host.is_right_to_left(), &look) {
            self.act(|pin| pin.menu_chosen(id));
        }
    }

    fn hears(&self, input: Input) -> bool {
        match input {
            Input::Draw => self.draw(),
            // The window moves with the mouse, so only places on the screens are sure.
            Input::Press { button: MouseButton::Left, on_screen, .. } => {
                self.pin.borrow_mut().press(on_screen);
                surface::activate(self.window.get());
            }
            Input::Move { on_screen, .. } => {
                self.act(|pin| pin.moved(on_screen));
            }
            Input::Release { button: MouseButton::Left, on_screen, .. } => {
                self.act(|pin| pin.release(on_screen));
            }
            Input::Release { button: MouseButton::Right, on_screen, .. } => self.show_menu(on_screen),
            Input::LostMouse => {
                if let Ok(mut pin) = self.pin.try_borrow_mut() {
                    pin.let_go();
                }
            }
            Input::Leave => {
                self.act(Pin::leave);
            }
            Input::Wheel { steps, .. } => (0..steps.abs()).for_each(|_| {
                self.act(|pin| pin.wheel(steps > 0, input::pointer(), input::held()));
            }),
            Input::Key { code: MENU, .. } => {
                let place = self.pin.borrow().place();
                self.show_menu(Point { x: place.x + place.w / 2, y: place.y + place.h / 2 });
                return true;
            }
            Input::Key { code, held, .. } => return self.act(|pin| pin.key(code, held)),
            Input::Scaled(_) | Input::ScreensChanged | Input::LooksChanged => {
                self.follow();
            }
            Input::CloseWanted => surface::close(self.window.get()),
            Input::Gone => {
                self.window.set(NO_WINDOW);
                if let (Some(pins), Some(me)) = (self.pins.upgrade(), self.me.upgrade()) {
                    pins.open.borrow_mut().retain(|open| !Rc::ptr_eq(open, &me));
                }
            }
            _ => {}
        }
        false
    }
}
