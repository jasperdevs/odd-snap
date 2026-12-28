//! Where the buttons of a preview are. The rules of `ToastButtonLayout.cs`: no two that are shown share a place.

use crate::values::put;
use crate::Values;
use oddsnap_core::preview_buttons::{Button, Slot};
use serde_json::{json, Map, Value};

const SLOTS: [Slot; 10] = [
    Slot::TopLeft,
    Slot::TopInnerLeft,
    Slot::TopInnerRight,
    Slot::TopRight,
    Slot::BottomLeft,
    Slot::BottomInnerLeft,
    Slot::BottomInnerRight,
    Slot::BottomRight,
    Slot::TopCenter,
    Slot::BottomCenter,
];

pub struct PreviewButton {
    pub button: Button,
    pub label: &'static str,
    /// In the settings file.
    name: &'static str,
    /// It only has a place while it is shown.
    extra: bool,
}

const fn button(button: Button, name: &'static str, label: &'static str, extra: bool) -> PreviewButton {
    PreviewButton { button, label, name, extra }
}

/// In the order of the enum in C#, which decides who is found first.
pub const BUTTONS: [PreviewButton; 17] = [
    button(Button::Close, "Close", "Close", false),
    button(Button::Pin, "Pin", "Keep open", false),
    button(Button::Save, "Save", "Save", false),
    button(Button::Copy, "Copy", "Copy", false),
    button(Button::Office, "Office", "Office export", false),
    button(Button::Ai, "AiRedirect", "AI redirect", false),
    button(Button::Delete, "Delete", "Delete", false),
    button(Button::Share, "Share", "Share", false),
    button(Button::Edit, "Edit", "Edit", false),
    button(Button::Float, "Float", "Pin on top", false),
    button(Button::Upload, "Upload", "Upload", true),
    button(Button::Folder, "Folder", "Show in folder", true),
    button(Button::CopyText, "CopyText", "Copy text", true),
    button(Button::Print, "Print", "Print", true),
    button(Button::Smaller, "Smaller", "Make smaller", true),
    button(Button::CopyPath, "CopyPath", "Copy file path", true),
    button(Button::Pdf, "Pdf", "Save as PDF", true),
];

/// In the list of unused buttons: while there are none, and while one is dragged over it.
pub const DRAG_HERE: &str = "Drag a button here to take it off the preview.";
pub const DROP_HERE: &str = "Drop to take it off";

