//! The small windows of OddSnap: the text that was read, the first start, what is new, and how it works. They are
//! described here as data, with what they do. Each system draws them with its own controls.
//!
//! The one that draws asks for the view again after every event and changes only what is different. The parts are the
//! same ones as long as `View::page` is, so a text field keeps its cursor.

mod demo;
mod news;
mod reading;
mod setup;
mod smaller;

pub use demo::{time as demo_time, Demo, LOOP_STARTS};
pub use news::{is_due, News, Note, Seen, Wish as NewsWish};
pub use reading::{engine_setting, Reading, Wish as ReadingWish};
pub use setup::{how_it_works, pressed_step, ready_text, Setup, Wish as SetupWish};
pub use smaller::{size_text, Smaller, Wish as SmallerWish};

/// All texts are in the language of the user.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub title: String,
    pub width: i32,
    /// As high as what is in it without one.
    pub height: Option<i32>,
    /// It can get another size, but none smaller than this. The field that grows takes what is left.
    pub smallest: Option<(i32, i32)>,
    pub stays_on_top: bool,
    /// In the corner where messages are, and it does not take the keyboard. In the middle otherwise.
    pub is_in_corner: bool,
    /// It is in English, so it is never turned for languages that are read from right to left.
    pub is_left_to_right: bool,
    /// Every place without a control moves the window, not only the bar at the top.
    pub moves_anywhere: bool,
    pub page: usize,
    pub body: Vec<Part>,
    /// Which of how many pages, as dots in the footer.
    pub dots: Option<(usize, usize)>,
    /// In the footer, small.
    pub note: String,
    /// The main one last. A system that has it first turns them around.
    pub buttons: Vec<Press>,
}

impl View {
    /// The user changed a switch or a list, so that is what it shows now, also when the app does not take it over. Without
    /// this nobody would see that the old value has to come back.
    pub fn was_used(&mut self, id: &str, event: &Event) {
        for part in &mut self.body {
            show_used(part, id, event);
        }
    }
}

fn show_used(part: &mut Part, id: &str, event: &Event) {
    let control = match part {
        Part::Row { id: other, control, .. } if *other == id => control,
        Part::Line(items) => match items.iter_mut().find(|item| item.id == id) {
            Some(item) => &mut item.control,
            None => return,
        },
        Part::Middle(all) => return all.iter_mut().for_each(|part| show_used(part, id, event)),
        _ => return,
    };
    match (control, event) {
        (Control::Switch(on), Event::Switched(now)) => *on = *now,
        (Control::Choice { chosen, .. } | Control::Languages { chosen, .. }, Event::Chosen(now)) => *chosen = *now,
        _ => {}
    }
}

#[test]
fn what_was_used_shows_its_new_value() {
    let row = |id, control| Part::Row { id, icon: None, title: String::new(), help: String::new(), control };
    let item = |id, control| Item { id, name: String::new(), control, is_enabled: true };
    let list = |chosen| Control::Choice { items: vec!["a".into(), "b".into()], chosen };
    let view = |on, chosen| View { body: vec![row("a", Control::Switch(on)), Part::Line(vec![item("b", list(0)), item("c", list(chosen))])], ..View::default() };
    let mut shown = view(false, 0);
    shown.was_used("a", &Event::Switched(true));
    shown.was_used("c", &Event::Chosen(1));
    shown.was_used("b", &Event::Pressed);
    assert_eq!(shown, view(true, 1));
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Press {
    pub id: &'static str,
    pub label: String,
    /// Has the color, and Enter presses it.
    pub is_main: bool,
    pub is_hidden: bool,
    /// It is there, but cannot be pressed now.
    pub is_off: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// The picture of OddSnap.
    Logo,
    /// The name of a page, large.
    Heading(String),
    /// The same with the picture of OddSnap before it, less large.
    Title(String),
    /// Under a heading, in the second color.
    Quiet(String),
    Text(String),
    /// Small and in the second color. There is no room for it while it is empty.
    Small(String),
    /// A row like those of the settings.
    Row { id: &'static str, icon: Option<&'static str>, title: String, help: String, control: Control },
    /// Next to each other, and on a new line where they don't fit.
    Line(Vec<Item>),
    Field(Field),
    /// Values to choose for the field under them, next to each other.
    Presets(Vec<Press>),
    /// Text over one line, no longer than `most` letters, with its unit after it. The name is only for screen readers.
    Short { id: &'static str, name: String, text: String, after: String, most: usize, is_enabled: bool },
    /// In the middle of the window, and each in the middle of its line.
    Middle(Vec<Part>),
    /// At most this high, and then it scrolls. Always from left to right, because it is in English.
    Notes(Vec<Note>, i32),
    Link { id: &'static str, label: String },
    /// `Panel::picture`, as wide as the window. A screen reader says the text.
    Picture(String),
    /// One of a list, where one is marked. All of it can be pressed.
    Step { id: &'static str, number: usize, title: String, text: String, is_marked: bool },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Control {
    Switch(bool),
    Choice { items: Vec<String>, chosen: usize },
    /// A long one that gets shorter while someone types a part of a name or of a code. `none` is there when nothing is left.
    Languages { items: Vec<String>, codes: Vec<&'static str>, none: String, chosen: usize },
    Button { label: String, is_main: bool },
    /// The keys, or what to do when there are none. After a click it says "Press keys...".
    Shortcut(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: &'static str,
    /// Only for screen readers.
    pub name: String,
    pub control: Control,
    pub is_enabled: bool,
}

/// Text over more than one line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Field {
    pub id: &'static str,
    /// Only for screen readers.
    pub name: String,
    pub text: String,
    pub is_read_only: bool,
    /// Takes the height that is left. Another one gets higher with its text, to `most`.
    pub grows: bool,
    pub least: i32,
    pub most: i32,
    /// In its middle, over the text.
    pub status: String,
    pub is_busy: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Pressed,
    Switched(bool),
    Chosen(usize),
    Typed(String),
    /// Modifiers and key, as in the settings. Whether they can be used is asked by the app.
    Keys(u32, u32),
    /// Escape, or the button in the corner. The id is empty.
    Closing,
    /// Another window has the keyboard. The id is empty.
    Left,
}

/// One of these windows in the app.
pub trait Panel {
    fn view(&self) -> View;
    fn event(&self, id: &str, event: Event);
    /// For `Part::Picture`: `width` is in dots. The seconds are since the window was shown.
    fn picture(&self, _width: i32, _seconds: f64) -> Option<oddsnap_core::image::Image> {
        None
    }
    /// When the view or the picture is different by itself, in seconds from now. Nothing when it only changes after an
    /// event.
    fn changes_in(&self, _seconds: f64) -> Option<f64> {
        None
    }
}
