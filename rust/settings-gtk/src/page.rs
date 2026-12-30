//! Makes the widgets of a page. `window.rs` fills them, shows and hides them later.

use crate::look::{begin_at_chosen, describe, glyph, heading, icon, keep_inside, label, leave_wheel, logo, picture, quoted, relabel_menu, tip, without_arrow, Scale};
use crate::{glyphs, sizes};
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use oddsnap_languages::Texts;
use oddsnap_pages::{matching, picture_of, words, Choice, Control, Group, Kind, List, More, Page, Picture, Row, NO_LANGUAGES, PLAY_SOUND, VERSION};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

/// Where a control is: its group, its row and its own number.
pub type At = (usize, usize, usize);

/// A page with everything that can be different later.
pub struct Built {
    pub whole: gtk4::ScrolledWindow,
    pub groups: Vec<BuiltGroup>,
    /// By the first group of each.
    pub folds: Vec<(usize, Fold)>,
}

pub struct BuiltGroup {
    pub whole: gtk4::Box,
    pub rows: Vec<BuiltRow>,
}

pub struct BuiltRow {
    pub whole: gtk4::Widget,
    pub says: Says,
    pub controls: Vec<Option<Made>>,
    pub list: Option<gtk4::Box>,
}

pub enum Says {
    Row(adw::ActionRow),
    Label(gtk4::Label),
}

/// Groups that are closed at first.
#[derive(Clone)]
pub struct Fold {
    pub button: adw::PreferencesGroup,
    inside: gtk4::Box,
    arrow: gtk4::Image,
}

pub enum Made {
    Switch(gtk4::Switch),
    /// A row or a list with the property `selected`.
    Choice(gtk4::Widget),
    LongChoice(LongList),
    Number(gtk4::SpinButton),
    Slider(gtk4::Box, gtk4::Scale, gtk4::Label),
    /// The label is for an example of the name of a file.
    Text(gtk4::Entry, Option<gtk4::Label>),
    Lines(gtk4::Widget, gtk4::TextView),
    Secret(gtk4::PasswordEntry),
    /// Both buttons: the second clears it.
    Shortcut(gtk4::Box, gtk4::Button, gtk4::Button),
    /// It has a picture and no label. The place is for the picture of a sound.
    PlayButton(gtk4::Button, Option<gtk4::DrawingArea>),
    Button(gtk4::Button),
    /// The whole row is one button.
    Row(adw::ActionRow),
    Color(gtk4::ColorButton),
}

impl Made {
    /// What is shown or hidden.
    pub fn whole(&self) -> &gtk4::Widget {
        match self {
            Self::Switch(one) => one.upcast_ref(),
            Self::Choice(one) | Self::Lines(one, _) => one,
            Self::LongChoice(one) => one.button.upcast_ref(),
            Self::Number(one) => one.upcast_ref(),
            Self::Slider(one, ..) => one.upcast_ref(),
            Self::Text(one, _) => one.upcast_ref(),
            Self::Secret(one) => one.upcast_ref(),
            Self::Shortcut(both, ..) => both.upcast_ref(),
            Self::PlayButton(one, _) | Self::Button(one) => one.upcast_ref(),
            Self::Row(one) => one.upcast_ref(),
            Self::Color(one) => one.upcast_ref(),
        }
    }

    /// What gets the keyboard.
    pub fn inside(&self) -> &gtk4::Widget {
        match self {
            Self::Slider(_, scale, _) => scale.upcast_ref(),
            Self::Lines(_, text) => text.upcast_ref(),
            Self::Shortcut(_, button, _) => button.upcast_ref(),
            _ => self.whole(),
        }
    }
}

impl Fold {
    pub fn is_open(&self) -> bool {
        self.inside.is_visible()
    }

    pub fn open(&self, open: bool) {
        self.inside.set_visible(open);
        self.arrow.set_icon_name(Some(if open { "pan-up-symbolic" } else { "pan-down-symbolic" }));
        self.button.update_state(&[gtk4::accessible::State::Expanded(Some(open))]);
    }
}

/// How tall the picture of a sound can be.
const TALLEST: i32 = 20;

type Labels = Vec<(String, String)>;

