//! The window itself, its menu and its pages. There is one at a time, on the thread that opened it.

use crate::history::{is_there, Gallery};
use crate::look::{describe, glyph, icon, is_in, label, logo, quoted, relabel, soon, start as start_gtk, tip, to_middle, turn, Result, Scale};
use crate::page::{is_button, list_of, put_tag, take_tag, text_in, At, Built, Made, Says, Writer};
use crate::{dialogs, glyphs, keys, sizes, x11};
use gtk4::prelude::*;
use gtk4::{gdk, glib};
use libadwaita as adw;
use libadwaita::prelude::*;
use oddsnap_core::key_names::{self, HERE};
use oddsnap_core::preview_buttons::Button;
use oddsnap_languages::Texts;
use oddsnap_pages::{name_example, pages, search, words, App, Choice, Control, Here, Hit, Kind, Page, Row, Saving, Setting, Value, Values, NOTHING_FOUND};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

/// The sizes of the C# window.
const SIZE: (i32, i32) = (800, 640);
const SMALLEST: (i32, i32) = (500, 440);
const MENU: i32 = 220;

/// Text is saved a moment after someone wrote it.
const TEXT_RESTS: Duration = Duration::from_millis(450);
const SLIDER_RESTS: Duration = Duration::from_millis(250);
const WAVE_FRAME: Duration = Duration::from_millis(15);

pub struct Start {
    pub app: Rc<dyn App>,
    pub values: Rc<RefCell<Values>>,
    /// The English title of the page to open with.
    pub page: Option<&'static str>,
    pub version: String,
    /// `None` follows the system.
    pub dark: Option<bool>,
}

/// What is around the pages.
struct Shell {
    /// The menu and the page side by side, or one of them in a narrow window.
    both: adw::Leaflet,
    /// The half with the page. The last child of `both` is not always this one: that has parts of its own.
    right: gtk4::Box,
    menu: gtk4::ListBox,
    search: gtk4::SearchEntry,
    found: gtk4::ListBox,
    /// The menu, or what was found.
    left: gtk4::Stack,
    title: adw::WindowTitle,
    /// What could not be saved, above the page.
    problem: gtk4::Label,
    host: adw::Bin,
}

pub struct Window {
    pub start: Start,
    pub window: adw::Window,
    shell: RefCell<Option<Rc<Shell>>>,
    pub built: RefCell<HashMap<usize, Rc<Built>>>,
    /// Choices that only the system knows. They are asked for once, with the page.
    more: RefCell<HashMap<(usize, At), Vec<Choice>>>,
    pub lists: RefCell<HashMap<crate::page::At, Rc<crate::lists::Shown>>>,
    pub page: Cell<usize>,
    language: Cell<&'static str>,
    scale: Cell<Scale>,
    /// We change controls, not the user.
    filling: Cell<bool>,
    /// What is on the page that is open. What is hidden has nothing in it, and that is not a value.
    filled_ones: RefCell<HashSet<At>>,
    pub hearing: RefCell<Option<keys::Hearing>>,
    /// The button of a preview that the next click gives a place.
    pub picked: Cell<Option<Button>>,
    /// How high a tool is on the page while it is dragged.
    pub dragged_at: Cell<Option<f64>>,
    found: RefCell<Vec<(usize, Hit)>>,
    /// Only the last timer after someone wrote counts.
    writes: Cell<u32>,
    slides: Cell<u32>,
    /// How often the window got another width.
    widths: Cell<u32>,
    /// The slider that moved and is not saved yet.
    slid: Cell<Option<(usize, At, &'static Control)>>,
    /// The bars of the sound: how high each is, and how much of it was heard.
    wave: RefCell<Vec<(f64, f64)>>,
    wave_waits: Cell<bool>,
    /// Some logos are other pictures in the dark.
    follows_theme: RefCell<Option<glib::SignalHandlerId>>,
    pub history: RefCell<Option<Rc<Gallery>>>,
}

thread_local! {
    static OPEN: RefCell<Option<Rc<Window>>> = const { RefCell::new(None) };
}

fn current() -> Option<Rc<Window>> {
    OPEN.with_borrow(Clone::clone)
}

/// For what the controls call: they never keep the window alive.
pub fn with(run: impl FnOnce(&Window)) {
    if let Some(window) = current() {
        run(&window);
    }
}

/// Shows it, or brings the one that is open to the front.
pub fn open(start: Start) -> Result<()> {
    if let Some(window) = current() {
        if let Some(page) = start.page {
            window.go_to_page(page);
        }
        window.window.present();
        return Ok(());
    }
    start_gtk(start.dark, start.app.texts().language.right_to_left)?;
    let page = start.page.and_then(|title| pages().iter().position(|p| p.title == title)).unwrap_or(0);
    let scale = scale_of(&start.values.borrow());
    let window = adw::Window::builder().default_width(scale.of(SIZE.0)).default_height(scale.of(SIZE.1)).build();
    window.set_icon_name(Some("oddsnap"));
    window.connect_close_request(|_| {
        if let Some(window) = current() {
            window.stop_hearing();
            window.keep_texts();
            if let Some(follows) = window.follows_theme.take() {
                adw::StyleManager::default().disconnect(follows);
            }
            OPEN.set(None);
            window.start.app.opened(None);
        }
        glib::Propagation::Proceed
    });
    let made = Rc::new(Window {
        start,
        window: window.clone(),
        shell: RefCell::new(None),
        built: RefCell::default(),
        more: RefCell::default(),
        lists: RefCell::default(),
        page: Cell::new(0),
        language: Cell::new(""),
        scale: Cell::new(scale),
        filling: Cell::new(false),
        filled_ones: RefCell::default(),
        hearing: RefCell::new(None),
        picked: Cell::new(None),
        dragged_at: Cell::new(None),
        found: RefCell::default(),
        writes: Cell::new(0),
        slides: Cell::new(0),
        widths: Cell::new(0),
        slid: Cell::new(None),
        wave: RefCell::default(),
        wave_waits: Cell::new(false),
        follows_theme: RefCell::new(None),
        history: RefCell::new(None),
    });
    OPEN.set(Some(made.clone()));
    made.fill(page);
    let follows = adw::StyleManager::default().connect_dark_notify(|_| with(|window| window.fill_later(window.scale())));
    made.follows_theme.replace(Some(follows));
    window.connect_default_width_notify(|_| with(Window::measure_soon));
    window.connect_maximized_notify(|_| with(Window::measure_soon));
    window.connect_map(|window| {
        x11::when_managed(window.upcast_ref(), x11::to_middle);
    });
    window.present();
    Ok(())
}

pub fn close() {
    with(|window| window.window.close());
}

/// `None` while it is not open. 0 when it is, but the system has no number for it.
pub fn handle() -> Option<u64> {
    current().map(|window| x11::number(&window.window))
}

/// Something is different: what is shown is asked for again.
pub fn refresh() {
    with(Window::refresh);
}

fn scale_of(values: &Values) -> Scale {
    Scale::new(values.number("UiScale"))
}

impl Window {
    pub fn texts(&self) -> Rc<Texts> {
        self.start.app.texts()
    }

