//! The window of the quick toolbar. What is in it comes from `oddsnap_core::quick_bar`.

use super::{corner, fonts, put, tip::Tip};
use oddsnap_core::geometry::Rect;
use oddsnap_core::icons::IconCache;
use oddsnap_core::look::Look;
use oddsnap_core::quick_bar::{Change, Move, QuickBar};
use oddsnap_core::text::Fonts;
use oddsnap_desktop::surface::{self, InCaptures, Input, Kind, Start};
use oddsnap_desktop::{Handle, NO_WINDOW};
use oddsnap_editor::{Cursor, MouseButton};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const TIP: usize = 1;

type Done = Box<dyn FnOnce(Option<&'static str>)>;

struct Open {
    window: Cell<Handle>,
    bar: RefCell<QuickBar>,
    icons: RefCell<IconCache>,
    look: Look,
    /// Where the buttons are, and what they say.
    tips: Vec<(Rect, String)>,
    tip: RefCell<Tip>,
    chosen: Cell<Option<&'static str>>,
    is_closing: Cell<bool>,
    done: RefCell<Option<Done>>,
}

thread_local! {
    static OPEN: Cell<Handle> = const { Cell::new(NO_WINDOW) };
}

/// False when it was not open.
pub fn close() -> bool {
    let window = OPEN.get();
    surface::close(window);
    !window.is_null()
}

/// `done` gets the tool that was chosen, once the window is gone. The tips are one for each button.
pub fn open(look: Look, bar: impl FnOnce(&mut dyn Fonts) -> QuickBar, title: &str, tips: &[String], done: impl FnOnce(Option<&'static str>) + 'static) -> bool {
    let bar = bar(&mut *fonts().borrow_mut());
    let start = Start { kind: Kind::Float, area: bar.place, blends: true, is_click_through: false, in_captures: InCaptures::Usually, right_to_left: false };
    let tips = bar.buttons().map(|(_, _, area)| area).zip(tips.iter().cloned()).collect();
    let open = Rc::new(Open {
        window: Cell::default(),
        bar: RefCell::new(bar),
        icons: RefCell::default(),
        look,
        tips,
        tip: RefCell::default(),
        chosen: Cell::new(None),
        is_closing: Cell::default(),
        done: RefCell::new(Some(Box::new(done))),
    });
    let hears = open.clone();
    let Some(window) = surface::open(start, Rc::new(move |_, input| hears.hears(input))) else { return false };
    open.window.set(window);
    OPEN.set(window);
    surface::set_title(window, title);
    open.draw();
    surface::show(window, true);
    true
}

impl Open {
    fn draw(&self) {
        let bar = self.bar.borrow();
        let image = bar.picture(&mut self.icons.borrow_mut(), &mut *fonts().borrow_mut());
        surface::set_glass(self.window.get(), &bar.look, Rect::new(0, 0, image.width, image.height), &[]);
        put(self.window.get(), corner(bar.place), &image);
        surface::set_readable(self.window.get(), bar.readable());
    }

    fn act(&self, act: impl FnOnce(&mut QuickBar) -> Change) {
        let change = act(&mut self.bar.borrow_mut());
        let is_over = self.bar.borrow().is_over_button();
        surface::set_cursor(self.window.get(), Some(if is_over { Cursor::Hand } else { Cursor::Arrow }));
        if change.chosen.is_some() {
            self.chosen.set(change.chosen);
            self.close();
        } else if change.is_drawn {
            surface::want_draw(self.window.get());
        }
    }

    /// Closing the window in front takes the keyboard from it, which would close it again.
    fn close(&self) {
        if !self.is_closing.replace(true) {
            surface::close(self.window.get());
        }
    }

    fn hears(&self, input: Input) -> bool {
        let window = self.window.get();
        match input {
            Input::Draw => self.draw(),
            Input::Gone => {
                self.is_closing.set(true);
                self.tip.take();
                OPEN.set(NO_WINDOW);
                if let Some(done) = self.done.take() {
                    done(self.chosen.get());
                }
            }
            Input::Focus(false) | Input::CloseWanted => self.close(),
            Input::Timer(TIP) => self.tip.borrow_mut().show(window, &self.look, InCaptures::Usually),
            Input::Move { at, .. } => {
                self.tip.borrow_mut().want(window, TIP, self.tips.iter().find(|(area, _)| area.contains(at)).cloned());
                self.act(|bar| bar.moved(Some(at)));
            }
            Input::Leave => {
                self.tip.borrow_mut().want(window, TIP, None);
                self.act(|bar| bar.moved(None));
            }
            Input::Press { button: MouseButton::Left, at, .. } => {
                self.tip.borrow_mut().hide(window, TIP);
                self.act(|bar| bar.press(at));
            }
            Input::Release { button: MouseButton::Left, at, .. } => self.act(|bar| bar.release(at)),
            Input::Key { code, held, .. } => {
                let to = match code {
                    0x1B => {
                        self.close();
                        return true;
                    }
                    0x0D | 0x20 => {
                        self.act(|bar| bar.choose());
                        return true;
                    }
                    0x09 if held.shift => Move::Back,
                    0x09 => Move::Next,
                    0x25 => Move::Left,
                    0x27 => Move::Right,
                    0x26 => Move::Up,
                    0x28 => Move::Down,
                    _ => return false,
                };
                self.act(|bar| bar.go(to));
                return true;
            }
            _ => {}
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::geometry::Point;
    use oddsnap_core::look::Color;
    use oddsnap_core::tools::ALL;
    use oddsnap_desktop::system::surface::{look_at, next_picture, send};
    use oddsnap_drawing::Modifiers;

    fn open_one() -> (Handle, Rc<Cell<Option<Option<&'static str>>>>) {
        let look = Look::new(true, Color::rgb(76, 194, 255), 1.0);
        let tools: Vec<_> = ALL.iter().take(3).map(|tool| (*tool, tool.label.to_owned())).collect();
        let tips = tools.iter().map(|(_, label)| label.clone()).collect::<Vec<_>>();
        let chosen = Rc::new(Cell::new(None));
        let to = chosen.clone();
        let make = |fonts: &mut dyn Fonts| QuickBar::new(tools, look, Rect::new(0, 0, 1920, 1040), false, fonts);
        assert!(open(look, make, "Capture", &tips, move |tool| to.set(Some(tool))));
        (OPEN.get(), chosen)
    }

    #[test]
    fn a_click_chooses_a_tool_and_closes_it() {
        let (window, chosen) = open_one();
        let made = look_at(window).unwrap();
        assert!(made.is_shown && made.picture.pixels.iter().any(|pixel| *pixel != 0));
        let second = Rect::new(0, 0, made.picture.width, made.picture.height);
        // Somewhere on the second of three.
        let at = Point { x: second.w / 2, y: second.h / 2 };
        send(window, Input::Move { at, on_screen: at });
        assert!(next_picture(window));
        send(window, Input::Press { button: MouseButton::Left, at, on_screen: at, clicks: 1, is_pen: false });
        send(window, Input::Release { button: MouseButton::Left, at, on_screen: at });
        assert_eq!(chosen.get(), Some(Some(ALL[1].id)));
        assert!(look_at(window).is_none() && !close());
    }

    #[test]
    fn it_closes_when_the_user_goes_elsewhere() {
        let (window, chosen) = open_one();
        send(window, Input::Focus(false));
        assert_eq!((chosen.get(), look_at(window).is_none()), (Some(None), true));
        let (window, chosen) = open_one();
        send(window, Input::Key { code: 0x1B, held: Modifiers::default(), repeats: false });
        assert_eq!((chosen.get(), look_at(window).is_none()), (Some(None), true));
    }
}
