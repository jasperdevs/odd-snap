//! The lists of the Tools page: what is on the toolbar, what is behind More, and what only has a shortcut.

use crate::{List, Values};
use oddsnap_core::tools::{Kind, Tool, ALL, PINNED};
use serde_json::{json, Value};

const fn action(id: &'static str, label: &'static str) -> Tool {
    Tool { id, label, kind: Kind::Action, section: 0 }
}

pub const OTHER_SHORTCUTS: [Tool; 6] = [
    action("_copyOnly", "Copy without saving"),
    action("_recordGif", "Record GIF"),
    action("_lastRegion", "Last captured region"),
    action("_pinLast", "Pin last capture on top"),
    action("_recent", "Recent captures"),
    action("_toolbar", "Show/hide toolbar"),
];

pub fn all() -> impl Iterator<Item = Tool> {
    ALL.into_iter().chain(OTHER_SHORTCUTS)
}

pub fn is_capture_tool(id: &str) -> bool {
    ALL.iter().any(|t| t.id == id && t.kind == Kind::Capture)
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolRow {
    pub tool: Tool,
    /// `None` when it cannot be turned off.
    pub on: Option<bool>,
    /// Modifiers and key. A key of 0 is no shortcut.
    pub shortcut: (u32, u32),
}

/// The place among the other rows for one that is dragged, with its middle here. Each row is where it starts and its height.
pub fn drop_place(others: impl IntoIterator<Item = (f64, f64)>, middle: f64) -> usize {
    others.into_iter().filter(|(top, height)| top + height / 2.0 < middle).count()
}

/// How far a page scrolls in a second while a row is dragged. Faster close to an edge, and not at all away from it.
pub fn drag_scroll(y: f64, height: f64) -> f64 {
    const EDGE: f64 = 56.0;
    const FASTEST: f64 = 900.0;
    if y < EDGE {
        -FASTEST * ((EDGE - y) / EDGE).min(1.0)
    } else {
        FASTEST * ((y - height + EDGE) / EDGE).clamp(0.0, 1.0)
    }
}

impl Values {
    pub fn tool_is_on(&self, id: &str) -> bool {
        self.get("EnabledTools").as_array().is_none_or(|list| list.iter().any(|tool| tool == id))
    }

    /// False, with nothing changed, for the last tool that captures: "Keep at least one capture tool enabled."
    pub fn turn_tool(&mut self, id: &str, on: bool) -> bool {
        let is_tool = |t: &&Tool| t.kind != Kind::Action;
        let mut ids: Vec<&str> = ALL.iter().filter(is_tool).map(|t| t.id).filter(|t| *t != id && self.tool_is_on(t)).collect();
        if on {
            ids.push(id);
        }
        ids.iter().any(|id| is_capture_tool(id)) && self.set("EnabledTools", json!(ids))
    }

    /// The tools on the toolbar, and those behind More.
    pub fn toolbar(&self) -> (Vec<&'static str>, Vec<&'static str>) {
        let list = |key: &str| self.get(key).as_array().map(|list| list.iter().filter_map(Value::as_str).collect::<Vec<_>>());
        let order = list("ToolbarToolOrderIds").unwrap_or_default();
        let pinned = list("ToolbarPinnedToolIds").unwrap_or(PINNED.to_vec());
        let mut ids: Vec<&'static str> = ALL.iter().map(|t| t.id).collect();
        // Select is always on the toolbar, and first.
        ids.sort_by_key(|id| (*id != "select", order.iter().position(|o| o == id).unwrap_or(usize::MAX)));
        ids.into_iter().partition(|id| *id == "select" || pinned.contains(id))
    }

    pub fn set_toolbar(&mut self, toolbar: &[&str], more: &[&str]) {
        self.set("ToolbarPinnedToolIds", json!(toolbar));
        self.set("ToolbarToolOrderIds", json!([toolbar, more].concat()));
    }

    /// Shortcuts and what is turned on stay as they are.
    pub fn reset_toolbar(&mut self) {
        self.set("ToolbarPinnedToolIds", Value::Null);
        self.set("ToolbarToolOrderIds", Value::Null);
    }

    /// Up is -1. False at the end of its list.
    pub fn move_tool(&mut self, id: &str, by: isize) -> bool {
        let (mut toolbar, mut more) = self.toolbar();
        for list in [&mut toolbar, &mut more] {
            let Some(at) = list.iter().position(|i| *i == id) else { continue };
            let Some(to) = at.checked_add_signed(by).filter(|to| *to < list.len()) else { return false };
            list.swap(at, to);
        }
        self.set_toolbar(&toolbar, &more);
        true
    }

    /// Where it was dropped, counted among the others. Select keeps its place, and so does what would come before it.
    pub fn place_tool(&mut self, id: &str, on_toolbar: bool, at: usize) {
        let (mut toolbar, mut more) = self.toolbar();
        let Some(id) = toolbar.iter().chain(&more).copied().find(|other| *other == id && id != "select") else { return };
        toolbar.retain(|other| *other != id);
        more.retain(|other| *other != id);
        let (list, first) = if on_toolbar { (&mut toolbar, 1) } else { (&mut more, 0) };
        list.insert(at.clamp(first, list.len()), id);
        self.set_toolbar(&toolbar, &more);
    }

    /// Puts a tool last on the toolbar, or last behind More.
    pub fn pin_tool(&mut self, id: &str, pin: bool) {
        let (mut toolbar, mut more) = self.toolbar();
        let (from, to) = if pin { (&mut more, &mut toolbar) } else { (&mut toolbar, &mut more) };
        if let Some(at) = from.iter().position(|i| *i == id) {
            to.push(from.remove(at));
            self.set_toolbar(&toolbar, &more);
        }
    }

    pub fn tool_rows(&self, list: List) -> Vec<ToolRow> {
        let (toolbar, more) = self.toolbar();
        let tools: Vec<Tool> = match list {
            List::ToolbarTools => toolbar.iter().filter_map(|id| find(id)).collect(),
            List::MoreTools => more.iter().filter_map(|id| find(id)).collect(),
            List::OtherShortcuts => OTHER_SHORTCUTS.to_vec(),
            List::PreviewButtons | List::UnusedButtons => Vec::new(),
        };
        let row = |tool: Tool| ToolRow {
            tool,
            on: (tool.kind != Kind::Action).then(|| self.tool_is_on(tool.id)),
            shortcut: self.shortcut(tool.id),
        };
        tools.into_iter().map(row).collect()
    }
}

pub fn find(id: &str) -> Option<Tool> {
    all().find(|t| t.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::tests::from;

    #[test]
    fn select_stays_first_and_on_the_toolbar() {
        let values = from(r#"{"ToolbarToolOrderIds":["ocr","rect"],"ToolbarPinnedToolIds":["rect","ocr"]}"#);
        let (toolbar, more) = values.toolbar();
        assert_eq!(toolbar, ["select", "ocr", "rect"]);
        assert_eq!(more.len(), ALL.len() - 3);
        assert_eq!(from("{}").toolbar().0, PINNED);
    }

    #[test]
    fn moves_pins_and_resets() {
        let mut values = from("{}");
        assert!(values.move_tool("rect", 1));
        assert_eq!(values.toolbar().0[..3], ["select", "free", "rect"]);
        assert!(!values.move_tool("blackout", 1));
        values.pin_tool("rect", false);
        assert_eq!(*values.toolbar().1.last().unwrap(), "rect");
        values.pin_tool("blur", true);
        assert_eq!(*values.toolbar().0.last().unwrap(), "blur");
        values.reset_toolbar();
        assert_eq!(values.toolbar().0, PINNED);
    }

    #[test]
    fn a_dragged_tool_finds_its_place_and_scrolls_at_the_edges() {
        let rows = [(0.0, 40.0), (40.0, 40.0), (120.0, 40.0)];
        assert_eq!([-5.0, 21.0, 100.0, 141.0].map(|middle| drop_place(rows, middle)), [0, 1, 2, 3]);
        assert_eq!([-90.0, 0.0, 28.0, 56.0, 200.0, 372.0, 999.0].map(|y| drag_scroll(y, 400.0)), [-900.0, -900.0, -450.0, 0.0, 0.0, 450.0, 900.0]);
    }

    #[test]
    fn a_dropped_tool_lands_where_it_was_let_go() {
        let mut values = from("{}");
        values.place_tool("rect", true, 2);
        assert_eq!(values.toolbar().0[..3], ["select", "free", "rect"]);
        values.place_tool("rect", true, 0);
        assert_eq!(values.toolbar().0[..2], ["select", "rect"]);
        values.place_tool("rect", false, 0);
        assert_eq!(values.toolbar().1[0], "rect");
        values.place_tool("rect", true, 99);
        assert_eq!(*values.toolbar().0.last().unwrap(), "rect");
        let before = values.toolbar();
        values.place_tool("select", false, 0);
        values.place_tool("nothing", false, 0);
        assert_eq!(values.toolbar(), before);
    }

    #[test]
    fn one_tool_that_captures_stays_on() {
        let mut values = from(r#"{"EnabledTools":["rect","arrow"]}"#);
        assert!(!values.turn_tool("rect", false));
        assert!(values.tool_is_on("rect"));
        assert!(values.turn_tool("ocr", true) && values.turn_tool("rect", false));
        assert!(!values.tool_is_on("rect") && values.tool_is_on("arrow"));
        let row = &values.tool_rows(List::OtherShortcuts)[0];
        assert_eq!((row.tool.label, row.on), ("Copy without saving", None));
    }
}
