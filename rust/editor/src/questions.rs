//! The small windows that ask one thing: whether something should happen, how large a picture should be, and how large
//! its file may be. As in `ThemedConfirmDialog.cs`, `ResizeWindow.cs` and `ShrinkWindow.cs`.

use crate::form::{Control, Event, Form, Id, Paint, Skin, ABOVE, EDGE, HEIGHT};
use crate::ink::{body, secondary};
use crate::line::Line;
use crate::pane::{Dialog, Reaction};
use crate::pictures::LARGEST;
use oddsnap_core::geometry::Rect;
use oddsnap_core::text::Style;

const WIDTH: i32 = 448;
const YES: Id = ("yes", 0);
const NO: Id = ("no", 0);

/// Yes or no. Its answer is whether it was yes.
pub struct Question {
    form: Form,
    title: &'static str,
    message: String,
    /// Shown until what follows is done.
    waits: bool,
}

impl Question {
    /// The texts are in English. `is_danger` when something is lost by a yes.
    pub fn new(skin: Skin, title: &'static str, message: &str, yes: &str, no: &str, is_danger: bool) -> Self {
        let message = skin.word(message);
        let mut form = Form::new(skin);
        form.button(YES, yes, if is_danger { Paint::Danger } else { Paint::Accent });
        form.button(NO, no, Paint::Plain);
        form.focus(YES);
        Self { form, title, message, waits: false }
    }

    /// Whether the changes of an editor may be lost.
    pub fn discard(skin: Skin) -> Self {
        Self::new(skin, "Discard changes?", "Your changes to this image have not been saved.", "Discard", "Cancel", true)
    }

    fn lines(&self) -> (Vec<String>, Style, Vec<String>) {
        let (skin, width) = (&self.form.skin, self.form.skin.px(WIDTH - EDGE * 2));
        let large = Style::bold(20.0 * skin.look.scale);
        (skin.wrapped(&skin.word(self.title), &large, width), large.clone(), skin.wrapped(&self.message, &body(&skin.look), width))
    }
}

impl Dialog for Question {
    type Ask = bool;

    fn form(&self) -> &Form {
        &self.form
    }

    fn form_mut(&mut self) -> &mut Form {
        &mut self.form
    }

    fn title(&self) -> &'static str {
        self.title
    }

    fn opening_size(&self) -> (i32, i32) {
        let (skin, (title, _, message)) = (&self.form.skin, self.lines());
        let height = skin.px(ABOVE) + title.len() as i32 * skin.px(27) + skin.px(8) + message.len() as i32 * skin.px(20) + self.form.footer();
        (skin.px(WIDTH), height)
    }

    fn layout(&mut self, size: (i32, i32)) {
        let (title, large, message) = self.lines();
        self.form.start_layout(size);
        let (look, width) = (self.form.skin.look, size.0 - self.form.skin.px(EDGE) * 2);
        let area = Rect::new(look.px(EDGE), look.px(ABOVE), width, 0);
        let y = self.form.say(&title, &large, look.text, area, look.px(27), false) + look.px(8);
        self.form.say(&message, &body(&look), look.text, Rect { y, ..area }, look.px(20), false);
        self.form.place_answers(&[YES, NO]);
    }

    fn happened(&mut self, event: Event) -> Reaction<bool> {
        match event {
            Event::Clicked(YES) | Event::Accepted if !self.waits => {
                self.waits = true;
                Reaction::own(true)
            }
            Event::Clicked(NO) | Event::Cancelled => Reaction::own(false),
            _ => Reaction::default(),
        }
    }

    fn closed(&mut self) -> Reaction<bool> {
        Reaction::own(false)
    }
}

const ACROSS: Id = ("width", 0);
const DOWN: Id = ("height", 0);
const PRESET: &str = "preset";
const PERCENTS: [i32; 5] = [25, 50, 75, 100, 200];

/// How large a picture should be. Width and height keep their proportions. Its answer is None to leave it as it is.
pub struct SizeQuestion {
    form: Form,
    original: (i32, i32),
}

fn number(value: f64) -> String {
    (value.round_ties_even() as i64).max(1).to_string()
}

