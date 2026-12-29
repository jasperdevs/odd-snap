//! The small windows: `oddsnap-panels` says what is in them, and this draws it.

use crate::keys::{self, Heard};
use crate::look::{begin_at_chosen, describe, heading, is_in, label, logo, own_icon, relabel, soon, start as start_gtk, texture, turn, turn_left_to_right, Result, Scale};
use crate::page::{text_in, LongList};
use crate::{dialogs, sizes, x11};
use gtk4::prelude::*;
use gtk4::{gdk, glib};
use libadwaita as adw;
use libadwaita::prelude::*;
use oddsnap_panels::{Control, Event, Field, Note, Panel, Part, Press, View};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Around all that is in it.
const EDGE: i32 = 24;

pub struct Small {
    /// The name of the window. There is only one of each.
    pub id: &'static str,
    pub panel: Rc<dyn Panel>,
    pub is_right_to_left: bool,
    /// What a shortcut says while it waits, in the language of the user.
    pub press_keys: String,
    /// The size for everything of OddSnap, 1 is normal.
    pub scale: f64,
    /// `None` follows the system.
    pub dark: Option<bool>,
}

/// The widgets of a part that change.
enum Made {
    /// It is hidden without a text when the flag is set.
    Text(gtk4::Label, bool),
    Row(gtk4::Label, MadeControl),
    Line(Vec<MadeControl>),
    Field { text: gtk4::TextView, status: gtk4::Label, busy: gtk4::Spinner },
    Presets(Vec<gtk4::Button>),
    Short(gtk4::Entry),
    Link(gtk4::Button),
    Step(gtk4::Button),
    Picture(gtk4::Picture),
    /// Its texts are made with it and stay.
    Still,
}

enum MadeControl {
    Switch(gtk4::Switch),
    Choice(gtk4::DropDown),
    Languages(LongList),
    Button(gtk4::Button),
    Shortcut(gtk4::Button),
}

