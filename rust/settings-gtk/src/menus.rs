//! Menus that are made when they open.

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};

pub enum Line {
    Item { label: String, keys: Option<&'static str>, is_enabled: bool, run: Box<dyn Fn()> },
    Under(String, Vec<Line>),
    /// A thin line in between.
    Gap,
}

impl Line {
    pub fn new(label: impl Into<String>, is_enabled: bool, run: impl Fn() + 'static) -> Self {
        Self::Item { label: label.into(), keys: None, is_enabled, run: Box::new(run) }
    }

    /// Shows the keys that do the same, in the way of GTK: `<Alt>Up`.
    pub fn with_keys(mut self, shown: &'static str) -> Self {
        if let Self::Item { keys, .. } = &mut self {
            *keys = Some(shown);
        }
        self
    }
}

fn write(lines: Vec<Line>, actions: &gio::SimpleActionGroup) -> gio::Menu {
    let menu = gio::Menu::new();
    let mut section = gio::Menu::new();
    for line in lines {
        match line {
            Line::Item { label, keys, is_enabled, run } => {
                let name = format!("n{}", actions.list_actions().len());
                let action = gio::SimpleAction::new(&name, None);
                action.set_enabled(is_enabled);
                action.connect_activate(move |_, _| run());
                actions.add_action(&action);
                // A line under a letter would need it to be in the text, and none has one.
                let item = gio::MenuItem::new(Some(&label.replace('_', "__")), Some(&format!("menu.{name}")));
                item.set_attribute_value("accel", keys.map(|keys| keys.to_variant()).as_ref());
                section.append_item(&item);
            }
            Line::Under(label, lines) => section.append_submenu(Some(&label.replace('_', "__")), &write(lines, actions)),
            Line::Gap => {
                menu.append_section(None, &section);
                section = gio::Menu::new();
            }
        }
    }
    menu.append_section(None, &section);
    menu
}

/// The first of these in it.
fn inside<T: IsA<gtk4::Widget>>(widget: &gtk4::Widget) -> Option<T> {
    let mut child = widget.first_child();
    while let Some(one) = child {
        if let Some(found) = one.downcast_ref::<T>().cloned().or_else(|| inside(&one)) {
            return Some(found);
        }
        child = one.next_sibling();
    }
    None
}

/// Points at `at` in `over`, or at all of it. `host` stays while the menu is open, `over` can be made again meanwhile.
pub fn show(lines: Vec<Line>, host: &impl IsA<gtk4::Widget>, over: &impl IsA<gtk4::Widget>, at: Option<(f64, f64)>) {
    let (x, y) = at.unwrap_or_default();
    let Some((x, y)) = over.translate_coordinates(host, x, y) else { return };
    let (width, height) = if at.is_some() { (1, 1) } else { (over.width(), over.height()) };
    let few = lines.len() <= 15;
    let actions = gio::SimpleActionGroup::new();
    let menu = gtk4::PopoverMenu::from_model(Some(&write(lines, &actions)));
    menu.insert_action_group("menu", Some(&actions));
    menu.set_parent(host);
    menu.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, width, height)));
    menu.set_position(gtk4::PositionType::Bottom);
    menu.set_has_arrow(at.is_none());
    if at.is_some() {
        menu.set_halign(gtk4::Align::Start);
    }
    // The place for the text can be a little too low for a few lines, and the last one is cut off then.
    if few {
        if let Some(scrolled) = inside::<gtk4::ScrolledWindow>(menu.upcast_ref()) {
            scrolled.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Never);
        }
    }
    // What the button says about itself would cover the menu that is open.
    let had_tip = over.has_tooltip();
    over.set_has_tooltip(false);
    let over = over.upcast_ref::<gtk4::Widget>().downgrade();
    // GTK gives the keyboard to the first control of the window when the menu goes, and not back to the one that had it.
    let before = host.root().and_then(|root| gtk4::prelude::RootExt::focus(&root)).map(|widget| widget.downgrade());
    // What was chosen runs after the menu closes, and needs it until then.
    menu.connect_closed(move |menu| {
        if let Some(over) = over.upgrade() {
            over.set_has_tooltip(had_tip);
        }
        if let (Some(root), Some(before)) = (menu.root(), before.as_ref().and_then(|widget| widget.upgrade())) {
            let now = gtk4::prelude::RootExt::focus(&root);
            if before.is_mapped() && now.is_none_or(|now| now == *menu || now.is_ancestor(menu)) {
                gtk4::prelude::RootExt::set_focus(&root, Some(&before));
            }
        }
        let menu = menu.clone();
        glib::timeout_add_local_once(std::time::Duration::ZERO, move || menu.unparent());
    });
    menu.popup();
}

/// Calls `open` after a right click with its place, and after the menu key without one.
pub fn when_asked(widget: &impl IsA<gtk4::Widget>, open: impl Fn(Option<(f64, f64)>) + Clone + 'static) {
    let click = gtk4::GestureClick::builder().button(gdk::BUTTON_SECONDARY).build();
    let of_click = open.clone();
    click.connect_pressed(move |click, _, x, y| {
        click.set_state(gtk4::EventSequenceState::Claimed);
        of_click(Some((x, y)));
    });
    widget.add_controller(click);
    let keys = gtk4::EventControllerKey::new();
    keys.connect_key_pressed(move |_, key, _, state| {
        let asks = key == gdk::Key::Menu || key == gdk::Key::F10 && state.contains(gdk::ModifierType::SHIFT_MASK);
        if asks {
            open(None);
        }
        if asks { glib::Propagation::Stop } else { glib::Propagation::Proceed }
    });
    widget.add_controller(keys);
}