impl SizeQuestion {
    pub fn new(skin: Skin, original: (i32, i32)) -> Self {
        let mut form = Form::new(skin);
        form.add(ACROSS, "Width", Control::Field { line: Line::default(), most: 5, always_left: false });
        form.add(DOWN, "Height", Control::Field { line: Line::default(), most: 5, always_left: false });
        for (i, percent) in PERCENTS.iter().enumerate() {
            form.add_named((PRESET, i), format!("{percent}%"), Control::Button { paint: Paint::Plain, icon: None, shows_name: true });
        }
        form.button(YES, "Resize", Paint::Accent);
        form.button(NO, "Cancel", Paint::Plain);
        let mut question = Self { form, original };
        question.set_width(f64::from(original.0));
        question.form.focus(ACROSS);
        question.form.select_all(ACROSS);
        question
    }

    fn set_width(&mut self, width: f64) {
        self.form.set_field(ACROSS, &number(width));
        self.form.set_field(DOWN, &number(width * f64::from(self.original.1) / f64::from(self.original.0)));
        self.check();
    }

    fn follow(&mut self, changed: Id, other: Id, ratio: f64) {
        if let Some(value) = self.form.field_text(changed).trim().parse::<i32>().ok().filter(|value| *value > 0) {
            self.form.set_field(other, &number(f64::from(value) * ratio));
        }
    }

    fn check(&mut self) {
        self.form.item_mut(YES).is_enabled = self.read().is_some();
    }

    fn read(&self) -> Option<(i32, i32)> {
        let edge = |id| self.form.field_text(id).trim().parse::<i32>().ok().filter(|value| (1..=LARGEST).contains(value));
        Some((edge(ACROSS)?, edge(DOWN)?))
    }
}

impl Dialog for SizeQuestion {
    type Ask = Option<(i32, i32)>;

    fn form(&self) -> &Form {
        &self.form
    }

    fn form_mut(&mut self) -> &mut Form {
        &mut self.form
    }

    fn title(&self) -> &'static str {
        "Resize"
    }

    fn opening_size(&self) -> (i32, i32) {
        let skin = &self.form.skin;
        (skin.px(WIDTH), skin.px(ABOVE) + skin.px(19) + skin.px(8) + skin.px(HEIGHT) + skin.px(12) + skin.px(HEIGHT) + self.form.footer())
    }

    fn layout(&mut self, size: (i32, i32)) {
        self.form.start_layout(size);
        let look = self.form.skin.look;
        let (edge, high, between) = (look.px(EDGE), look.px(HEIGHT), look.px(28));
        let wide = (size.0 - edge * 2 - between) / 2;
        let mut y = look.px(ABOVE);
        for (x, id) in [(edge, ACROSS), (edge + wide + between, DOWN)] {
            let name = self.form.item(id).name.clone();
            self.form.say(&[name], &body(&look), look.text, Rect::new(x, y, wide, 0), look.px(19), false);
            self.form.place(id, Rect::new(x, y + look.px(27), wide, high));
        }
        y += look.px(27);
        let times = self.form.skin.measure("\u{d7}", &body(&look)).0;
        self.form.say(&["\u{d7}".to_owned()], &body(&look), look.text, Rect::new(edge + wide + (between - times) / 2, y, times + 1, 0), high, false);
        y += high + look.px(12);
        let mut x = edge;
        for i in 0..PERCENTS.len() {
            let wide = self.form.needed((PRESET, i)).max(look.px(56));
            self.form.place((PRESET, i), Rect::new(x, y, wide, high));
            x += wide + look.px(8);
        }
        self.form.place_answers(&[YES, NO]);
    }

    fn happened(&mut self, event: Event) -> Reaction<Self::Ask> {
        let (width, height) = (f64::from(self.original.0), f64::from(self.original.1));
        match event {
            Event::Changed(DOWN) => self.follow(DOWN, ACROSS, width / height),
            // Something was cut from the one with the focus.
            Event::Changed(("", _)) if self.form.is_focused(DOWN) => self.follow(DOWN, ACROSS, width / height),
            Event::Changed(_) => self.follow(ACROSS, DOWN, height / width),
            Event::Clicked((PRESET, i)) => self.set_width(width * f64::from(PERCENTS[i]) / 100.0),
            Event::Clicked(YES) | Event::Accepted => {
                return self.read().map_or_else(Reaction::default, |size| Reaction::own(Some(size)));
            }
            Event::Clicked(NO) | Event::Cancelled => return Reaction::own(None),
            _ => {}
        }
        self.check();
        Reaction::redraw(self.form.all())
    }

    fn closed(&mut self) -> Reaction<Self::Ask> {
        Reaction::own(None)
    }
}