struct Window {
    start: Small,
    /// As it was asked for, or less when the monitor is too small for that.
    scale: Cell<Scale>,
    wanted: Cell<Scale>,
    press_keys: RefCell<String>,
    window: adw::Window,
    host: adw::Bin,
    /// What the controls show now.
    shown: RefCell<View>,
    /// In the order of `parts`.
    made: RefCell<Vec<Made>>,
    buttons: RefCell<Vec<gtk4::Button>>,
    note: RefCell<Option<gtk4::Label>>,
    opened: Instant,
    hearing: RefCell<Option<(&'static str, gtk4::Button)>>,
    /// We change controls, not the user.
    filling: Cell<bool>,
    /// Only the last timer counts.
    ticks: Cell<u32>,
}

thread_local! {
    static OPEN: RefCell<Vec<Rc<Window>>> = const { RefCell::new(Vec::new()) };
}

fn get(is_it: impl Fn(&Window) -> bool) -> Option<Rc<Window>> {
    OPEN.with_borrow(|open| open.iter().find(|window| is_it(window)).cloned())
}

/// For what the controls call: they never keep the window alive.
fn with(id: &'static str, run: impl FnOnce(&Window)) {
    if let Some(window) = get(|window| window.start.id == id) {
        run(&window);
    }
}

/// Shows it, or brings the one that is open to the front.
pub fn open(start: Small) -> Result<()> {
    if let Some(window) = get(|window| window.start.id == start.id) {
        window.window.present();
        return Ok(());
    }
    start_gtk(start.dark, start.is_right_to_left)?;
    let view = start.panel.view();
    let (scale, press_keys) = (Scale::new(start.scale), start.press_keys.clone());
    let window = adw::Window::builder().title(&view.title).resizable(view.smallest.is_some()).build();
    window.set_icon_name(Some("oddsnap"));
    let host = adw::Bin::builder().vexpand(true).build();
    let whole = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    // The one in the corner is a round panel without a bar.
    if !view.is_in_corner {
        let bar = adw::HeaderBar::new();
        bar.add_css_class("flat");
        whole.append(&bar);
    }
    whole.append(&host);
    window.set_content(Some(&whole));
    let made = Rc::new(Window {
        start,
        scale: Cell::new(scale),
        wanted: Cell::new(scale),
        press_keys: RefCell::new(press_keys),
        window: window.clone(),
        host,
        shown: RefCell::default(),
        made: RefCell::default(),
        buttons: RefCell::default(),
        note: RefCell::default(),
        opened: Instant::now(),
        hearing: RefCell::new(None),
        filling: Cell::new(false),
        ticks: Cell::new(0),
    });
    OPEN.with_borrow_mut(|open| open.push(made.clone()));
    made.listen();
    let (is_quiet, stays) = (view.is_in_corner, view.stays_on_top);
    let id = made.start.id;
    made.build_to_fit(view, true);
    window.connect_map(move |window| {
        x11::when_managed(window.upcast_ref(), move |window| {
            if stays {
                x11::keep_above(window);
            }
            if is_quiet {
                with(id, Window::go_to_corner);
            } else {
                x11::to_middle(window);
            }
        });
    });
    if is_quiet {
        x11::stay_quiet(window.upcast_ref());
        window.set_visible(true);
    } else {
        window.present();
        made.focus_first();
    }
    made.tick();
    Ok(())
}

/// Without asking.
pub fn close(id: &str) {
    if let Some(window) = get(|window| window.start.id == id) {
        OPEN.with_borrow_mut(|open| open.retain(|other| other.start.id != id));
        if window.hearing.take().is_some() {
            keys::listens(false);
        }
        window.window.destroy();
    }
}

/// `None` while it is not open. 0 when it is, but the system has no number for it.
pub fn handle(id: &str) -> Option<u64> {
    get(|window| window.start.id == id).map(|window| x11::number(&window.window))
}

/// Shows what is different now.
pub fn refresh(id: &'static str) {
    with(id, |window| {
        window.fill();
        window.tick();
    });
}

/// The language or the size for everything of OddSnap is another one. Everything that is open is made again.
pub fn restyle_all(is_right_to_left: bool, press_keys: &str, scale: f64) {
    let way = if is_right_to_left { gtk4::TextDirection::Rtl } else { gtk4::TextDirection::Ltr };
    if OPEN.with_borrow(Vec::is_empty) {
        return;
    }
    gtk4::Widget::set_default_direction(way);
    for window in OPEN.with_borrow(Clone::clone) {
        let view = window.start.panel.view();
        window.window.set_title(Some(&view.title));
        window.press_keys.replace(press_keys.to_owned());
        let scale = Scale::new(scale);
        let (is_resized, is_in_corner) = (window.wanted.replace(scale) != scale, view.is_in_corner);
        window.build_to_fit(view, is_resized);
        if is_in_corner {
            let id = window.start.id;
            soon(move || with(id, Window::go_to_corner));
        }
    }
}

/// Asks in this window. `then` comes after a yes to all. Each is a title, a text, yes and no.
pub fn ask(id: &'static str, questions: Vec<[String; 4]>, danger: bool, then: impl FnOnce() + 'static) {
    with(id, |window| dialogs::ask(window.window.upcast_ref(), questions, danger, then));
}

/// For a shortcut that the app has taken from the system. False when nobody waits for one.
pub fn takes_shortcut(modifiers: u32, key: u32) -> bool {
    let Some(window) = get(|window| window.hearing.borrow().is_some()) else { return false };
    window.heard(Heard::Keys(modifiers, key));
    true
}

impl Window {
    /// What belongs to the window as a whole.
    fn listen(&self) {
        let id = self.start.id;
        // The app decides, and then calls `close`.
        self.window.connect_close_request(move |_| {
            with(id, |window| window.tell("", Event::Closing));
            glib::Propagation::Stop
        });
        self.window.connect_is_active_notify(move |window| {
            if window.is_active() {
                return;
            }
            // By then it is known whether it went to a question of ours.
            soon(move || {
                with(id, |window| {
                    let this: &gtk4::Window = window.window.upcast_ref();
                    let ours = gtk4::Window::list_toplevels().into_iter().filter_map(|other| other.downcast::<gtk4::Window>().ok());
                    let is_asking = ours.into_iter().any(|other| other.is_visible() && other.transient_for().as_ref() == Some(this));
                    if !this.is_active() && !is_asking {
                        window.tell("", Event::Left);
                    }
                });
            });
        });
        let events = gtk4::EventControllerKey::new();
        events.connect_key_pressed(move |_, key, _, _| {
            let is_enter = matches!(key, gdk::Key::Return | gdk::Key::KP_Enter);
            let mut is_mine = key == gdk::Key::Escape;
            with(id, |window| {
                if is_mine {
                    // The setup is not left by accident.
                    let is_setup = window.shown.borrow().moves_anywhere;
                    if !is_setup {
                        window.tell("", Event::Closing);
                    }
                    return;
                }
                // A control that has the keyboard does its own thing with Enter.
                is_mine = is_enter && window.press_main();
            });
            if is_mine { glib::Propagation::Stop } else { glib::Propagation::Proceed }
        });
        self.window.add_controller(events);
    }

