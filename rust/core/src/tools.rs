//! The tools on the capture bar, in the order and with the names of `ToolDef.cs`. The names are in the settings file.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A way to choose what is captured, or something to read from the screen.
    Capture,
    Drawing,
    /// Starts something else and closes the bar.
    Action,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tool {
    pub id: &'static str,
    /// English, which is also the key for its translation.
    pub label: &'static str,
    pub kind: Kind,
    /// Tools that do similar things are next to each other, with a gap between these sections.
    pub section: u8,
}

const fn tool(id: &'static str, label: &'static str, kind: Kind, section: u8) -> Tool {
    Tool { id, label, kind, section }
}

use Kind::{Action, Capture, Drawing};

/// Sorted by section.
pub const ALL: [Tool; 29] = [
    tool("select", "Select", Drawing, 0),
    tool("rect", "Rectangle select", Capture, 1),
    tool("center", "Center select", Capture, 1),
    tool("free", "Freeform select", Capture, 1),
    tool("_fullscreen", "Fullscreen capture", Action, 1),
    tool("_activeWindow", "Active window", Action, 1),
    tool("_scrollCapture", "Scroll capture", Action, 1),
    tool("_record", "Record", Action, 1),
    tool("ocr", "OCR", Capture, 2),
    tool("picker", "Color picker", Capture, 2),
    tool("scan", "QR/Barcode", Capture, 2),
    tool("sticker", "Sticker", Capture, 2),
    tool("arrow", "Arrow", Drawing, 11),
    tool("curvedArrow", "Curved arrow", Drawing, 11),
    tool("line", "Line", Drawing, 11),
    tool("rectShape", "Rectangle", Drawing, 11),
    tool("circleShape", "Circle", Drawing, 11),
    tool("draw", "Draw", Drawing, 11),
    tool("text", "Text", Drawing, 12),
    tool("step", "Step number", Drawing, 12),
    tool("emoji", "Emoji", Drawing, 12),
    tool("highlight", "Highlight", Drawing, 12),
    tool("blackout", "Black out", Drawing, 13),
    tool("blur", "Blur", Drawing, 13),
    tool("spotlight", "Spotlight", Drawing, 13),
    tool("magnifier", "Magnifier", Drawing, 13),
    tool("eraser", "Eraser", Drawing, 14),
    tool("cutout", "Cut out", Drawing, 14),
    tool("ruler", "Ruler", Drawing, 14),
];

pub const PINNED: [&str; 13] = [
    "select", "rect", "free", "_scrollCapture", "_record", "ocr", "picker", "scan", "sticker", "arrow", "rectShape",
    "text", "blackout",
];

pub fn icon_of(id: &str) -> &str {
    id.strip_prefix('_').unwrap_or(id)
}

/// The tools that are turned on, in the order the user put them. `None` is how it is when they never changed it.
pub fn arrange(order: Option<&[String]>, enabled: Option<&[String]>) -> Vec<Tool> {
    let has = |list: &[String], id: &str| list.iter().any(|i| i.eq_ignore_ascii_case(id));
    // Actions are always there: only pinning puts them on the bar or behind "more".
    let is_on = |t: &Tool| t.kind == Kind::Action || enabled.is_none_or(|list| has(list, t.id));
    let place = |t: &Tool| order.unwrap_or(&[]).iter().position(|i| i.eq_ignore_ascii_case(t.id)).unwrap_or(usize::MAX);
    let mut tools: Vec<Tool> = ALL.into_iter().filter(is_on).collect();
    // Select comes first, wherever it was put.
    tools.sort_by_key(|t| (t.id != "select", place(t)));
    tools
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_are_sorted_and_have_icons() {
        assert!(ALL.is_sorted_by_key(|t| t.section));
        for t in ALL {
            assert!(crate::icons::outline(icon_of(t.id), false).is_some(), "{}", t.id);
        }
        assert!(PINNED.iter().all(|id| ALL.iter().any(|t| t.id == *id)));
    }

    #[test]
    fn keeps_the_order_of_the_user_and_puts_new_tools_last() {
        assert_eq!(arrange(None, None), ALL);
        let list = |ids: &[&str]| ids.iter().map(|i| i.to_string()).collect::<Vec<_>>();
        let tools = arrange(Some(&list(&["OCR", "gone", "select", "rect"])), Some(&list(&["rect", "ocr", "select", "blur"])));
        let ids: Vec<&str> = tools.iter().map(|t| t.id).collect();
        assert_eq!(ids, ["select", "ocr", "rect", "_fullscreen", "_activeWindow", "_scrollCapture", "_record", "blur"]);
    }
}