const LIMIT: Id = ("limit", 0);
/// 10 is Discord without paying, 25 most email.
const MEGABYTES: [u32; 7] = [1, 5, 10, 25, 50, 100, 500];
const MEGABYTE: f64 = 1_000_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Smaller {
    /// Save a copy with at most this many bytes. Then call `finished`, and `progress` in between.
    Save(u64),
    /// Also stops saving.
    Close,
}

/// How large the file of a smaller copy may be.
pub struct SmallerQuestion {
    form: Form,
    bytes: u64,
    is_recording: bool,
    /// Between the whole part of a number and the rest.
    decimal: char,
    status: String,
    is_saving: bool,
}

pub(crate) fn file_size(bytes: u64, decimal: char) -> String {
    if bytes < 1_000_000 {
        return format!("{} KB", (bytes / 1000).max(1));
    }
    let text = format!("{:.1}", (bytes as f64 / MEGABYTE * 10.0).round() / 10.0);
    format!("{} MB", text.strip_suffix(".0").unwrap_or(&text).replace('.', &decimal.to_string()))
}

/// The largest usual one that fits up to 10, or half of a tiny file.
fn first_limit(bytes: u64) -> f64 {
    let fits = MEGABYTES.into_iter().rfind(|limit| *limit <= 10 && f64::from(*limit) * MEGABYTE < bytes as f64);
    fits.map_or_else(|| ((bytes as f64 / 2.0 / MEGABYTE * 100.0).round_ties_even() / 100.0).max(0.01), f64::from)
}

impl SmallerQuestion {
    pub fn new(skin: Skin, bytes: u64, is_recording: bool, decimal: char) -> Self {
        let mut form = Form::new(skin);
        for (i, limit) in MEGABYTES.iter().enumerate().filter(|(_, limit)| f64::from(**limit) * MEGABYTE < bytes as f64) {
            form.add_named((PRESET, i), format!("{limit} MB"), Control::Button { paint: Paint::Plain, icon: None, shows_name: true });
        }
        let start = first_limit(bytes).to_string().replace('.', &decimal.to_string());
        form.add(LIMIT, "Megabytes", Control::Field { line: Line::new(&start), most: 6, always_left: false });
        form.button(YES, "Save as new", Paint::Accent);
        form.button(NO, "Cancel", Paint::Plain);
        form.focus(LIMIT);
        form.select_all(LIMIT);
        let mut question = Self { form, bytes, is_recording, decimal, status: String::new(), is_saving: false };
        question.check();
        question
    }

    fn read(&self) -> Option<u64> {
        let text = self.form.field_text(LIMIT).trim().replace(self.decimal, ".");
        let limit = text.parse::<f64>().ok().filter(|limit| *limit >= 0.01 && limit * MEGABYTE < self.bytes as f64)?;
        Some((limit * MEGABYTE) as u64)
    }

    fn check(&mut self) {
        self.form.item_mut(YES).is_enabled = self.read().is_some() && !self.is_saving;
        self.status = self.form.skin.word(if self.is_recording {
            "It gets a lower quality first, then fewer pixels if that is not enough."
        } else {
            "It becomes a JPEG if needed, with fewer pixels if that is not enough."
        });
    }

    fn say(&mut self, status: String) -> Reaction<Smaller> {
        self.status = status;
        let size = self.form.all();
        self.layout((size.w, size.h));
        Reaction::redraw(size)
    }

    fn set_saving(&mut self, is_saving: bool) {
        self.is_saving = is_saving;
        let ids: Vec<Id> = self.form.items().iter().map(|item| item.id).filter(|id| *id != NO).collect();
        for id in ids {
            self.form.item_mut(id).is_enabled = !is_saving;
        }
    }