    /// Tells the app, and shows what became of it. The app can close the window meanwhile.
    fn tell(&self, id: &str, event: Event) {
        if self.filling.get() {
            return;
        }
        self.shown.borrow_mut().was_used(id, &event);
        self.start.panel.event(id, event);
        refresh(self.start.id);
    }

    /// False when there is no such button, or it is off.
    fn press_main(&self) -> bool {
        let main = self.shown.borrow().buttons.iter().find(|button| button.is_main && !button.is_off).map(|button| button.id);
        if let Some(main) = main {
            self.tell(main, Event::Pressed);
        }
        main.is_some()
    }

    fn filled(&self, change: impl FnOnce()) {
        let before = self.filling.replace(true);
        change();
        self.filling.set(before);
    }

    fn scale(&self) -> Scale {
        self.scale.get()
    }

    fn go_to_corner(&self) {
        x11::to_corner(self.window.upcast_ref(), self.scale().of(16));
    }

    fn set_scale(&self, scale: Scale) {
        self.scale.set(scale);
        scale.put_on(&self.window);
    }

    /// In the size that was asked for, or in a smaller one when the window would be higher than the monitor.
    fn build_to_fit(&self, view: View, is_resized: bool) {
        let wanted = self.wanted.get();
        self.set_scale(wanted);
        if let Some(free) = x11::free_height().filter(|_| wanted.0 > 100) {
            let height = view.height.unwrap_or_else(|| {
                self.build(view.clone());
                let (_, high, ..) = self.host.measure(gtk4::Orientation::Vertical, wanted.of(view.width));
                (f64::from(high) / wanted.times()).ceil() as i32
            });
            self.set_scale(Scale(sizes::percent_that_fits(wanted.0, height, free)));
        }
        let scale = self.scale();
        if let Some((width, height)) = view.smallest {
            self.window.set_size_request(scale.of(width), scale.of(height));
            if is_resized {
                self.window.set_default_size(scale.of(view.width), view.height.map_or(-1, |height| scale.of(height)));
            }
        }
        self.build(view);
    }

    /// Everything of a page.
    fn build(&self, view: View) {
        if self.hearing.take().is_some() {
            keys::listens(false);
        }
        let mut made = Vec::new();
        let grows = view.body.iter().any(|part| matches!(part, Part::Field(Field { grows: true, .. })));
        let in_middle = matches!(view.body[..], [Part::Middle(_)]);
        let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        for part in &view.body {
            body.append(&self.make(part, false, &mut made));
        }
        let edge = self.scale().of(EDGE);
        body.set_margin_start(edge);
        body.set_margin_end(edge);
        body.set_margin_top(self.scale().of(if view.is_in_corner { EDGE } else { 8 }));
        let inner: gtk4::Widget = if in_middle {
            body.set_valign(gtk4::Align::Center);
            body.set_vexpand(true);
            body.upcast()
        } else if view.height.is_none() || grows {
            body.set_vexpand(true);
            body.upcast()
        } else {
            body.set_margin_bottom(self.scale().of(16));
            gtk4::ScrolledWindow::builder().hscrollbar_policy(gtk4::PolicyType::Never).vexpand(true).child(&body).build().upcast()
        };
        let whole = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        whole.append(&inner);
        whole.append(&self.footer(&view));
        whole.set_size_request(if view.smallest.is_none() { self.scale().of(view.width) } else { -1 }, -1);
        if let (Some(height), None) = (view.height, view.smallest) {
            whole.set_height_request(self.scale().of(height));
        }
        // A long text would make the window as wide as it is.
        let widest = if view.smallest.is_none() { self.scale().of(view.width) } else { i32::MAX };
        let clamp = adw::Clamp::builder().maximum_size(widest).tightening_threshold(widest).child(&whole).build();
        if view.moves_anywhere {
            self.host.set_child(Some(&gtk4::WindowHandle::builder().child(&clamp).build()));
        } else {
            self.host.set_child(Some(&clamp));
        }
        if view.is_left_to_right {
            turn_left_to_right(self.host.upcast_ref());
        }

        self.filled(|| {
            for (part, one) in parts(&view).into_iter().zip(&made) {
                self.show_part(None, part, one);
            }
        });
        self.made.replace(made);
        self.shown.replace(view);
        self.show_picture();
        self.place_now();
    }