/// A list of many, with a search.
#[derive(Clone)]
pub struct LongList {
    pub button: gtk4::MenuButton,
    list: gtk4::ListBox,
    all: Rc<Labels>,
    chosen: Rc<Cell<usize>>,
}

impl LongList {
    /// Each of `all` is its text and its code.
    pub fn new(all: Labels, search: &str, nothing: &str, scale: Scale) -> Self {
        let button = gtk4::MenuButton::builder().valign(gtk4::Align::Center).label("").build();
        let field = gtk4::SearchEntry::builder().placeholder_text(search).build();
        let list = gtk4::ListBox::builder().selection_mode(gtk4::SelectionMode::Browse).build();
        list.add_css_class("navigation-sidebar");
        for (text, _) in &all {
            let line = label(text, &[]);
            line.set_wrap(false);
            list.append(&line);
        }
        list.set_placeholder(Some(&label(nothing, &["dim-label"])));
        let scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(scale.of(360))
            .child(&list)
            .build();
        let inside = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        inside.append(&field);
        inside.append(&scroll);
        inside.set_width_request(scale.of(240));
        let over = gtk4::Popover::builder().child(&inside).build();
        without_arrow(&over);
        button.set_popover(Some(&over));

        let kept: Rc<RefCell<HashSet<usize>>> = Rc::new(RefCell::new((0..all.len()).collect()));
        let shown = kept.clone();
        list.set_filter_func(move |row| shown.borrow().contains(&(row.index() as usize)));
        let made = Self { button, list: list.clone(), all: Rc::new(all), chosen: Rc::default() };
        let (all, rows) = (made.all.clone(), list.clone());
        field.connect_search_changed(move |field| {
            let texts = all.iter().map(|(text, code)| (text.as_str(), code.as_str()));
            kept.replace(matching(texts, &field.text()).into_iter().collect());
            rows.invalidate_filter();
        });
        let (first, all) = (list.clone(), made.all.clone());
        field.connect_activate(move |field| {
            let texts = all.iter().map(|(text, code)| (text.as_str(), code.as_str()));
            if let Some(row) = matching(texts, &field.text()).first().and_then(|n| first.row_at_index(*n as i32)) {
                row.activate();
            }
        });
        let closes = over.downgrade();
        field.connect_stop_search(move |_| {
            if let Some(over) = closes.upgrade() {
                over.popdown();
            }
        });
        let (rows, chosen) = (list, made.chosen.clone());
        over.connect_show(move |_| {
            field.set_text("");
            if let Some(row) = rows.row_at_index(chosen.get() as i32) {
                rows.select_row(Some(&row));
            }
            field.grab_focus();
        });
        made
    }

    pub fn when_chosen(&self, run: impl Fn() + 'static) {
        let (this, over) = (self.chosen.clone(), self.button.popover().map(|over| over.downgrade()));
        self.list.connect_row_activated(move |_, row| {
            this.set(row.index() as usize);
            if let Some(over) = over.as_ref().and_then(|over| over.upgrade()) {
                over.popdown();
            }
            run();
        });
    }

    /// Which one is chosen, for what must not keep the list.
    pub fn place(&self) -> Rc<Cell<usize>> {
        self.chosen.clone()
    }

    pub fn chosen(&self) -> usize {
        self.chosen.get()
    }

    pub fn choose(&self, n: usize) {
        self.chosen.set(n);
        relabel_menu(&self.button, self.all.get(n).map_or("", |(text, _)| text));
    }
}

/// A list that `lists.rs` fills.
pub fn list_of(row: &Row) -> Option<List> {
    row.controls.iter().find_map(|c| if let Kind::List(list) = c.kind { Some(list) } else { None })
}

/// The whole row is one button.
pub fn is_button(row: &Row) -> bool {
    match &row.controls[..] {
        [Control { kind: Kind::Link(_), .. }] => true,
        [Control { kind: Kind::Button { label, .. }, .. }] => label.is_empty(),
        _ => false,
    }
}

