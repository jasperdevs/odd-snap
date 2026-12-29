//! The menu of the icon in the panel, as com.canonical.dbusmenu gives it to the desktop.

use crate::menu::{Entry, Row};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    /// 0 is the menu itself.
    pub number: i32,
    /// None for a line between groups.
    pub label: Option<String>,
    pub is_off: bool,
    pub is_chosen: bool,
    pub children: Vec<Item>,
    /// What the program calls it.
    pub id: Option<usize>,
}

/// Shortcuts are in brackets, because the desktops only show keys that work while the menu is open. Icons are left out:
/// most desktops draw them in a color that cannot be read on theirs.
fn label(entry: &Entry) -> String {
    // A single _ would underline the next letter.
    let text = entry.text.replace('_', "__");
    if entry.shortcut.is_empty() { text } else { format!("{text}  ({})", entry.shortcut) }
}

pub fn build(rows: &[Row]) -> Item {
    let mut last = 0;
    let mut next = || {
        last += 1;
        last
    };
    let mut children = Vec::new();
    for row in rows {
        let number = next();
        let leaf = |number: i32, entry: &Entry| Item { number, label: Some(label(entry)), is_off: entry.is_off, is_chosen: entry.is_chosen, children: Vec::new(), id: Some(entry.id) };
        children.push(match row {
            Row::Line => Item { number, ..Item::default() },
            Row::Entry(entry) => leaf(number, entry),
            Row::Group(name, entries) => {
                let children = entries.iter().map(|entry| leaf(next(), entry)).collect();
                Item { number, label: Some(name.replace('_', "__")), children, ..Item::default() }
            }
        });
    }
    Item { children, ..Item::default() }
}

impl Item {
    pub fn find(&self, number: i32) -> Option<&Item> {
        if self.number == number { Some(self) } else { self.children.iter().find_map(|child| child.find(number)) }
    }

    /// Whether most of its rows are in Arabic, Hebrew or another language that is written this way.
    pub fn is_right_to_left(&self) -> bool {
        let labels = || self.children.iter().filter_map(|child| child.label.as_deref());
        let count = labels().filter(|label| label.chars().any(|one| ('\u{590}'..='\u{8FF}').contains(&one))).count();
        count * 2 > labels().count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_has_numbers_for_everything() {
        let entry = |id, text: &str, shortcut: &str| Entry { id, text: text.into(), shortcut: shortcut.into(), ..Entry::default() };
        let menu = build(&[
            Row::Entry(entry(7, "Capture", "Alt+Shift+S")),
            Row::Line,
            Row::Group("More".into(), vec![entry(8, "a_b", ""), Entry { is_chosen: true, is_off: true, ..entry(9, "c", "") }]),
            Row::Entry(entry(10, "Quit", "")),
        ]);
        assert_eq!(menu.children.iter().map(|item| item.number).collect::<Vec<_>>(), [1, 2, 3, 6]);
        assert_eq!(menu.find(1).unwrap().label.as_deref(), Some("Capture  (Alt+Shift+S)"));
        assert_eq!(menu.find(2).unwrap().label, None);
        assert_eq!((menu.find(4).unwrap().label.as_deref(), menu.find(4).unwrap().id), (Some("a__b"), Some(8)));
        assert!(menu.find(5).is_some_and(|item| item.is_off && item.is_chosen));
        assert_eq!(menu.find(6).unwrap().id, Some(10));
        assert_eq!(menu.find(7), None);
    }

    #[test]
    fn the_language_says_the_direction() {
        let entry = |text: &str| Row::Entry(Entry { text: text.into(), shortcut: "Alt+S".into(), ..Entry::default() });
        assert!(!build(&[]).is_right_to_left());
        assert!(!build(&[entry("Capture"), Row::Line, entry("Quit")]).is_right_to_left());
        assert!(build(&[entry("\u{627}\u{644}\u{62A}\u{642}\u{627}\u{637}"), Row::Line, entry("\u{62E}\u{631}\u{648}\u{62C}"), entry("OCR")]).is_right_to_left());
    }
}