    /// `done` goes from 0 to 1.
    pub fn progress(&mut self, done: f64) -> Reaction<Smaller> {
        let text = self.form.skin.word("Saving, {0}%").replace("{0}", &((done * 100.0) as i32).to_string());
        self.say(text)
    }

    /// The error, for the user. When it went well the window is closed instead.
    pub fn failed(&mut self, error: &str) -> Reaction<Smaller> {
        self.set_saving(false);
        self.say(error.to_owned())
    }

    /// The presets in rows, with the height of all of them.
    fn preset_places(&self) -> (Vec<(Id, Rect)>, i32) {
        let skin = &self.form.skin;
        let (left, right, gap, high) = (skin.px(EDGE), skin.px(WIDTH - EDGE), skin.px(8), skin.px(HEIGHT));
        let (mut x, mut y, mut places) = (left, 0, Vec::new());
        for item in self.form.items().iter().filter(|item| item.id.0 == PRESET) {
            let wide = self.form.needed(item.id).max(skin.px(56));
            if x + wide > right {
                (x, y) = (left, y + high + gap);
            }
            places.push((item.id, Rect::new(x, y, wide, high)));
            x += wide + gap;
        }
        let all = if places.is_empty() { 0 } else { y + high + gap };
        (places, all)
    }
}

impl Dialog for SmallerQuestion {
    type Ask = Smaller;

    fn form(&self) -> &Form {
        &self.form
    }

    fn form_mut(&mut self) -> &mut Form {
        &mut self.form
    }

    fn title(&self) -> &'static str {
        "Make smaller"
    }

    fn opening_size(&self) -> (i32, i32) {
        let skin = &self.form.skin;
        (skin.px(WIDTH), skin.px(ABOVE) + skin.px(19) + skin.px(8) + self.preset_places().1 + skin.px(HEIGHT) + skin.px(12) + skin.px(40) + self.form.footer())
    }

    fn layout(&mut self, size: (i32, i32)) {
        self.form.start_layout(size);
        let (look, (places, high)) = (self.form.skin.look, self.preset_places());
        let (edge, style) = (look.px(EDGE), body(&look));
        let width = size.0 - edge * 2;
        let now = self.form.skin.word("It is {0} now. Make it fit into:").replace("{0}", &file_size(self.bytes, self.decimal));
        let mut y = self.form.say(&[now], &style, look.text, Rect::new(edge, look.px(ABOVE), width, 0), look.px(19), false) + look.px(8);
        for (id, place) in places {
            self.form.place(id, Rect { y: y + place.y, ..place });
        }
        y += high;
        let (wide, tall) = (look.px(96), look.px(HEIGHT));
        self.form.place(LIMIT, Rect::new(edge, y, wide, tall));
        self.form.say(&["MB".to_owned()], &style, look.text, Rect::new(edge + wide + look.px(8), y, look.px(60), 0), tall, false);
        y += tall + look.px(12);
        let lines = self.form.skin.wrapped(&self.status, &style, width);
        self.form.say(&lines[..lines.len().min(2)], &style, secondary(&look), Rect::new(edge, y, width, 0), look.px(20), false);
        self.form.place_answers(&[YES, NO]);
    }

    fn happened(&mut self, event: Event) -> Reaction<Smaller> {
        match event {
            Event::Clicked((PRESET, i)) => self.form.set_field(LIMIT, &MEGABYTES[i].to_string()),
            Event::Clicked(YES) | Event::Accepted => {
                let Some(limit) = self.read().filter(|_| !self.is_saving) else { return Reaction::default() };
                self.set_saving(true);
                let text = self.form.skin.word("Saving...");
                let redraw = self.say(text).redraw;
                return Reaction { redraw, ..Reaction::own(Smaller::Save(limit)) };
            }
            Event::Clicked(NO) | Event::Cancelled => return Reaction::own(Smaller::Close),
            _ => {}
        }
        self.check();
        let size = self.form.all();
        self.layout((size.w, size.h));
        Reaction::redraw(size)
    }

    fn closed(&mut self) -> Reaction<Smaller> {
        Reaction::own(Smaller::Close)
    }
}