/// Text needs all the room it can get, unless the row has an icon and could hold it.
fn is_below(row: &Row, control: &Control) -> bool {
    match control.kind {
        Kind::Text { lines, tags, .. } => lines || !tags.is_empty() || row.icon.is_none(),
        Kind::Secret => row.icon.is_none(),
        Kind::List(List::PreviewButtons | List::UnusedButtons) => true,
        _ => false,
    }
}

/// The page around groups: they stay narrow enough to read in a wide window.
pub fn frame(inside: &gtk4::Box, scale: Scale) -> gtk4::ScrolledWindow {
    for set in [gtk4::Box::set_margin_start, gtk4::Box::set_margin_end, gtk4::Box::set_margin_top, gtk4::Box::set_margin_bottom] {
        set(inside, scale.of(24));
    }
    let clamp = adw::Clamp::builder().maximum_size(scale.of(720)).tightening_threshold(scale.of(480)).child(inside).build();
    gtk4::ScrolledWindow::builder().hscrollbar_policy(gtk4::PolicyType::Never).vexpand(true).child(&clamp).build()
}

/// The title of a row, and what is under it.
fn words_of(title: &str) -> (gtk4::Box, gtk4::Label) {
    let words = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).valign(gtk4::Align::Center).hexpand(true).build();
    if !title.is_empty() {
        words.append(&label(title, &[]));
    }
    let says = label("", &["dim-label", "caption"]);
    words.append(&says);
    (words, says)
}

pub struct Writer<'a> {
    pub texts: &'a Texts,
    pub more: &'a dyn Fn(More) -> Vec<Choice>,
    pub scale: Scale,
    /// Tells when the user changes or presses it.
    pub listen: &'a dyn Fn(At, &'static Control, &Made),
    pub add_tag: &'a dyn Fn(At, &'static Control, &gtk4::Button, &'static str),
    pub open_web: &'a dyn Fn(&'static str, &gtk4::Button),
}