    /// GTK gives new controls their places with the next picture of the window. A second click that comes before that would
    /// be for nothing, so they get them now.
    fn place_now(&self) {
        let (width, height) = (self.host.width(), self.host.height());
        let Some(child) = self.host.child().filter(|_| self.host.is_mapped() && width > 0 && height > 0) else { return };
        let (least_width, ..) = child.measure(gtk4::Orientation::Horizontal, -1);
        let width = width.max(least_width);
        let (least_height, ..) = child.measure(gtk4::Orientation::Vertical, width);
        child.allocate(width, height.max(least_height), -1, None);
    }

    fn footer(&self, view: &View) -> gtk4::Box {
        let gap = self.scale().of(8);
        let footer = gtk4::Box::builder().spacing(gap).build();
        for (set, room) in [
            (gtk4::Box::set_margin_start as fn(&gtk4::Box, i32), EDGE),
            (gtk4::Box::set_margin_end, EDGE),
            (gtk4::Box::set_margin_top, 16),
            (gtk4::Box::set_margin_bottom, 20),
        ] {
            set(&footer, self.scale().of(room));
        }
        if let Some((page, all)) = view.dots {
            for i in 0..all {
                let dot = gtk4::DrawingArea::builder().width_request(gap).height_request(gap).valign(gtk4::Align::Center).build();
                dot.set_opacity(if i == page { 1.0 } else { 0.35 });
                dot.set_draw_func(|dot, to, width, height| {
                    let ink = dot.style_context().color();
                    to.set_source_rgba(ink.red().into(), ink.green().into(), ink.blue().into(), ink.alpha().into());
                    let (x, y) = (f64::from(width) / 2.0, f64::from(height) / 2.0);
                    to.arc(x, y, x.min(y), 0.0, std::f64::consts::TAU);
                    // What cannot be drawn is left out.
                    let _ = to.fill();
                });
                footer.append(&dot);
            }
        }
        let note = label(&view.note, &["dim-label", "caption"]);
        note.set_hexpand(true);
        footer.append(&note);
        self.note.replace(Some(note));
        let mut made = Vec::new();
        for button in &view.buttons {
            let one = self.press_button(button);
            one.set_width_request(self.scale().of(96));
            footer.append(&one);
            made.push(one);
        }
        self.buttons.replace(made);
        footer
    }

    fn press_button(&self, press: &Press) -> gtk4::Button {
        let button = gtk4::Button::new();
        if press.is_main {
            button.add_css_class("suggested-action");
        }
        self.when_pressed(&button, press.id);
        show_button(&button, press);
        button
    }

    fn when_pressed(&self, button: &gtk4::Button, id: &'static str) {
        let window = self.start.id;
        button.connect_clicked(move |_| with(window, |window| window.tell(id, Event::Pressed)));
    }

    /// Only what is different.
    fn fill(&self) {
        let view = self.start.panel.view();
        let is_other = {
            let old = self.shown.borrow();
            view.page != old.page || parts(&view).len() != parts(&old).len() || view.buttons.len() != old.buttons.len()
        };
        if is_other {
            self.build(view);
            return self.focus_first();
        }
        let old = self.shown.replace(view.clone());
        let hearing = self.hearing.borrow().as_ref().map(|(id, _)| *id);
        self.filled(|| {
            for ((part, was), made) in parts(&view).into_iter().zip(parts(&old)).zip(&*self.made.borrow()) {
                if part != was {
                    self.show_part(hearing, part, made);
                }
            }
            for ((button, was), made) in view.buttons.iter().zip(&old.buttons).zip(&*self.buttons.borrow()) {
                if button != was {
                    show_button(made, button);
                }
            }
        });
        if let Some(note) = &*self.note.borrow() {
            note.set_text(&view.note);
        }
        self.show_picture();
    }

    /// Comes back when something moves or counts by itself.
    fn tick(&self) {
        let this = self.ticks.get().wrapping_add(1);
        self.ticks.set(this);
        let Some(seconds) = self.start.panel.changes_in(self.opened.elapsed().as_secs_f64()) else { return };
        let id = self.start.id;
        glib::timeout_add_local_once(Duration::from_secs_f64(seconds.max(0.01)), move || {
            with(id, |window| {
                if window.ticks.get() == this {
                    window.fill();
                    window.tick();
                }
            });
        });
    }

    fn focus_first(&self) {
        let made = self.made.borrow();
        let field = made.iter().find_map(|made| match made {
            Made::Field { text, .. } => Some(text.clone().upcast::<gtk4::Widget>()),
            Made::Short(entry) => Some(entry.clone().upcast()),
            _ => None,
        });
        let main = || {
            let view = self.shown.borrow();
            let main = view.buttons.iter().position(|button| button.is_main)?;
            self.buttons.borrow().get(main).map(|button| button.clone().upcast())
        };
        let first = field.or_else(main);
        drop(made);
        if let Some(first) = first {
            first.grab_focus();
        }
    }

