//! Where the buttons of a preview are, on a small picture of one.

use crate::look::{describe, label, own_icon, soon, stop_with_escape, tip};
use crate::sizes::nearest;
use crate::window::{with, Window};
use gtk4::prelude::*;
use gtk4::{gdk, glib};
use oddsnap_core::preview_buttons::{Button, Slot};
use oddsnap_languages::Texts;
use oddsnap_pages::{words, PreviewButton, Values, BUTTONS, DRAG_HERE, DROP_HERE, SPOTS};

/// In the same proportions as a real one.
const PREVIEW: (i32, i32) = (320, 180);

type Made = Vec<(usize, gtk4::Button)>;

/// The number of a button in `BUTTONS`, while it is dragged.
#[derive(Clone, Copy, glib::Boxed)]
#[boxed_type(name = "OddSnapDraggedButton")]
struct Dragged(u32);

/// Everything that both lists show.
pub fn key(values: &Values, picked: Option<Button>) -> String {
    let places = BUTTONS.iter().map(|b| values.button_place(b.button)).collect::<Vec<_>>();
    format!("{places:?} {picked:?}")
}

/// What a screen reader says about a button. It gets the keyboard again when it is picked, so that is heard at once.
fn help(button: &PreviewButton, picked: Option<Button>, texts: &Texts) -> String {
    if picked == Some(button.button) {
        texts.format(words::SELECTED, &[(&*texts.translate(button.label)).into()])
    } else {
        texts.translate(words::CHOOSE_SPOT).into_owned()
    }
}

fn number_of(button: Button) -> usize {
    BUTTONS.iter().position(|b| b.button == button).unwrap_or(0)
}

/// A click picks it, and it can be dragged.
fn listen(element: &gtk4::Button, button: Button) {
    element.connect_clicked(move |_| with(|window| window.pick(button)));
    let drag = gtk4::DragSource::builder().actions(gdk::DragAction::MOVE).build();
    drag.connect_prepare(move |_, _, _| Some(gdk::ContentProvider::for_value(&Dragged(number_of(button) as u32).to_value())));
    drag.connect_drag_begin(|drag, _| {
        drag.set_icon(Some(&gtk4::WidgetPaintable::new(drag.widget().as_ref())), 16, 16);
    });
    stop_with_escape(&drag);
    element.add_controller(drag);
}

/// `slot` says where a button goes that is let go here. None takes it off the preview.
fn take_buttons(place: &impl IsA<gtk4::Widget>, slot: impl Fn(f64, f64) -> Option<Slot> + 'static) {
    let drop = gtk4::DropTarget::new(Dragged::static_type(), gdk::DragAction::MOVE);
    drop.connect_enter(|drop, _, _| {
        if let Some(place) = drop.widget() {
            place.add_css_class("oddsnap-drop");
        }
        gdk::DragAction::MOVE
    });
    drop.connect_leave(|drop| {
        if let Some(place) = drop.widget() {
            place.remove_css_class("oddsnap-drop");
        }
    });
    drop.connect_drop(move |_, what, x, y| {
        let Some(button) = what.get::<Dragged>().ok().and_then(|Dragged(n)| BUTTONS.get(n as usize)).map(|b| b.button) else { return false };
        let slot = slot(x, y);
        // The button has to stay until GTK is done with the drag.
        soon(move || with(|window| window.put(button, slot)));
        true
    });
    place.add_controller(drop);
}