impl Writer<'_> {
    fn text(&self, text: &str) -> String {
        self.texts.translate(text).into_owned()
    }

    pub fn page(&self, page: &'static Page) -> Built {
        let inside = gtk4::Box::new(gtk4::Orientation::Vertical, self.scale.of(24));
        let (mut groups, mut folds) = (Vec::new(), Vec::<(usize, Fold)>::new());
        for (g, group) in page.groups.iter().enumerate() {
            let made = self.group(g, group);
            if let Some(title) = group.fold {
                if g == 0 || page.groups[g - 1].fold != group.fold {
                    let fold = self.fold(title);
                    inside.append(&fold.button);
                    inside.append(&fold.inside);
                    folds.push((g, fold));
                }
                if let Some((_, fold)) = folds.last() {
                    fold.inside.append(&made.whole);
                }
            } else {
                inside.append(&made.whole);
            }
            groups.push(made);
        }
        Built { whole: frame(&inside, self.scale), groups, folds }
    }

    fn fold(&self, title: &str) -> Fold {
        let title = self.text(title);
        let row = adw::ActionRow::builder().activatable(true).build();
        keep_inside(&row);
        row.set_title(&quoted(&row, &title));
        let arrow = gtk4::Image::new();
        row.add_suffix(&arrow);
        let button = adw::PreferencesGroup::new();
        button.add(&row);
        let inside = gtk4::Box::new(gtk4::Orientation::Vertical, self.scale.of(24));
        let fold = Fold { button, inside, arrow };
        fold.open(false);
        let this = fold.clone();
        // Weak, or the row would keep itself.
        let (inside, arrow, button) = (this.inside.downgrade(), this.arrow.downgrade(), this.button.downgrade());
        row.connect_activated(move |_| {
            if let (Some(inside), Some(arrow), Some(button)) = (inside.upgrade(), arrow.upgrade(), button.upgrade()) {
                let fold = Fold { button, inside, arrow };
                fold.open(!fold.is_open());
            }
        });
        fold
    }

    fn group(&self, g: usize, group: &'static Group) -> BuiltGroup {
        let whole = gtk4::Box::new(gtk4::Orientation::Vertical, self.scale.of(6));
        if !group.title.is_empty() {
            let line = gtk4::Box::new(gtk4::Orientation::Horizontal, self.scale.of(8));
            if let Some(logo) = group.logo().and_then(|logo| picture(Picture::Logo(logo), self.scale.of(20))) {
                line.append(&logo);
            }
            line.append(&heading(&self.text(group.title), "heading"));
            for badge in group.badges {
                let badge = label(&self.text(badge), &["oddsnap-badge"]);
                badge.set_valign(gtk4::Align::Center);
                line.append(&badge);
            }
            whole.append(&line);
        }
        if !group.description.is_empty() {
            whole.append(&label(&self.text(group.description), &["dim-label"]));
        }
        let list = adw::PreferencesGroup::new();
        list.set_margin_top(self.scale.of(6));
        let mut rows = Vec::new();
        for (r, row) in group.rows.iter().enumerate() {
            let made = self.row(g, r, row);
            list.add(&made.whole);
            rows.push(made);
        }
        whole.append(&list);
        BuiltGroup { whole, rows }
    }

    fn row(&self, g: usize, r: usize, row: &'static Row) -> BuiltRow {
        let title = self.text(row.title);
        if matches!(list_of(row), Some(List::ToolbarTools | List::MoreTools | List::OtherShortcuts)) {
            let list = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            let controls = row.controls.iter().map(|_| None).collect();
            return BuiltRow { whole: list.clone().upcast(), says: Says::Label(label("", &[])), controls, list: Some(list) };
        }
        if row.controls.iter().any(|control| is_below(row, control)) {
            return self.high_row(g, r, row, &title);
        }
        // A list alone is the whole row, as in the settings of GNOME.
        let is_list = matches!(&row.controls[..], [Control { kind: Kind::Choice { filter: false, .. }, .. }]);
        let line = if is_list { adw::ComboRow::new().upcast() } else { adw::ActionRow::new() };
        keep_inside(&line);
        line.set_title(&quoted(&line, &title));
        if let Some(one) = row.icon {
            line.add_prefix(&icon(one, self.scale.of(20)));
        } else if row.live == Some(VERSION) {
            line.add_prefix(&logo(self.scale.of(28)));
        }
        if let Some(button) = self.web(row, &title) {
            line.add_suffix(&button);
        }
        let mut controls = Vec::new();
        for (c, control) in row.controls.iter().enumerate() {
            let made = if is_button(row) {
                let shown = if matches!(control.kind, Kind::Link(_)) { glyphs::OPENS_PAGE } else { glyphs::PLAY };
                line.add_suffix(&glyph(shown, self.scale.of(16)));
                line.set_activatable(true);
                Some(Made::Row(line.clone()))
            } else {
                self.control(row, control, is_list.then(|| line.clone()))
            };
            if let Some(made) = &made {
                self.spoken(row, control, made);
                (self.listen)((g, r, c), control, made);
                match made {
                    Made::Row(_) => {}
                    _ if is_list => {}
                    _ => line.add_suffix(made.whole()),
                }
                if let (Made::Switch(switch), 1) = (made, row.controls.len()) {
                    line.set_activatable_widget(Some(switch));
                }
            }
            controls.push(made);
        }
        BuiltRow { whole: line.clone().upcast(), says: Says::Row(line), controls, list: None }
    }

    /// With something under its words that is as wide as the row.
    fn high_row(&self, g: usize, r: usize, row: &'static Row, title: &str) -> BuiltRow {
        let whole = gtk4::Box::new(gtk4::Orientation::Vertical, self.scale.of(8));
        for set in [gtk4::Box::set_margin_start, gtk4::Box::set_margin_end, gtk4::Box::set_margin_top, gtk4::Box::set_margin_bottom] {
            set(&whole, self.scale.of(12));
        }
        let line = gtk4::Box::new(gtk4::Orientation::Horizontal, self.scale.of(12));
        if let Some(one) = row.icon {
            line.append(&icon(one, self.scale.of(20)));
        }
        let (words, says) = words_of(title);
        line.append(&words);
        if let Some(button) = self.web(row, title) {
            line.append(&button);
        }
        whole.append(&line);
        let (mut controls, mut list) = (Vec::new(), None);
        for (c, control) in row.controls.iter().enumerate() {
            let at = (g, r, c);
            let made = self.control(row, control, None);
            if let Some(made) = &made {
                self.spoken(row, control, made);
                (self.listen)(at, control, made);
                if is_below(row, control) {
                    made.whole().set_hexpand(true);
                    whole.append(made.whole());
                } else {
                    line.append(made.whole());
                }
            }
            if let (Kind::Text { tags, .. }, Some(Made::Text(_, Some(example)))) = (&control.kind, &made) {
                whole.append(example);
                whole.append(&self.tags(at, control, tags));
            }
            if matches!(control.kind, Kind::List(_)) {
                let inside = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                whole.append(&inside);
                list = Some(inside);
            }
            controls.push(made);
        }
        let row = adw::PreferencesRow::builder().activatable(false).focusable(false).child(&whole).build();
        row.set_title(&quoted(&row, title));
        BuiltRow { whole: row.upcast(), says: Says::Label(says), controls, list }
    }

    fn tags(&self, at: At, control: &'static Control, tags: &'static [(&'static str, &'static str)]) -> gtk4::FlowBox {
        let all = gtk4::FlowBox::builder()
            .selection_mode(gtk4::SelectionMode::None)
            .homogeneous(true)
            .max_children_per_line(6)
            .row_spacing(4)
            .column_spacing(4)
            .build();
        for (tag, name) in tags {
            let button = gtk4::Button::builder().label(self.text(name)).tooltip_text(*tag).build();
            button.add_css_class("caption");
            // The cursor stays in the text.
            button.set_focus_on_click(false);
            (self.add_tag)(at, control, &button, tag);
            all.insert(&button, -1);
            // Only the button itself gets the keyboard.
            if let Some(cell) = button.parent() {
                cell.set_focusable(false);
            }
        }
        all
    }

    fn web(&self, row: &'static Row, title: &str) -> Option<gtk4::Button> {
        let address = row.web?;
        let button = gtk4::Button::builder().valign(gtk4::Align::Center).child(&glyph(glyphs::OPENS_PAGE, self.scale.of(16))).build();
        button.add_css_class("flat");
        tip(&button, address);
        describe(&button, title, address);
        (self.open_web)(address, &button);
        Some(button)
    }

    /// What a screen reader says, and what appears when the pointer is on it.
    fn spoken(&self, row: &Row, control: &Control, made: &Made) {
        let name = self.name(row, control);
        let help = self.text(if control.hint.is_empty() { row.description } else { control.hint });
        describe(made.inside(), &name, &help);
        tip(made.whole(), &self.text(control.hint));
    }

    fn name(&self, row: &Row, control: &Control) -> String {
        self.text(if control.name.is_empty() { row.title } else { control.name })
    }

    fn choices(&self, choices: &[Choice], more: Option<More>) -> Labels {
        let more = more.map(|more| (self.more)(more)).unwrap_or_default();
        let label = |choice: &Choice| if choice.is_name { choice.label.clone() } else { self.text(&choice.label) };
        let code = |choice: &Choice| choice.value.as_str().unwrap_or("").to_owned();
        choices.iter().chain(&more).map(|choice| (label(choice), code(choice))).collect()
    }

    /// `line` is the row when it is a list as a whole.
    fn control(&self, row: &Row, control: &Control, line: Option<adw::ActionRow>) -> Option<Made> {
        let middle = gtk4::Align::Center;
        let width = |normal: i32| self.scale.of(normal);
        Some(match &control.kind {
            Kind::Switch => Made::Switch(gtk4::Switch::builder().valign(middle).build()),
            Kind::Choice { choices, more, filter: true, .. } => {
                let all = self.choices(choices, *more);
                Made::LongChoice(LongList::new(all, &self.name(row, control), &self.text(NO_LANGUAGES), self.scale))
            }
            Kind::Choice { choices, more, .. } => {
                let all = self.choices(choices, *more);
                let of_control = |choice: &Choice| picture_of(control.setting, &choice.value);
                let pictures: Rc<Vec<_>> = Rc::new(choices.iter().map(of_control).collect());
                let labels = gtk4::StringList::new(&all.iter().map(|(label, _)| label.as_str()).collect::<Vec<_>>());
                let list: gtk4::Widget = match line.and_downcast::<adw::ComboRow>() {
                    Some(row) => {
                        row.set_model(Some(&labels));
                        row.upcast()
                    }
                    None => gtk4::DropDown::builder().model(&labels).valign(middle).build().upcast(),
                };
                list.set_property("factory", lines(pictures.clone(), self.scale, false));
                list.set_property("list-factory", lines(pictures, self.scale, true));
                begin_at_chosen(&list);
                Made::Choice(list)
            }
            Kind::Number { min, max } => {
                let number = gtk4::SpinButton::with_range(*min as f64, *max as f64, 1.0);
                number.set_numeric(true);
                number.set_valign(middle);
                // Without a number in it, GTK would take the lowest one there is.
                number.connect_input(|number| (!number.text().chars().any(char::is_numeric)).then(|| Ok(number.value())));
                leave_wheel(&number);
                Made::Number(number)
            }
            Kind::Slider { min, max, step, .. } => {
                let scale = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, *min as f64, *max as f64, *step as f64);
                scale.set_draw_value(false);
                scale.set_width_request(width(160));
                leave_wheel(&scale);
                let says = label("", &["numeric"]);
                says.set_wrap(false);
                let both = gtk4::Box::builder().spacing(width(8)).valign(middle).build();
                both.append(&says);
                both.append(&scale);
                Made::Slider(both, scale, says)
            }
            Kind::Text { placeholder, lines: true, code, .. } => self.lines(&self.text(placeholder), *code),
            Kind::Text { placeholder, tags, .. } => {
                let text = gtk4::Entry::builder().placeholder_text(self.text(placeholder)).valign(middle).build();
                if !is_below(row, control) {
                    text.set_width_request(width(240));
                }
                // In one line there are paths, names and codes.
                text.set_direction(gtk4::TextDirection::Ltr);
                Made::Text(text, (!tags.is_empty()).then(|| label("", &["dim-label", "caption"])))
            }
            Kind::Secret => {
                let secret = gtk4::PasswordEntry::builder().valign(middle).build();
                secret.set_direction(gtk4::TextDirection::Ltr);
                if !is_below(row, control) {
                    secret.set_width_request(width(240));
                }
                Made::Secret(secret)
            }
            Kind::Shortcut => {
                let button = gtk4::Button::builder().label("").valign(middle).width_request(width(140)).build();
                button.set_direction(gtk4::TextDirection::Ltr);
                let clear = gtk4::Button::builder().valign(middle).child(&glyph(glyphs::CLEAR, width(12))).build();
                clear.add_css_class("flat");
                let says = self.text(words::CLEAR_SHORTCUT);
                tip(&clear, &says);
                describe(&clear, &says, "");
                let both = gtk4::Box::builder().spacing(width(4)).valign(middle).build();
                both.append(&button);
                both.append(&clear);
                Made::Shortcut(both, button, clear)
            }
            Kind::Folder(label) => Made::Button(gtk4::Button::builder().label(self.text(label)).valign(middle).build()),
            Kind::Button { action: PLAY_SOUND, .. } => {
                let wave = gtk4::DrawingArea::builder().content_height(TALLEST).valign(middle).build();
                wave.set_direction(gtk4::TextDirection::Ltr);
                let line = gtk4::Box::builder().spacing(width(8)).build();
                line.append(&glyph(glyphs::PLAY, width(16)));
                line.append(&wave);
                let button = gtk4::Button::builder().child(&line).valign(middle).build();
                button.add_css_class("flat");
                Made::PlayButton(button, Some(wave))
            }
            Kind::Button { label, danger, later, .. } => {
                let button = gtk4::Button::builder().label("").valign(middle).build();
                if label.is_empty() {
                    button.set_child(Some(&glyph(glyphs::PLAY, width(16))));
                    return Some(Made::PlayButton(button, None));
                }
                // One that also installs is not red.
                if *danger && later.is_empty() {
                    button.add_css_class("destructive-action");
                }
                Made::Button(button)
            }
            Kind::Colour => Made::Color(gtk4::ColorButton::builder().use_alpha(true).valign(middle).build()),
            Kind::Link(_) | Kind::List(_) => return None,
        })
    }

    fn lines(&self, placeholder: &str, is_code: bool) -> Made {
        let text = gtk4::TextView::builder()
            .accepts_tab(false)
            .wrap_mode(gtk4::WrapMode::WordChar)
            .left_margin(8)
            .right_margin(8)
            .top_margin(8)
            .bottom_margin(8)
            .build();
        if is_code {
            text.set_direction(gtk4::TextDirection::Ltr);
        }
        let scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .propagate_natural_height(true)
            .min_content_height(self.scale.of(76))
            .max_content_height(self.scale.of(200))
            .child(&text)
            .build();
        scroll.add_css_class("oddsnap-text");
        let over = gtk4::Overlay::builder().child(&scroll).build();
        let hint = label(placeholder, &["dim-label"]);
        hint.set_can_target(false);
        hint.set_valign(gtk4::Align::Start);
        hint.set_margin_start(8);
        hint.set_margin_top(8);
        over.add_overlay(&hint);
        text.buffer().connect_changed(move |buffer| hint.set_visible(buffer.char_count() == 0));
        Made::Lines(over.upcast(), text)
    }
}