    fn show_picture(&self) {
        let made = self.made.borrow();
        let Some(place) = made.iter().find_map(|made| if let Made::Picture(place) = made { Some(place) } else { None }) else { return };
        let width = self.scale().of(self.shown.borrow().width - 2 * EDGE);
        let Some(picture) = self.start.panel.picture(width * self.window.scale_factor(), self.opened.elapsed().as_secs_f64()) else { return };
        if picture.width > 0 {
            place.set_size_request(width, (width * picture.height + picture.width / 2) / picture.width);
        }
        place.set_paintable(Some(&texture(&picture)));
    }

    fn make(&self, part: &Part, in_middle: bool, all: &mut Vec<Made>) -> gtk4::Widget {
        let scale = self.scale();
        let place = all.len();
        // The parts inside of this one come after it.
        all.push(Made::Still);
        let room = |widget: &gtk4::Widget, above: i32, below: i32| {
            widget.set_margin_top(scale.of(above));
            widget.set_margin_bottom(scale.of(below));
        };
        let text = |label: gtk4::Label, above: i32, below: i32, hides: bool| {
            if in_middle {
                label.set_xalign(0.5);
                label.set_justify(gtk4::Justification::Center);
            }
            room(label.upcast_ref(), above, below);
            (label.clone().upcast::<gtk4::Widget>(), Made::Text(label, hides))
        };
        let (widget, made) = match part {
            Part::Logo => {
                let logo = logo(scale.of(56));
                logo.set_halign(if in_middle { gtk4::Align::Center } else { gtk4::Align::Start });
                room(logo.upcast_ref(), 0, 12);
                (logo.upcast(), Made::Still)
            }
            Part::Heading(_) => text(heading("", "title-1"), 0, 0, false),
            Part::Title(_) => {
                let title = heading("", "title-2");
                let line = gtk4::Box::builder().spacing(scale.of(12)).build();
                line.append(&logo(scale.of(36)));
                line.append(&title);
                room(line.upcast_ref(), 0, 16);
                (line.upcast(), Made::Text(title, false))
            }
            Part::Quiet(_) => text(label("", &["dim-label"]), if in_middle { 12 } else { 4 }, if in_middle { 8 } else { 20 }, false),
            Part::Text(_) => text(label("", &[]), 0, 8, false),
            Part::Small(_) => text(label("", &["dim-label", "caption"]), 4, 8, true),
            Part::Row { id, title, control, .. } if title.is_empty() => {
                let (control, made) = self.control(id, "", control);
                control.set_halign(gtk4::Align::Center);
                room(&control, 8, 0);
                (control, Made::Row(label("", &[]), made))
            }
            Part::Row { id, icon, title, control, .. } => {
                let (control, made) = self.control(id, title, control);
                let line = gtk4::Box::builder().spacing(scale.of(12)).build();
                for set in [gtk4::Box::set_margin_start, gtk4::Box::set_margin_end, gtk4::Box::set_margin_top, gtk4::Box::set_margin_bottom] {
                    set(&line, scale.of(12));
                }
                if let Some(icon) = icon {
                    line.append(&own_icon(icon, scale.of(20)));
                }
                let words = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).valign(gtk4::Align::Center).hexpand(true).build();
                let help = label("", &["dim-label", "caption"]);
                words.append(&label(title, &[]));
                words.append(&help);
                line.append(&words);
                line.append(&control);
                let card = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                card.add_css_class("card");
                card.append(&line);
                room(card.upcast_ref(), 0, 6);
                (card.upcast(), Made::Row(help, made))
            }
            // Two in each line, all as wide as they can be.
            Part::Line(items) => {
                let grid = gtk4::Grid::builder()
                    .column_spacing(scale.of(8))
                    .row_spacing(scale.of(8))
                    .column_homogeneous(true)
                    .build();
                let mut made = Vec::new();
                for (i, item) in items.iter().enumerate() {
                    let (control, one) = self.control(item.id, &item.name, &item.control);
                    control.set_hexpand(true);
                    grid.attach(&control, (i % 2) as i32, (i / 2) as i32, 1, 1);
                    made.push(one);
                }
                room(grid.upcast_ref(), 12, 12);
                (grid.upcast(), Made::Line(made))
            }
            Part::Field(field) => self.field(field),
            Part::Presets(buttons) => {
                let line = gtk4::Box::builder().spacing(scale.of(8)).build();
                let made: Vec<_> = buttons.iter().map(|button| self.press_button(button)).collect();
                for button in &made {
                    line.append(button);
                }
                room(line.upcast_ref(), 0, 8);
                (line.upcast(), Made::Presets(made))
            }
            Part::Short { id, name, after, most, .. } => {
                let entry = gtk4::Entry::builder().max_length(*most as i32).width_request(scale.of(96)).build();
                describe(&entry, name, "");
                let (window, id) = (self.start.id, *id);
                entry.connect_changed(move |entry| {
                    let text = entry.text();
                    with(window, |window| window.tell(id, Event::Typed(text.into())));
                });
                // The field takes Enter for itself, so the window does not get it.
                entry.connect_activate(move |_| {
                    with(window, |window| {
                        window.press_main();
                    });
                });
                let line = gtk4::Box::builder().spacing(scale.of(8)).build();
                line.append(&entry);
                let after = label(after, &[]);
                after.set_wrap(false);
                line.append(&after);
                room(line.upcast_ref(), 0, 8);
                (line.upcast(), Made::Short(entry))
            }
            Part::Middle(inner) => {
                let middle = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).build();
                for part in inner {
                    middle.append(&self.make(part, true, all));
                }
                (middle.upcast(), Made::Still)
            }
            Part::Notes(notes, most) => (self.notes(notes, *most), Made::Still),
            Part::Link { id, .. } => {
                let button = gtk4::Button::builder().halign(if in_middle { gtk4::Align::Center } else { gtk4::Align::Start }).build();
                button.add_css_class("link");
                self.when_pressed(&button, id);
                room(button.upcast_ref(), 8, 0);
                (button.clone().upcast(), Made::Link(button))
            }
            Part::Picture(says) => {
                let picture = gtk4::Picture::builder().can_shrink(true).halign(gtk4::Align::Center).build();
                picture.add_css_class("oddsnap-corner");
                picture.set_overflow(gtk4::Overflow::Hidden);
                describe(&picture, says, "");
                room(picture.upcast_ref(), 0, 12);
                (picture.clone().upcast(), Made::Picture(picture))
            }
            Part::Step { id, number, title, text, .. } => {
                let badge = gtk4::Label::builder().label(number.to_string()).valign(gtk4::Align::Center).build();
                badge.add_css_class("oddsnap-number");
                let words = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                words.append(&label(title, &[]));
                words.append(&label(text, &["dim-label", "caption"]));
                let line = gtk4::Box::builder().spacing(scale.of(12)).build();
                line.append(&badge);
                line.append(&words);
                let button = gtk4::Button::builder().child(&line).build();
                button.add_css_class("flat");
                button.add_css_class("oddsnap-step");
                describe(&button, &format!("{number}. {title}"), text);
                self.when_pressed(&button, id);
                room(button.upcast_ref(), 0, 2);
                (button.clone().upcast(), Made::Step(button))
            }
        };
        all[place] = made;
        widget
    }

    fn field(&self, field: &Field) -> (gtk4::Widget, Made) {
        let scale = self.scale();
        let text = gtk4::TextView::builder()
            .accepts_tab(false)
            .editable(!field.is_read_only)
            .wrap_mode(gtk4::WrapMode::WordChar)
            .left_margin(8)
            .right_margin(8)
            .top_margin(8)
            .bottom_margin(8)
            .build();
        describe(&text, &field.name, "");
        if !field.is_read_only {
            let (window, id) = (self.start.id, field.id);
            let view = text.downgrade();
            text.buffer().connect_changed(move |_| {
                let Some(view) = view.upgrade() else { return };
                with(window, |window| window.tell(id, Event::Typed(text_in(&view))));
            });
        }
        let scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .propagate_natural_height(true)
            .min_content_height(scale.of(field.least))
            .vexpand(field.grows)
            .child(&text)
            .build();
        if field.most > 0 {
            scroll.set_max_content_height(scale.of(field.most.max(field.least)));
        }
        scroll.add_css_class("oddsnap-text");
        let status = label("", &["dim-label", "caption"]);
        status.set_halign(gtk4::Align::Center);
        status.set_valign(gtk4::Align::Center);
        status.set_can_target(false);
        let busy = gtk4::Spinner::builder().halign(gtk4::Align::End).valign(gtk4::Align::End).visible(false).build();
        busy.set_margin_end(scale.of(12));
        busy.set_margin_bottom(scale.of(12));
        let over = gtk4::Overlay::builder().child(&scroll).vexpand(field.grows).build();
        over.add_overlay(&status);
        over.add_overlay(&busy);
        (over.upcast(), Made::Field { text, status, busy })
    }

    /// They are only there in English, so they are read from left to right.
    fn notes(&self, notes: &[Note], most: i32) -> gtk4::Widget {
        let lines = gtk4::Box::new(gtk4::Orientation::Vertical, self.scale().of(8));
        lines.set_margin_end(self.scale().of(12));
        for note in notes {
            let one = if note.is_heading { heading(&note.text, "heading") } else { label("", &[]) };
            one.set_direction(gtk4::TextDirection::Ltr);
            if !note.is_heading {
                let (words, name) = (glib::markup_escape_text(&note.text), glib::markup_escape_text(&note.label));
                one.set_markup(&if name.is_empty() { format!("\u{2022} {words}") } else { format!("\u{2022} <b>{name}</b> {words}") });
            }
            lines.append(&one);
        }
        let scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(self.scale().of(most))
            .child(&lines)
            .build();
        scroll.set_direction(gtk4::TextDirection::Ltr);
        scroll.upcast()
    }

    fn control(&self, id: &'static str, name: &str, control: &Control) -> (gtk4::Widget, MadeControl) {
        let window = self.start.id;
        let middle = gtk4::Align::Center;
        match control {
            Control::Switch(_) => {
                let switch = gtk4::Switch::builder().valign(middle).build();
                describe(&switch, name, "");
                switch.connect_active_notify(move |switch| {
                    let on = switch.is_active();
                    with(window, |window| window.tell(id, Event::Switched(on)));
                });
                (switch.clone().upcast(), MadeControl::Switch(switch))
            }
            Control::Choice { items, .. } => {
                let list = gtk4::DropDown::from_strings(&items.iter().map(String::as_str).collect::<Vec<_>>());
                list.set_valign(middle);
                list.set_width_request(self.scale().of(160));
                begin_at_chosen(&list);
                describe(&list, name, "");
                list.connect_selected_notify(move |list| {
                    let chosen = list.selected();
                    if chosen != gtk4::INVALID_LIST_POSITION {
                        with(window, |window| window.tell(id, Event::Chosen(chosen as usize)));
                    }
                });
                (list.clone().upcast(), MadeControl::Choice(list))
            }
            Control::Languages { items, codes, none, .. } => {
                let all = items.iter().zip(codes).map(|(item, code)| (item.clone(), (*code).to_owned())).collect();
                let list = LongList::new(all, name, none, self.scale());
                list.button.set_width_request(self.scale().of(160));
                describe(&list.button, name, "");
                let chosen = list.place();
                list.when_chosen(move || with(window, |window| window.tell(id, Event::Chosen(chosen.get()))));
                (list.button.clone().upcast(), MadeControl::Languages(list))
            }
            Control::Button { is_main, .. } => {
                let button = gtk4::Button::builder().valign(middle).width_request(self.scale().of(96)).build();
                if *is_main {
                    button.add_css_class("suggested-action");
                }
                self.when_pressed(&button, id);
                (button.clone().upcast(), MadeControl::Button(button))
            }
            Control::Shortcut(_) => {
                let button = gtk4::Button::builder().label("").valign(middle).width_request(self.scale().of(160)).build();
                button.set_direction(gtk4::TextDirection::Ltr);
                describe(&button, name, "");
                button.connect_clicked(move |button| {
                    with(window, |window| {
                        window.stop_hearing();
                        relabel(button, &window.press_keys.borrow());
                        window.hearing.replace(Some((id, button.clone())));
                        keys::listens(true);
                    });
                });
                keys::listen(&button, move |what| {
                    let mut is_mine = false;
                    with(window, |window| is_mine = window.heard(what));
                    is_mine
                });
                keys::when_gone(&button, move |button| {
                    with(window, |window| {
                        // Another one can wait for keys by now.
                        if window.hearing.borrow().as_ref().is_some_and(|(_, other)| other == button) {
                            window.stop_hearing();
                        }
                    });
                });
                (button.clone().upcast(), MadeControl::Shortcut(button))
            }
        }
    }

    fn show_part(&self, hearing: Option<&str>, part: &Part, made: &Made) {
        match (part, made) {
            (Part::Heading(text) | Part::Title(text) | Part::Quiet(text) | Part::Text(text) | Part::Small(text), Made::Text(label, hides)) => {
                label.set_text(text);
                label.set_visible(!hides || !text.is_empty());
            }
            (Part::Row { id, help, control, .. }, Made::Row(label, made)) => {
                label.set_text(help);
                label.set_visible(!help.is_empty());
                show_control(hearing == Some(*id), control, made);
            }
            (Part::Line(items), Made::Line(all)) => {
                for (item, made) in items.iter().zip(all) {
                    show_control(hearing == Some(item.id), &item.control, made);
                    made.whole().set_sensitive(item.is_enabled);
                }
            }
            (Part::Field(field), Made::Field { text, status, busy }) => {
                let new = field.text.replace("\r\n", "\n");
                // Not while someone writes: then it already has the text, and the cursor would jump.
                if text_in(text) != new {
                    text.buffer().set_text(&new);
                }
                status.set_text(&field.status);
                status.set_visible(!field.status.is_empty());
                busy.set_visible(field.is_busy);
                busy.set_spinning(field.is_busy);
            }
            (Part::Presets(all), Made::Presets(made)) => {
                for (button, made) in all.iter().zip(made) {
                    show_button(made, button);
                }
            }
            (Part::Short { text, is_enabled, .. }, Made::Short(entry)) => {
                if entry.text() != *text {
                    let place = entry.position();
                    entry.set_text(text);
                    if is_in(entry) {
                        entry.set_position(place);
                    }
                }
                entry.set_sensitive(*is_enabled);
            }
            (Part::Link { label, .. }, Made::Link(button)) => button.set_label(label),
            (Part::Step { is_marked, .. }, Made::Step(button)) => {
                if *is_marked {
                    button.add_css_class("oddsnap-marked");
                } else {
                    button.remove_css_class("oddsnap-marked");
                }
            }
            _ => {}
        }
    }

    fn stop_hearing(&self) {
        let Some((id, button)) = self.hearing.take() else { return };
        keys::listens(false);
        let view = self.shown.borrow();
        let shown = parts(&view).into_iter().find_map(|part| match part {
            Part::Row { id: other, control: Control::Shortcut(keys), .. } if *other == id => Some(keys),
            Part::Line(items) => items.iter().find_map(|item| match &item.control {
                Control::Shortcut(keys) if item.id == id => Some(keys),
                _ => None,
            }),
            _ => None,
        });
        if let Some(keys) = shown {
            relabel(&button, keys);
        }
    }

    /// False when nobody waits for a key.
    fn heard(&self, what: Heard) -> bool {
        let Some(id) = self.hearing.borrow().as_ref().map(|(id, _)| *id) else { return false };
        if matches!(what, Heard::Waits) {
            return true;
        }
        self.stop_hearing();
        match what {
            Heard::Leaves => return false,
            Heard::Keys(modifiers, key) => self.tell(id, Event::Keys(modifiers, key)),
            Heard::Waits | Heard::Cancels => {}
        }
        true
    }
}