/// Where a button can be, in the order that the keyboard goes through them, with the text for "{0} spot".
pub const SPOTS: [(Slot, &str); 10] = [
    (Slot::TopLeft, "top-left"),
    (Slot::TopInnerLeft, "top inner-left"),
    (Slot::TopCenter, "top center"),
    (Slot::TopInnerRight, "top inner-right"),
    (Slot::TopRight, "top-right"),
    (Slot::BottomLeft, "bottom-left"),
    (Slot::BottomInnerLeft, "bottom inner-left"),
    (Slot::BottomCenter, "bottom center"),
    (Slot::BottomInnerRight, "bottom inner-right"),
    (Slot::BottomRight, "bottom-right"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Layout([(bool, i64); 17]);

impl Layout {
    fn read(settings: &Value) -> Self {
        Self(BUTTONS.map(|b| {
            if b.extra {
                let slot = settings["Extra"][b.name].as_i64();
                return (slot.is_some(), slot.unwrap_or(Slot::BottomInnerLeft as i64));
            }
            (settings[format!("Show{}", b.name)] == true, settings[format!("{}Slot", b.name)].as_i64().unwrap_or(-1))
        }))
    }

    fn write(&self, settings: &mut Value) {
        let mut extra = settings["Extra"].as_object().cloned().unwrap_or_default();
        for (b, (shown, slot)) in BUTTONS.iter().zip(self.0) {
            if !b.extra {
                settings[format!("Show{}", b.name)] = json!(shown);
                settings[format!("{}Slot", b.name)] = json!(slot);
            } else if shown {
                extra.insert(b.name.to_owned(), json!(slot));
            } else {
                extra.remove(b.name);
            }
        }
        settings["Extra"] = extra.into();
    }

    fn shown_at(&self, slot: i64) -> Option<usize> {
        self.0.iter().position(|b| *b == (true, slot))
    }

    fn free(&self) -> Option<i64> {
        (0..SLOTS.len() as i64).find(|slot| self.shown_at(*slot).is_none())
    }

    fn show(&mut self, b: usize, show: bool) {
        if show && !self.0[b].0 {
            let own = Some(self.0[b].1).filter(|own| !BUTTONS[b].extra && self.shown_at(*own).is_none());
            let last = if BUTTONS[b].extra { Slot::BottomCenter as i64 } else { self.0[b].1 };
            let slot = own.or_else(|| self.free()).unwrap_or(last);
            self.place(b, slot);
        }
        self.0[b].0 = show;
    }

    /// What is there trades places with it, goes to a free place, or is hidden when there is none.
    fn place(&mut self, b: usize, slot: i64) {
        let (was_shown, from) = self.0[b];
        if let Some(other) = self.shown_at(slot).filter(|other| *other != b) {
            match if was_shown { Some(from) } else { self.free() } {
                Some(to) => self.go(other, to),
                None => self.0[other].0 = false,
            }
        }
        self.go(b, slot);
        self.0[b].0 = true;
    }

    /// Buttons that are hidden keep a place of their own too, except the extra ones.
    fn go(&mut self, b: usize, slot: i64) {
        let from = self.0[b].1;
        let other = (0..BUTTONS.len()).find(|i| !BUTTONS[*i].extra && self.0[*i].1 == slot && *i != b);
        if let Some(other) = other.filter(|_| !BUTTONS[b].extra) {
            self.0[other].1 = from;
        }
        self.0[b].1 = slot;
    }
}

/// Gives every button its own place. The first one that asks for a place gets it.
pub fn clean(all: &mut Map<String, Value>) {
    use Slot::*;
    // Share, edit and the pin are last, so in a file from before them every button stays where it was.
    let order = [
        (0, TopRight),
        (1, TopLeft),
        (2, BottomRight),
        (4, TopInnerLeft),
        (5, BottomLeft),
        (6, BottomInnerRight),
        (3, BottomInnerLeft),
        (7, BottomInnerRight),
        (8, BottomCenter),
        (9, TopCenter),
    ];
    let mut layout = Layout::read(&all["ToastButtons"]);
    let mut left: Vec<i64> = (0..SLOTS.len() as i64).collect();
    for (b, usual) in order {
        let wanted = [layout.0[b].1, usual as i64].into_iter().find(|slot| left.contains(slot));
        let slot = wanted.unwrap_or(left[0]);
        left.retain(|l| *l != slot);
        layout.0[b].1 = slot;
    }
    for b in 10..BUTTONS.len() {
        let (shown, slot) = std::mem::replace(&mut layout.0[b], (false, Slot::BottomInnerLeft as i64));
        if shown && (0..SLOTS.len() as i64).contains(&slot) && layout.shown_at(slot).is_none() {
            layout.0[b] = (true, slot);
        }
    }
    let mut settings = all["ToastButtons"].take();
    layout.write(&mut settings);
    put(all, "ToastButtons", settings);
}

impl Values {
    /// Where a button is, or `None` while it is not on previews.
    pub fn button_place(&self, button: Button) -> Option<Slot> {
        let (shown, slot) = Layout::read(self.get("ToastButtons")).0[button as usize];
        SLOTS.get(slot as usize).copied().filter(|_| shown)
    }

    pub fn show_button(&mut self, button: Button, show: bool) {
        self.edit_buttons(|layout| layout.show(button as usize, show));
    }

    /// Shows a button there. What was there trades places with it.
    pub fn place_button(&mut self, button: Button, slot: Slot) {
        self.edit_buttons(|layout| layout.place(button as usize, slot as i64));
    }

    pub fn reset_buttons(&mut self) {
        self.reset_object("ToastButtons");
    }

    fn edit_buttons(&mut self, edit: impl FnOnce(&mut Layout)) {
        let mut settings = self.get("ToastButtons").clone();
        let mut layout = Layout::read(&settings);
        edit(&mut layout);
        layout.write(&mut settings);
        self.replace("ToastButtons", settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::tests::from;

    fn no_overlap(values: &Values) {
        let mut slots: Vec<_> = BUTTONS.iter().filter_map(|b| values.button_place(b.button)).map(|s| s as i64).collect();
        let count = slots.len();
        slots.sort_unstable();
        slots.dedup();
        assert_eq!(slots.len(), count);
    }

    #[test]
    fn the_table_is_in_the_order_of_the_buttons() {
        assert!(BUTTONS.iter().enumerate().all(|(i, b)| b.button as usize == i && b.extra == (i > 9)));
        assert!(SLOTS.iter().enumerate().all(|(i, s)| *s as usize == i));
    }

    #[test]
    fn trades_places_then_uses_free_ones_then_hides() {
        let mut values = from("{}");
        values.place_button(Button::Pin, Slot::TopRight);
        assert_eq!(
            (values.button_place(Button::Pin), values.button_place(Button::Close)),
            (Some(Slot::TopRight), Some(Slot::TopLeft))
        );
        values.reset_buttons();
        values.place_button(Button::Save, Slot::TopInnerRight);
        assert_eq!(values.button_place(Button::Close), Some(Slot::TopRight));

        values.reset_buttons();
        values.place_button(Button::Upload, Slot::BottomRight);
        assert_eq!(values.button_place(Button::Upload), Some(Slot::BottomRight));
        assert!(values.button_place(Button::Save).is_some());
        values.place_button(Button::Upload, Slot::TopRight);
        assert_eq!(values.button_place(Button::Close), Some(Slot::BottomRight));
        for b in &BUTTONS {
            values.show_button(b.button, true);
        }
        no_overlap(&values);
        values.place_button(Button::Print, Slot::TopLeft);
        assert_eq!(values.button_place(Button::Print), Some(Slot::TopLeft));
        no_overlap(&values);
    }

    #[test]
    fn shows_and_hides_every_button_and_never_overlaps() {
        let mut values = from("{}");
        for b in &BUTTONS {
            for show in [true, false] {
                values.show_button(b.button, show);
                assert_eq!(values.button_place(b.button).is_some(), show);
            }
        }
        let mut random = 7u32;
        let mut next = |end: u32| {
            random = random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (random >> 16) % end
        };
        for _ in 0..2000 {
            let b = BUTTONS[next(17) as usize].button;
            if next(3) == 0 {
                values.show_button(b, next(2) == 0);
            } else {
                values.place_button(b, SLOTS[next(10) as usize]);
            }
            no_overlap(&values);
        }
        // What was written is what is read again.
        let again = from(&serde_json::to_string(&json!({ "ToastButtons": values.get("ToastButtons") })).unwrap());
        for b in &BUTTONS {
            assert_eq!(again.button_place(b.button), values.button_place(b.button));
        }
    }

    #[test]
    fn repairs_places() {
        let slots = |values: &Values, names: &[&str]| {
            names.iter().map(|n| values.int(&format!("ToastButtons.{n}Slot"))).collect::<Vec<_>>()
        };
        assert_eq!(slots(&from("{}"), &["AiRedirect", "Delete", "Copy", "Share"]), [4, 2, 5, 6]);
        // From before there was a share button.
        let old = from(
            r#"{"ToastButtons":{"CloseSlot":3,"PinSlot":0,"SaveSlot":7,"CopySlot":6,"OfficeSlot":2,"AiRedirectSlot":4,"DeleteSlot":5}}"#,
        );
        assert_eq!(slots(&old, &["Copy", "Office", "Delete", "Share"]), [6, 2, 5, 1]);
        let same = from(
            r#"{"ToastButtons":{"CloseSlot":3,"PinSlot":3,"SaveSlot":3,"CopySlot":3,"OfficeSlot":3,"AiRedirectSlot":3,"DeleteSlot":99,
            "Extra":{"Upload":3,"Print":2,"Later":1}}}"#,
        );
        let mut all = slots(&same, &["Close", "Pin", "Save", "Copy", "Office", "AiRedirect", "Delete", "Share", "Edit", "Float"]);
        assert_eq!(all[0], 3);
        all.sort_unstable();
        assert_eq!(all, (0..10).collect::<Vec<_>>());
        assert_eq!(same.get("ToastButtons")["Extra"].get("Upload"), None);
        assert_eq!(same.get("ToastButtons")["Extra"]["Later"], 1);
        no_overlap(&same);
    }
}