/// Lines of a list, with the picture of each before it if there are any. In the open list, the one that is chosen has a
/// sign. Those of GTK itself get so little room next to a long text that only the start of a short name is left.
fn lines(pictures: Rc<Vec<Option<Picture>>>, scale: Scale, is_open: bool) -> gtk4::SignalListItemFactory {
    let lines = gtk4::SignalListItemFactory::new();
    let has_pictures = pictures.iter().any(Option::is_some);
    lines.connect_setup(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk4::ListItem>() else { return };
        let line = gtk4::Box::builder().spacing(scale.of(8)).build();
        line.append(&adw::Bin::builder().visible(has_pictures).build());
        let text = label("", &[]);
        text.set_wrap(false);
        line.append(&text);
        if is_open {
            let sign = glyph(glyphs::ACCEPTED, scale.of(14));
            text.set_hexpand(true);
            line.append(&sign);
            item.bind_property("selected", &sign, "visible").sync_create().build();
        } else {
            text.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        }
        item.set_child(Some(&line));
    });
    lines.connect_bind(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk4::ListItem>() else { return };
        let place = item.child().and_then(|line| line.first_child()).and_downcast::<adw::Bin>();
        let text = place.as_ref().and_then(|place| place.next_sibling()).and_downcast::<gtk4::Label>();
        let (Some(place), Some(text)) = (place, text) else { return };
        let shown = pictures.get(item.position() as usize).copied().flatten().and_then(|one| picture(one, scale.of(16)));
        place.set_child(shown.as_ref());
        let says = item.item().and_downcast::<gtk4::StringObject>().map(|text| text.string()).unwrap_or_default();
        text.set_text(&says);
        if !is_open {
            // The names of microphones can be much longer.
            text.set_width_chars(says.chars().count().min(20) as i32);
        }
    });
    lines
}