impl Window {
    /// A small preview with its buttons. While one is picked, the free places are there too.
    pub fn make_preview(&self, to: &gtk4::Box, texts: &Texts) -> Made {
        let (scale, picked) = (self.scale(), self.picked.get());
        let preview = gtk4::Fixed::builder().halign(gtk4::Align::Center).build();
        preview.set_direction(gtk4::TextDirection::Ltr);
        preview.set_size_request(scale.of(PREVIEW.0), scale.of(PREVIEW.1));
        preview.add_css_class("oddsnap-preview");
        let mut made = Vec::new();
        for (slot, place) in &SPOTS {
            let (x, y) = slot.place(PREVIEW.0, PREVIEW.1);
            let there = BUTTONS.iter().find(|b| self.values().button_place(b.button) == Some(*slot));
            let element = gtk4::Button::builder().width_request(scale.of(32)).height_request(scale.of(32)).build();
            element.add_css_class("oddsnap-spot");
            let (name, help) = match there {
                Some(b) => {
                    element.set_child(Some(&own_icon(b.button.icon(), scale.of(16))));
                    if picked == Some(b.button) {
                        element.add_css_class("oddsnap-picked");
                    }
                    listen(&element, b.button);
                    made.push((number_of(b.button), element.clone()));
                    (texts.format(words::BUTTON, &[(&*texts.translate(b.label)).into()]), help(b, picked, texts))
                }
                None if picked.is_some() => {
                    element.set_opacity(0.6);
                    let slot = *slot;
                    element.connect_clicked(move |_| with(|window| window.put_picked(Some(slot))));
                    (texts.format(words::SPOT, &[(&*texts.translate(place)).into()]), String::new())
                }
                None => continue,
            };
            tip(&element, &name);
            describe(&element, &name, &help);
            preview.put(&element, scale.of(x).into(), scale.of(y).into());
        }
        take_buttons(&preview, move |x, y| Some(nearest(x / scale.times(), y / scale.times(), PREVIEW)));
        to.append(&preview);
        made
    }

    /// The buttons that are not on a preview.
    pub fn make_unused(&self, to: &gtk4::Box, texts: &Texts) -> Made {
        let (scale, picked) = (self.scale(), self.picked.get());
        let place = gtk4::Box::new(gtk4::Orientation::Vertical, scale.of(6));
        place.set_height_request(scale.of(40));
        let unused: Vec<_> = BUTTONS.iter().filter(|b| self.values().button_place(b.button).is_none()).collect();
        if picked.is_some_and(|picked| unused.iter().all(|b| b.button != picked)) {
            let off = gtk4::Button::with_label(&texts.translate(DROP_HERE));
            off.connect_clicked(|_| with(|window| window.put_picked(None)));
            place.append(&off);
        } else if unused.is_empty() {
            place.append(&label(&texts.translate(DRAG_HERE), &["dim-label"]));
        }
        let all = gtk4::FlowBox::builder().selection_mode(gtk4::SelectionMode::None).homogeneous(true).row_spacing(4).column_spacing(4).build();
        let mut made = Vec::new();
        for b in unused {
            let name = texts.translate(b.label);
            let line = gtk4::Box::new(gtk4::Orientation::Horizontal, scale.of(8));
            line.append(&own_icon(b.button.icon(), scale.of(16)));
            line.append(&label(&name, &["caption"]));
            let element = gtk4::Button::builder().child(&line).build();
            if picked == Some(b.button) {
                element.add_css_class("oddsnap-picked");
            }
            describe(&element, &texts.format(words::NOT_SHOWN, &[(&*name).into()]), &help(b, picked, texts));
            listen(&element, b.button);
            all.insert(&element, -1);
            if let Some(cell) = element.parent() {
                cell.set_focusable(false);
            }
            made.push((number_of(b.button), element));
        }
        place.append(&all);
        take_buttons(&place, |_, _| None);
        to.append(&place);
        made
    }

    /// The next click then says where it goes.
    fn pick(&self, button: Button) {
        match self.picked.take() {
            Some(picked) if picked == button => {}
            Some(picked) => {
                let slot = self.values().button_place(button);
                match slot {
                    Some(slot) => return self.put(picked, Some(slot)),
                    None => self.picked.set(Some(button)),
                }
            }
            None => self.picked.set(Some(button)),
        }
        self.refresh();
        self.focus_button(button);
    }

    /// `None` takes it off the preview.
    fn put(&self, button: Button, slot: Option<Slot>) {
        self.picked.set(None);
        self.change(|values| {
            match slot {
                Some(slot) => values.place_button(button, slot),
                None => values.show_button(button, false),
            }
            true
        });
        self.focus_button(button);
    }

    fn put_picked(&self, slot: Option<Slot>) {
        if let Some(button) = self.picked.get() {
            self.put(button, slot);
        }
    }

    fn focus_button(&self, button: Button) {
        let lists: Vec<_> = self.lists.borrow().values().cloned().collect();
        let element = lists.iter().flat_map(|list| &list.buttons).find(|(n, _)| *n == number_of(button));
        if let Some((_, element)) = element {
            element.grab_focus();
        }
    }
}