    pub fn values(&self) -> std::cell::Ref<'_, Values> {
        self.start.values.borrow()
    }

    pub fn scale(&self) -> Scale {
        self.scale.get()
    }

    /// We change controls meanwhile, not the user.
    pub fn filled(&self, change: impl FnOnce()) {
        let before = self.filling.replace(true);
        change();
        self.filling.set(before);
    }

    pub fn is_filling(&self) -> bool {
        self.filling.get()
    }

    pub fn ask(&self, questions: Vec<[String; 4]>, danger: bool, then: impl FnOnce(&Window) + 'static) {
        dialogs::ask(self.window.upcast_ref(), questions, danger, move || with(then));
    }

    /// After another width a row can keep the room that its words had on one line, and then its switch is outside of the
    /// window. GTK remembers how wide words are for a height, also when they are on more lines now.
    fn measure_soon(&self) {
        fn each(part: &gtk4::Widget) {
            if part.downcast_ref::<gtk4::Label>().is_some_and(|label| label.wraps()) {
                part.queue_resize();
            }
            let mut inside = part.first_child();
            while let Some(one) = inside {
                each(&one);
                inside = one.next_sibling();
            }
        }
        let now = self.widths.get() + 1;
        self.widths.set(now);
        // Once, when the user is done with the edge.
        glib::timeout_add_local_once(Duration::from_millis(120), move || {
            with(|window| {
                if window.widths.get() == now {
                    each(window.shell().host.upcast_ref());
                }
            });
        });
    }

    /// Everything, in the language and the size that are set now.
    fn fill(&self, page: usize) {
        let texts = self.texts();
        let scale = scale_of(&self.values());
        self.language.set(texts.language.code);
        self.scale.set(scale);
        let way = if texts.language.right_to_left { gtk4::TextDirection::Rtl } else { gtk4::TextDirection::Ltr };
        gtk4::Widget::set_default_direction(way);
        scale.put_on(&self.window);
        self.window.set_size_request(scale.of(SMALLEST.0), scale.of(SMALLEST.1));
        self.window.set_title(Some(&texts.translate(words::WINDOW)));

        self.stop_hearing();
        self.history.replace(None);
        self.lists.borrow_mut().clear();
        self.more.borrow_mut().clear();
        self.built.borrow_mut().clear();
        let shell = Rc::new(self.make_shell(&texts, scale));
        self.window.set_content(Some(&shell.both));
        self.shell.replace(Some(shell.clone()));
        shell.menu.select_row(shell.menu.row_at_index(page as i32).as_ref());
    }