/// The text of all lines.
pub fn text_in(view: &gtk4::TextView) -> String {
    let buffer = view.buffer();
    buffer.text(&buffer.start_iter(), &buffer.end_iter(), true).into()
}

/// Puts a tag where the cursor is, and leaves the cursor behind it.
pub fn put_tag(entry: &gtk4::Entry, tag: &str) {
    let text = entry.text();
    let (start, end) = entry.selection_bounds().unwrap_or((entry.position(), entry.position()));
    let place = |characters: i32| sizes::to_utf16(&text, characters.max(0) as usize);
    let (new, cursor) = oddsnap_pages::put_tag(&text, place(start)..place(end), tag);
    entry.set_text(&new);
    entry.set_position(sizes::from_utf16(&new, cursor) as i32);
}

/// True when there was one.
pub fn take_tag(entry: &gtk4::Entry, is_before: bool) -> bool {
    if entry.selection_bounds().is_some() {
        return false;
    }
    let text = entry.text();
    let cursor = sizes::to_utf16(&text, entry.position().max(0) as usize);
    let Some((new, cursor)) = oddsnap_pages::without_tag(&text, cursor, is_before) else { return false };
    entry.set_text(&new);
    entry.set_position(sizes::from_utf16(&new, cursor) as i32);
    true
}