impl MadeControl {
    fn whole(&self) -> &gtk4::Widget {
        match self {
            Self::Switch(one) => one.upcast_ref(),
            Self::Choice(one) => one.upcast_ref(),
            Self::Languages(one) => one.button.upcast_ref(),
            Self::Button(one) | Self::Shortcut(one) => one.upcast_ref(),
        }
    }
}

/// All parts in their order, also those inside of others.
fn parts(view: &View) -> Vec<&Part> {
    fn add<'a>(all: &'a [Part], into: &mut Vec<&'a Part>) {
        for part in all {
            into.push(part);
            if let Part::Middle(inner) = part {
                add(inner, into);
            }
        }
    }
    let mut into = Vec::new();
    add(&view.body, &mut into);
    into
}

fn show_button(button: &gtk4::Button, press: &Press) {
    button.set_label(&press.label);
    button.set_sensitive(!press.is_off);
    button.set_visible(!press.is_hidden);
}

fn show_control(is_hearing: bool, control: &Control, made: &MadeControl) {
    match (control, made) {
        (Control::Switch(on), MadeControl::Switch(switch)) => turn(switch, *on),
        (Control::Choice { chosen, .. }, MadeControl::Choice(list)) => list.set_selected(*chosen as u32),
        (Control::Languages { chosen, .. }, MadeControl::Languages(list)) => list.choose(*chosen),
        (Control::Button { label, .. }, MadeControl::Button(button)) => button.set_label(label),
        (Control::Shortcut(keys), MadeControl::Shortcut(button)) if !is_hearing => {
            relabel(button, keys);
            button.update_property(&[gtk4::accessible::Property::Description(keys)]);
        }
        _ => {}
    }
}