    fn make_shell(&self, texts: &Texts, scale: Scale) -> Shell {
        let menu = gtk4::ListBox::builder().selection_mode(gtk4::SelectionMode::Browse).build();
        menu.add_css_class("navigation-sidebar");
        for page in pages() {
            let line = gtk4::Box::new(gtk4::Orientation::Horizontal, scale.of(12));
            line.append(&icon(page.icon, scale.of(16)));
            // GTK before 4.8 makes a text that can wrap as narrow as the height of its line allows.
            let title = label(&texts.translate(page.title), &[]);
            title.set_wrap(false);
            title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            title.set_hexpand(true);
            line.append(&title);
            menu.append(&line);
        }
        menu.set_header_func(|row, _| {
            let has_line = pages().get(row.index() as usize).is_some_and(|page| page.line_before);
            row.set_header(has_line.then(|| gtk4::Separator::new(gtk4::Orientation::Horizontal)).as_ref());
        });
        menu.connect_row_selected(|_, row| {
            if let Some(row) = row {
                let page = row.index() as usize;
                with(|window| window.show_page(page));
            }
        });
        // Tab leaves the menu at once. GTK goes through its rows, and each would open its page.
        let leaves = gtk4::EventControllerKey::new();
        leaves.set_propagation_phase(gtk4::PropagationPhase::Capture);
        leaves.connect_key_pressed(|_, key, _, state| {
            let is_back = key == gdk::Key::ISO_Left_Tab || state.contains(gdk::ModifierType::SHIFT_MASK);
            if !matches!(key, gdk::Key::Tab | gdk::Key::KP_Tab | gdk::Key::ISO_Left_Tab) || state.contains(gdk::ModifierType::CONTROL_MASK) {
                return glib::Propagation::Proceed;
            }
            let mut has_left = false;
            with(|window| {
                let shell = window.shell();
                let is_alone = shell.both.is_folded();
                has_left = !is_back && !is_alone && shell.right().child_focus(gtk4::DirectionType::TabForward) || shell.search.grab_focus();
            });
            if has_left { glib::Propagation::Stop } else { glib::Propagation::Proceed }
        });
        menu.add_controller(leaves);
        // In a narrow window the one that is selected already has to open too.
        menu.connect_row_activated(|_, _| {
            with(|window| window.shell().both.set_visible_child(&window.shell().right()));
        });

        let search = gtk4::SearchEntry::builder().placeholder_text(texts.translate(words::FIND)).build();
        describe(&search, &texts.translate(words::SEARCH), "");
        for set in [gtk4::SearchEntry::set_margin_start, gtk4::SearchEntry::set_margin_end, gtk4::SearchEntry::set_margin_bottom] {
            set(&search, scale.of(8));
        }
        search.connect_search_changed(|_| with(Window::look_for));
        search.connect_activate(|_| with(|window| window.go_to_found(0)));
        search.connect_stop_search(|search| search.set_text(""));
        let down = gtk4::EventControllerKey::new();
        down.connect_key_pressed(|_, key, _, _| {
            if key != gdk::Key::Down {
                return glib::Propagation::Proceed;
            }
            with(|window| {
                let shell = window.shell();
                let list = &shell.found;
                if let Some(row) = list.row_at_index(0) {
                    // Escape closed it.
                    shell.left.set_visible_child_name("found");
                    list.select_row(Some(&row));
                    row.grab_focus();
                }
            });
            glib::Propagation::Stop
        });
        search.add_controller(down);

        let found = gtk4::ListBox::builder().selection_mode(gtk4::SelectionMode::Browse).build();
        found.add_css_class("navigation-sidebar");
        found.set_placeholder(Some(&label(&texts.translate(NOTHING_FOUND), &["dim-label"])));
        found.connect_row_activated(|_, row| {
            let n = row.index() as usize;
            with(|window| window.go_to_found(n));
        });
        let leaves = gtk4::EventControllerKey::new();
        leaves.connect_key_pressed(|_, key, _, _| {
            if key != gdk::Key::Escape {
                return glib::Propagation::Proceed;
            }
            // What was typed stays.
            with(|window| {
                let shell = window.shell();
                shell.left.set_visible_child_name("menu");
                shell.search.grab_focus();
                shell.search.set_position(-1);
            });
            glib::Propagation::Stop
        });
        found.add_controller(leaves);
        let left = gtk4::Stack::new();
        for (name, list) in [("menu", &menu), ("found", &found)] {
            let scroll = gtk4::ScrolledWindow::builder().hscrollbar_policy(gtk4::PolicyType::Never).vexpand(true).child(list).build();
            left.add_named(&scroll, Some(name));
        }

        let about = gtk4::Box::builder().spacing(scale.of(12)).build();
        for set in [gtk4::Box::set_margin_start, gtk4::Box::set_margin_end, gtk4::Box::set_margin_top, gtk4::Box::set_margin_bottom] {
            set(&about, scale.of(14));
        }
        about.append(&logo(scale.of(28)));
        let names = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        names.append(&label("OddSnap", &["heading"]));
        names.append(&label(&self.start.version, &["dim-label", "caption"]));
        about.append(&names);

        let menu_bar = adw::HeaderBar::builder().show_end_title_buttons(false).build();
        menu_bar.set_title_widget(Some(&adw::WindowTitle::new(&texts.translate(words::SETTINGS), "")));
        let side = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).width_request(scale.of(MENU)).build();
        side.append(&menu_bar);
        side.append(&search);
        side.append(&left);
        side.append(&about);

        let title = adw::WindowTitle::new("", "");
        let page_bar = adw::HeaderBar::builder().show_start_title_buttons(false).title_widget(&title).build();
        let back = gtk4::Button::builder().icon_name("go-previous-symbolic").visible(false).build();
        tip(&back, &texts.translate(words::OPEN_MENU));
        describe(&back, &texts.translate(words::OPEN_MENU), "");
        back.connect_clicked(|_| {
            with(|window| {
                let menu = window.shell().menu.clone();
                window.open_menu(menu.selected_row().map_or_else(|| menu.clone().upcast(), |row| row.upcast()));
            });
        });
        page_bar.pack_start(&back);
        let find = gtk4::Button::builder().child(&glyph(glyphs::SEARCH, scale.of(16))).visible(false).build();
        tip(&find, &texts.translate(words::SEARCH));
        describe(&find, &texts.translate(words::SEARCH), "");
        find.connect_clicked(|_| {
            with(|window| window.open_menu(window.shell().search.clone().upcast()));
        });
        page_bar.pack_start(&find);
        let host = adw::Bin::builder().vexpand(true).build();
        // With less room than this beside the menu, the menu goes behind the page.
        let right = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).hexpand(true).width_request(scale.of(480)).build();
        right.append(&page_bar);
        let problem = gtk4::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .visible(false)
            .margin_start(scale.of(24))
            .margin_end(scale.of(24))
            .margin_bottom(scale.of(8))
            .accessible_role(gtk4::AccessibleRole::Alert)
            .build();
        problem.add_css_class("error");
        right.append(&problem);
        right.append(&host);

        // Someone who goes on in the page is done with searching.
        let beside = gtk4::GestureClick::builder().button(0).propagation_phase(gtk4::PropagationPhase::Capture).build();
        beside.connect_pressed(|_, _, _, _| {
            with(|window| {
                let shell = window.shell();
                if !shell.search.text().is_empty() {
                    shell.search.set_text("");
                }
            });
        });
        right.add_controller(beside);

        let both = adw::Leaflet::builder().can_navigate_back(true).build();
        both.append(&side);
        both.append(&gtk4::Separator::new(gtk4::Orientation::Vertical)).set_navigatable(false);
        both.append(&right);
        both.set_visible_child(&right);
        // Each half has its own buttons for the window while only one of them is there.
        let folded = move |both: &adw::Leaflet| {
            menu_bar.set_show_end_title_buttons(both.is_folded());
            page_bar.set_show_start_title_buttons(both.is_folded());
            back.set_visible(both.is_folded());
            find.set_visible(both.is_folded());
        };
        folded(&both);
        both.connect_folded_notify(folded);
        Shell { both, right, menu, search, found, left, title, problem, host }
    }

    fn shell(&self) -> Rc<Shell> {
        self.shell.borrow().clone().expect("it is made before the window is shown")
    }

    /// The menu of a narrow window. `gets`: what has the keyboard then.
    fn open_menu(&self, gets: gtk4::Widget) {
        let both = self.shell().both.clone();
        both.navigate(adw::NavigationDirection::Back);
        // Nothing gets it before it is shown, which can be later.
        let tries = Cell::new(0);
        both.add_tick_callback(move |_, _| {
            tries.set(tries.get() + 1);
            let is_done = tries.get() > 60 || gets.is_mapped() && gets.grab_focus();
            if is_done { glib::ControlFlow::Break } else { glib::ControlFlow::Continue }
        });
    }

    pub fn go_to_page(&self, title: &str) {
        let index = pages().iter().position(|page| page.title == title).unwrap_or(0);
        let shell = self.shell();
        shell.menu.select_row(shell.menu.row_at_index(index as i32).as_ref());
        shell.both.set_visible_child(&shell.right());
        if let Some(page) = self.page(index) {
            page.whole.vadjustment().set_value(0.0);
        }
    }

    fn show_page(&self, p: usize) {
        self.stop_hearing();
        self.keep_texts();
        self.say_problem("");
        self.picked.set(None);
        self.page.set(p);
        self.start.app.opened(Some(pages()[p].title));
        let built = self.built.borrow().get(&p).cloned();
        let page = built.unwrap_or_else(|| self.build(p));
        let shell = self.shell();
        let gallery = self.history.borrow().clone().filter(|_| is_there(p));
        match gallery {
            Some(gallery) => shell.host.set_child(Some(&gallery.view)),
            None => shell.host.set_child(Some(&page.whole)),
        }
        shell.title.set_title(&self.texts().translate(pages()[p].title));
        self.refresh();
        self.history_shown(p);
    }

    fn build(&self, p: usize) -> Rc<Built> {
        let (texts, app) = (self.texts(), &self.start.app);
        for (at, _, control) in controls(&pages()[p]) {
            if let Kind::Choice { more: Some(more), .. } = control.kind {
                self.more.borrow_mut().insert((p, at), app.more(more));
            }
        }
        let writer = Writer {
            texts: &texts,
            more: &|more| app.more(more),
            scale: self.scale(),
            listen: &|at, control, made| self.listen(p, at, control, made),
            add_tag: &|at, control, button, tag| {
                button.connect_clicked(move |_| with(|window| window.add_tag(p, at, control, tag)));
            },
            open_web: &|address, button| {
                button.connect_clicked(move |_| with(|window| window.start.app.open_web(address)));
            },
        };
        let page = Rc::new(writer.page(&pages()[p]));
        self.built.borrow_mut().insert(p, page.clone());
        crate::lists::scroll_while_dragging(&page.whole);
        if is_there(p) {
            self.start_history(&page.whole);
        }
        page
    }

    pub fn page(&self, p: usize) -> Option<Rc<Built>> {
        self.built.borrow().get(&p).cloned()
    }

    /// Tells us when the user changes or presses it.
    fn listen(&self, p: usize, at: At, control: &'static Control, made: &Made) {
        let changed = move || with(|window| window.keep(p, &[(at, control)]));
        let when_left = |widget: &gtk4::Widget| {
            let focus = gtk4::EventControllerFocus::new();
            focus.connect_leave(move |_| changed());
            widget.add_controller(focus);
        };
        match made {
            Made::Switch(switch) => {
                switch.connect_active_notify(move |_| changed());
            }
            Made::Choice(list) => {
                list.connect_notify_local(Some("selected"), move |_, _| changed());
            }
            Made::LongChoice(list) => list.when_chosen(changed),
            Made::Number(number) => {
                number.connect_value_changed(move |_| changed());
            }
            Made::Slider(_, scale, _) => {
                scale.connect_value_changed(move |_| with(|window| window.moved_slider(p, at, control)));
            }
            Made::Text(text, example) => {
                when_left(text.upcast_ref());
                text.connect_activate(move |_| changed());
                text.connect_changed(|_| with(Self::written));
                if let Some(example) = example {
                    let example = example.downgrade();
                    text.connect_changed(move |text| {
                        let (Some(example), text) = (example.upgrade(), text.text()) else { return };
                        with(|window| example.set_text(&name_example(&text, &window.texts())));
                    });
                    self.take_tags(text);
                }
            }
            Made::Lines(_, text) => {
                when_left(text.upcast_ref());
                text.buffer().connect_changed(|_| with(Self::written));
            }
            Made::Secret(secret) => {
                when_left(secret.upcast_ref());
                secret.connect_activate(move |_| changed());
                secret.connect_changed(|_| with(Self::written));
            }
            Made::Shortcut(_, button, clear) => {
                if let Setting::Shortcut(tool) = control.setting {
                    self.listen_for_shortcut(button, tool);
                    clear.connect_clicked(move |_| with(|window| window.clear_shortcut(tool)));
                }
            }
            Made::PlayButton(button, wave) => {
                button.connect_clicked(move |_| with(|window| window.pressed(control)));
                if let Some(wave) = wave {
                    wave.set_draw_func(|place, to, _, height| with(|window| draw_bars(&window.wave.borrow(), place, to, height.into())));
                }
            }
            Made::Button(button) => {
                button.connect_clicked(move |_| with(|window| window.pressed(control)));
            }
            Made::Row(row) => {
                row.connect_activated(move |_| with(|window| window.pressed(control)));
            }
            Made::Color(button) => {
                button.connect_color_set(move |_| changed());
            }
        }
    }

    /// Someone writes. Not when we filled the field.
    fn written(&self) {
        if self.is_filling() {
            return;
        }
        let this = self.writes.get().wrapping_add(1);
        self.writes.set(this);
        glib::timeout_add_local_once(TEXT_RESTS, move || {
            with(|window| {
                if window.writes.get() == this {
                    window.keep_written(false);
                }
            });
        });
    }

    /// It is saved, and heard, once it rests and not at every step.
    fn moved_slider(&self, p: usize, at: At, control: &'static Control) {
        if self.is_filling() {
            return;
        }
        self.made(p, at, |made| {
            if let (Made::Slider(_, _, says), Kind::Slider { unit, .. }) = (made, &control.kind) {
                if let Some(value) = self.value_in(p, at, control, made) {
                    says.set_text(&format!("{value}{unit}"));
                }
            }
        });
        let this = self.slides.get().wrapping_add(1);
        self.slides.set(this);
        self.slid.set(Some((p, at, control)));
        glib::timeout_add_local_once(SLIDER_RESTS, move || {
            with(|window| {
                if window.slides.get() == this {
                    window.keep_slider();
                }
            });
        });
    }

    fn keep_slider(&self) {
        if let Some((p, at, control)) = self.slid.take() {
            self.keep(p, &[(at, control)]);
        }
    }

    /// Backspace and Delete take a tag as a whole.
    fn take_tags(&self, text: &gtk4::Entry) {
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        keys.connect_key_pressed(|keys, key, _, _| {
            let is_before = key == gdk::Key::BackSpace;
            let entry = keys.widget().and_downcast::<gtk4::Entry>().filter(|_| is_before || key == gdk::Key::Delete);
            if entry.is_some_and(|entry| take_tag(&entry, is_before)) { glib::Propagation::Stop } else { glib::Propagation::Proceed }
        });
        text.add_controller(keys);
    }

    fn made<T>(&self, p: usize, (g, r, c): At, run: impl FnOnce(&Made) -> T) -> Option<T> {
        let page = self.page(p)?;
        page.groups.get(g)?.rows.get(r)?.controls.get(c)?.as_ref().map(run)
    }

    /// Where the cursor is.
    fn add_tag(&self, p: usize, at: At, control: &'static Control, tag: &str) {
        self.made(p, at, |made| {
            if let Made::Text(text, _) = made {
                put_tag(text, tag);
            }
        });
        self.keep(p, &[(at, control)]);
    }

    fn pressed(&self, control: &'static Control) {
        let app = &self.start.app;
        match &control.kind {
            Kind::Link(address) => app.open_web(address),
            Kind::Folder(_) => {
                let old = self.values().read(control.setting);
                dialogs::ask_folder(Some(self.window.upcast_ref()), old.as_str().unwrap_or(""), move |folder| {
                    if let Some(folder) = folder {
                        with(|window| window.change(|values| values.write(control.setting, json!(folder))));
                    }
                });
            }
            Kind::Button { action, later, questions, .. } => {
                let state = app.button(action);
                let asks = if state.label == later.len() { &questions[..] } else { &[] };
                let asks = asks.iter().map(|q| oddsnap_pages::ask(q, &self.texts(), &[&state.about])).collect();
                self.ask(asks, true, move |window| {
                    let mut done = false;
                    window.change(|values| {
                        done = values.act(action);
                        done
                    });
                    if !done {
                        window.start.app.act(action);
                    }
                    window.refresh();
                });
            }
            _ => {}
        }
    }

    fn choices<'a>(&self, more: &'a HashMap<(usize, At), Vec<Choice>>, p: usize, at: At, own: &'a [Choice]) -> Vec<&'a Choice> {
        own.iter().chain(more.get(&(p, at)).into_iter().flatten()).collect()
    }

    /// Writes what the controls show, if that is not what is set already. Reads all of them before it saves one: after
    /// that, every control shows what is saved.
    fn keep(&self, p: usize, controls: &[(At, &'static Control)]) {
        if self.is_filling() {
            return;
        }
        let (mut new, mut changed) = (Vec::new(), None);
        for (at, control) in controls {
            let Some(value) = self.made(p, *at, |made| self.value_in(p, *at, control, made)).flatten() else { return self.refresh() };
            if self.shown(control) != Some(value.clone()) {
                new.push((control.setting, value));
                changed.get_or_insert(title(p, *at));
            }
        }
        if new.is_empty() {
            return self.refresh();
        }
        let app = self.start.app.clone();
        let settings: Vec<_> = new.iter().map(|(setting, _)| *setting).collect();
        let (what, mut is_kept) = (changed.unwrap_or(words::SETTINGS), true);
        self.change_of(what, |values| {
            // One that cannot be saved does not stop the others.
            new.into_iter().fold(false, |any, (setting, value)| {
                any | match setting {
                    Setting::Key(key) if setting.is_secret() => {
                        let is_new = values.set_secret(key, value.as_str().unwrap_or(""), app.secrets());
                        is_kept &= is_new;
                        is_new
                    }
                    setting => values.write(setting, value),
                }
            })
        });
        if !is_kept {
            self.not_saved(what);
        }
        let next = settings.into_iter().find_map(|setting| self.values().next_after(setting));
        if let Some(next) = next {
            let at = crate::window::controls(&pages()[p]).find(|(.., control)| control.setting == next).map(|(at, ..)| at);
            // It is only shown now.
            soon(move || {
                with(|window| {
                    at.and_then(|at| window.made(p, at, |made| made.inside().grab_focus()));
                });
            });
        }
    }

    /// What the control says now. `None` when that is no value.
    fn value_in(&self, p: usize, at: At, control: &Control, made: &Made) -> Option<Value> {
        let choice = |n: usize| {
            let Kind::Choice { choices, .. } = &control.kind else { return None };
            self.choices(&self.more.borrow(), p, at, choices).get(n).map(|choice| choice.value.clone())
        };
        match made {
            Made::Switch(switch) => Some(json!(switch.is_active())),
            Made::Choice(list) => choice(list.property::<u32>("selected") as usize),
            Made::LongChoice(list) => choice(list.chosen()),
            Made::Number(number) => Some(json!(number.value().round() as i64)),
            Made::Slider(_, scale, _) => {
                let Kind::Slider { min, max, step, .. } = control.kind else { return None };
                Some(json!(sizes::stepped(scale.value(), min, max, step)))
            }
            Made::Text(text, _) => Some(json!(in_one_line(&text.text()))),
            Made::Lines(_, text) => Some(json!(text_in(text))),
            Made::Secret(secret) => Some(json!(in_one_line(&secret.text()))),
            Made::Color(button) => {
                let color = button.rgba();
                let part = |share: f32| (share * 255.0).round() as u32;
                Some(json!(part(color.alpha()) << 24 | part(color.red()) << 16 | part(color.green()) << 8 | part(color.blue())))
            }
            Made::Shortcut(..) | Made::PlayButton(..) | Made::Button(_) | Made::Row(_) => None,
        }
    }

    /// The value of a setting. A secret that cannot be read is empty, and stays until there is a new one.
    fn shown(&self, control: &Control) -> Option<Value> {
        let values = self.values();
        match control.setting {
            Setting::Key(key) if control.setting.is_secret() => {
                Some(json!(values.secret(key, self.start.app.secrets()).unwrap_or_default()))
            }
            setting => Some(values.read(setting)),
        }
    }

    /// Saves what `edit` does, or takes it back.
    pub fn change(&self, edit: impl FnOnce(&mut Values) -> bool) {
        self.change_of(words::SETTINGS, edit);
    }

    /// `what` is changed, in English.
    fn change_of(&self, what: &str, edit: impl FnOnce(&mut Values) -> bool) {
        let mut new = self.values().clone();
        if edit(&mut new) {
            match self.start.app.save(&mut new) {
                Saving::Done => {
                    self.start.values.replace(new);
                    self.say_problem("");
                }
                Saving::Failed => self.not_saved(what),
                Saving::Asks => {}
            }
        }
        self.refresh();
    }

    fn not_saved(&self, what: &str) {
        let texts = self.texts();
        self.say_problem(&texts.format(words::NOT_SAVED, &[(&*texts.translate(what)).into()]));
    }

    fn say_problem(&self, text: &str) {
        let problem = &self.shell().problem;
        problem.set_text(text);
        problem.set_visible(!text.is_empty());
    }

    /// Text is written when the keyboard leaves it, which does not happen when the window or the page goes away.
    fn keep_texts(&self) {
        self.keep_slider();
        self.keep_written(true);
    }

    /// Not the numbers while someone still writes: half of one is another number.
    fn keep_written(&self, with_numbers: bool) {
        let p = self.page.get();
        if !self.built.borrow().contains_key(&p) {
            return;
        }
        let is_text = |control: &Control| {
            matches!(control.kind, Kind::Text { .. } | Kind::Secret) || with_numbers && matches!(control.kind, Kind::Number { .. })
        };
        // A number that is still being typed only counts now.
        for (at, ..) in controls(&pages()[p]).filter(|_| with_numbers) {
            self.made(p, at, |made| {
                if let Made::Number(number) = made {
                    self.filled(|| number.update());
                }
            });
        }
        let texts: Vec<_> = controls(&pages()[p])
            .filter(|(at, _, control)| is_text(control) && self.filled_ones.borrow().contains(at))
            .map(|(at, _, control)| (at, control))
            .collect();
        if !texts.is_empty() {
            self.keep(p, &texts);
        }
    }

    /// Fills, shows and hides everything on the page that is open. It is quick enough to do after every change.
    pub fn refresh(&self) {
        if self.texts().language.code != self.language.get() || scale_of(&self.values()) != self.scale() {
            let old = self.scale();
            self.language.set(self.texts().language.code);
            self.scale.set(scale_of(&self.values()));
            return self.fill_later(old);
        }
        let p = self.page.get();
        let Some(page) = self.page(p) else { return };
        self.filled(|| self.fill_page(p, &page));
        self.show_wave();
        self.history_follows();
    }

    /// Not now: this can come from a control that would be gone. The window gets as much larger as everything in it.
    fn fill_later(&self, old: Scale) {
        glib::timeout_add_local_once(std::time::Duration::ZERO, move || {
            with(|window| {
                window.keep_texts();
                window.fill(window.page.get());
                let (new, (width, height)) = (window.scale(), window.window.default_size());
                if new != old && width > 0 && height > 0 {
                    let other = |size: i32| (f64::from(size) * new.times() / old.times()).round() as i32;
                    window.window.set_default_size(other(width), other(height));
                }
            });
        });
    }

    /// The picture of the sound, again and again while it moves.
    fn show_wave(&self) {
        let Some(page) = self.page(self.page.get()) else { return };
        let mut all = page.groups.iter().flat_map(|group| &group.rows).flat_map(|row| &row.controls).flatten();
        let Some(place) = all.find_map(|made| if let Made::PlayButton(_, Some(wave)) = made { Some(wave) } else { None }) else { return };
        let Some((bars, moves)) = self.start.app.wave() else { return };
        if *self.wave.borrow() != bars || place.content_width() == 0 {
            place.set_content_width((bars.len() as i32 * BAR * 2 - BAR).max(0));
            self.wave.replace(bars);
            place.queue_draw();
        }
        if moves && !self.wave_waits.replace(true) {
            glib::timeout_add_local_once(WAVE_FRAME, || {
                with(|window| {
                    window.wave_waits.set(false);
                    window.show_wave();
                });
            });
        }
    }

    fn fill_page(&self, p: usize, page: &Built) {
        let (here, texts) = (self.start.app.here(), self.texts());
        self.filled_ones.borrow_mut().clear();
        for (g, (group, built)) in pages()[p].groups.iter().zip(&page.groups).enumerate() {
            let mut any = false;
            for (r, (row, made)) in group.rows.iter().zip(&built.rows).enumerate() {
                let shown = row.shown.holds(&self.values(), &here);
                made.whole.set_visible(shown);
                if !shown || !group.shown.holds(&self.values(), &here) {
                    continue;
                }
                any = true;
                let says = self.says(row, &here, &texts);
                match &made.says {
                    Says::Row(line) => line.set_subtitle(&quoted(line, &says)),
                    Says::Label(label) => {
                        label.set_visible(!says.is_empty());
                        label.set_text(&says);
                    }
                }
                for (c, (control, one)) in row.controls.iter().zip(&made.controls).enumerate() {
                    if let Some(one) = one {
                        self.fill_control(p, (g, r, c), control, one, &here, &texts);
                        self.filled_ones.borrow_mut().insert((g, r, c));
                    }
                }
                if let (Some(list), Some(place)) = (list_of(row), &made.list) {
                    self.fill_list((p, g, r), place, list);
                }
            }
            built.whole.set_visible(any);
        }
        for (first, fold) in &page.folds {
            let title = pages()[p].groups[*first].fold;
            let mut inside = pages()[p].groups[*first..].iter().take_while(|group| group.fold == title);
            fold.button.set_visible(inside.any(|group| group.shown.holds(&self.values(), &here)));
        }
    }

    fn says(&self, row: &Row, here: &Here, texts: &Texts) -> String {
        if let Some(says) = row.live.and_then(|name| self.start.app.live(name)) {
            return says;
        }
        // The folder is what there is to say about it.
        if let [Control { kind: Kind::Folder(_), setting, .. }] = row.controls[..] {
            return self.values().read(setting).as_str().unwrap_or("").to_owned();
        }
        texts.translate(row.says(&self.values(), here)).into_owned()
    }

    fn fill_control(&self, p: usize, at: At, control: &Control, made: &Made, here: &Here, texts: &Texts) {
        let row = &pages()[p].groups[at.0].rows[at.1];
        let mut enabled = control.enabled.holds(&self.values(), here);
        let is_whole_row = is_button(row) || matches!(made, Made::Choice(list) if list.is::<adw::ComboRow>());
        if !is_whole_row {
            made.whole().set_visible(control.shown.holds(&self.values(), here));
        }
        let value = self.shown(control).unwrap_or(Value::Null);
        let choose = || {
            let Kind::Choice { choices, .. } = &control.kind else { return 0 };
            let more = self.more.borrow();
            let all = self.choices(&more, p, at, choices);
            let index = control.kind.chosen(&value).or_else(|| all.iter().position(|choice| choice.value == value));
            index.unwrap_or(0).min(all.len().saturating_sub(1))
        };
        let is_writing = || is_in(made.inside());
        let text = || value.as_str().map_or_else(|| if value.is_null() { String::new() } else { value.to_string() }, str::to_owned);
        match made {
            Made::Switch(switch) => turn(switch, value == true),
            Made::Choice(list) => {
                let index = choose() as u32;
                if list.property::<u32>("selected") != index {
                    list.set_property("selected", index);
                }
            }
            Made::LongChoice(list) => list.choose(choose()),
            Made::Number(number) => {
                let value = value.as_f64().unwrap_or(0.0);
                if number.value() != value {
                    number.set_value(value);
                }
            }
            // Someone moves it.
            Made::Slider(..) if self.slid.get().is_some() => {}
            Made::Slider(_, scale, says) => {
                let number = value.as_f64().unwrap_or(0.0);
                let Kind::Slider { unit, .. } = control.kind else { return };
                scale.set_value(number);
                says.set_text(&format!("{number}{unit}"));
            }
            Made::Text(entry, example) => {
                let text = text();
                if !is_writing() && entry.text() != text {
                    fill(entry, &text);
                }
                if let Some(example) = example {
                    example.set_text(&name_example(&entry.text(), texts));
                }
            }
            Made::Lines(_, view) => {
                let text = text();
                if !is_writing() && text_in(view) != text {
                    view.buffer().set_text(&text);
                }
            }
            Made::Secret(secret) => {
                let text = text();
                if !is_writing() && secret.text() != text {
                    fill(secret, &text);
                }
            }
            Made::Shortcut(_, button, clear) => {
                if let Setting::Shortcut(tool) = control.setting {
                    clear.set_visible(self.values().shortcut(tool).1 != 0);
                    self.show_shortcut(button, tool, texts);
                }
            }
            Made::Color(button) => {
                let color = value.as_i64().unwrap_or(0) as u32;
                let part = |shift: u32| (color >> shift & 255) as f32 / 255.0;
                button.set_rgba(&gdk::RGBA::new(part(16), part(8), part(0), part(24)));
            }
            Made::Button(_) | Made::PlayButton(..) | Made::Row(_) => {}
        }
        if let Kind::Button { label, action, later, .. } = &control.kind {
            let state = self.start.app.button(action);
            enabled &= state.enabled;
            if let Made::Button(button) = made {
                let label = state.label.checked_sub(1).and_then(|n| later.get(n)).unwrap_or(label);
                relabel(button, &texts.translate(label));
            }
        }
        if made.whole().get_sensitive() != enabled {
            made.whole().set_sensitive(enabled);
        }
    }

    pub fn show_shortcut(&self, button: &gtk4::Button, tool: &str, texts: &Texts) {
        if self.hearing.borrow().as_ref().is_some_and(|hearing| hearing.button == *button) {
            return;
        }
        let (modifiers, key) = self.values().shortcut(tool);
        let text = key_names::shortcut(modifiers, key, HERE).unwrap_or_else(|| texts.translate(words::ADD_SHORTCUT).into_owned());
        relabel(button, &text);
        // A screen reader says the name of the tool, and then this.
        button.update_property(&[gtk4::accessible::Property::Description(&text)]);
    }

    fn look_for(&self) {
        let shell = self.shell();
        let (query, texts) = (shell.search.text(), self.texts());
        while let Some(row) = shell.found.row_at_index(0) {
            shell.found.remove(&row);
        }
        let mut hits = Vec::new();
        for one in search(&query, &texts, &self.values(), &self.start.app.here()) {
            let title = texts.translate(one.title);
            let mut place = texts.translate(one.page.title).into_owned();
            if !one.group.is_empty() {
                place += &format!(" \u{203a} {}", texts.translate(one.group));
            }
            let line = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            line.append(&label(&title, &[]));
            line.append(&label(&place, &["dim-label", "caption"]));
            shell.found.append(&line);
            hits.push((pages().iter().position(|p| std::ptr::eq(p, one.page)).unwrap_or(0), one.hit));
        }
        self.found.replace(hits);
        // It finds nothing for a single letter.
        shell.left.set_visible_child_name(if query.trim().chars().count() < 2 { "menu" } else { "found" });
    }

    /// The first is the best one.
    fn go_to_found(&self, n: usize) {
        let mut found = self.found.take();
        if n >= found.len() {
            return;
        }
        let (p, hit) = found.swap_remove(n);
        let shell = self.shell();
        shell.search.set_text("");
        shell.left.set_visible_child_name("menu");
        self.go_to_page(pages()[p].title);
        soon(move || with(|window| window.show_hit(p, &hit)));
    }

    /// Scrolls to it, marks it for a moment and gives it the keyboard.
    fn show_hit(&self, p: usize, hit: &Hit) {
        let Some(page) = self.page(p) else { return };
        match hit {
            Hit::Page => {}
            Hit::Tool(id) => self.show_tool(id),
            Hit::Row(row) => {
                let groups = &pages()[p].groups;
                let of = |g: usize| groups[g].rows.iter().position(|r| std::ptr::eq(r, *row)).map(|r| (g, r));
                let Some((g, r)) = (0..groups.len()).find_map(of) else { return };
                if let Some(gallery) = self.history.borrow().as_ref().filter(|_| is_there(p)) {
                    gallery.show_settings(true);
                }
                if groups[g].fold.is_some() {
                    if let Some((_, fold)) = page.folds.iter().rev().find(|(first, _)| *first <= g) {
                        fold.open(true);
                    }
                }
                soon(move || {
                    let Some(page) = current().and_then(|window| window.page(p)) else { return };
                    let row = &page.groups[g].rows[r];
                    let first = row.controls.iter().flatten().find(|made| made.whole().is_visible() && made.whole().is_sensitive());
                    if let Some(made) = first {
                        made.inside().grab_focus();
                    }
                    to_middle(&page.whole, &row.whole);
                    mark(&row.whole);
                });
            }
        }
    }
}

/// How wide a bar of the sound is, and the room after it.
const BAR: i32 = 2;

/// Quiet bars, and over them what was heard of each.
fn draw_bars(bars: &[(f64, f64)], place: &gtk4::DrawingArea, to: &gtk4::cairo::Context, height: f64) {
    let style = place.style_context();
    let quiet = style.color();
    let accent = style.lookup_color("accent_bg_color").unwrap_or(quiet);
    for (n, (tall, heard)) in bars.iter().enumerate() {
        for (color, share) in [(quiet, 0.6), (accent, *heard)] {
            to.set_source_rgba(color.red().into(), color.green().into(), color.blue().into(), share);
            to.rectangle((n as i32 * BAR * 2).into(), (height - tall) / 2.0, BAR.into(), *tall);
            // What cannot be drawn is left out.
            let _ = to.fill();
        }
    }
}

/// What the control is called in a sentence, in English.
fn title(p: usize, (g, r, c): At) -> &'static str {
    let row = &pages()[p].groups[g].rows[r];
    if row.title.is_empty() { row.controls[c].name } else { row.title }
}

/// So the eye finds it.
pub fn mark(widget: &gtk4::Widget) {
    widget.add_css_class("oddsnap-found");
    let widget = widget.downgrade();
    glib::timeout_add_local_once(std::time::Duration::from_millis(1200), move || {
        if let Some(widget) = widget.upgrade() {
            widget.remove_css_class("oddsnap-found");
        }
    });
}

impl Shell {
    fn right(&self) -> gtk4::Widget {
        self.right.clone().upcast()
    }
}

pub fn controls(page: &'static Page) -> impl Iterator<Item = (At, &'static Row, &'static Control)> {
    page.groups.iter().enumerate().flat_map(|(g, group)| {
        group.rows.iter().enumerate().flat_map(move |(r, row)| {
            row.controls.iter().enumerate().map(move |(c, control)| ((g, r, c), row, control))
        })
    })
}

/// What was pasted can have line breaks, and a key often has one at its end.
fn in_one_line(text: &str) -> String {
    text.trim_end_matches(['\r', '\n']).replace("\r\n", " ").replace(['\r', '\n'], " ")
}

/// Ctrl+Z only takes back what someone typed, and not that the value was put there.
fn fill(field: &impl IsA<gtk4::Editable>, text: &str) {
    field.set_enable_undo(false);
    field.set_text(text);
    field.set_enable_undo(true);
}
