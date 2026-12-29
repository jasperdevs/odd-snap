//! Shortcuts, as modifiers (1 Alt, 2 Ctrl, 4 Shift, 8 Win) and a virtual key of Windows, on every system.

use crate::{tools, Question, Values};
use oddsnap_core::tools::Kind;
use serde_json::json;

/// Not a tool, but it has a shortcut too.
pub const AI_REDIRECT: &str = "_aiRedirect";

/// The other tools are together in "ToolHotkeys".
const OWN: [(&str, [&str; 2]); 11] = [
    ("rect", ["HotkeyModifiers", "HotkeyKey"]),
    ("ocr", ["OcrHotkeyModifiers", "OcrHotkeyKey"]),
    ("picker", ["PickerHotkeyModifiers", "PickerHotkeyKey"]),
    ("scan", ["ScanHotkeyModifiers", "ScanHotkeyKey"]),
    ("sticker", ["StickerHotkeyModifiers", "StickerHotkeyKey"]),
    ("center", ["CenterHotkeyModifiers", "CenterHotkeyKey"]),
    ("_fullscreen", ["FullscreenHotkeyModifiers", "FullscreenHotkeyKey"]),
    ("_activeWindow", ["ActiveWindowHotkeyModifiers", "ActiveWindowHotkeyKey"]),
    ("_scrollCapture", ["ScrollCaptureHotkeyModifiers", "ScrollCaptureHotkeyKey"]),
    ("_record", ["GifHotkeyModifiers", "GifHotkeyKey"]),
    (AI_REDIRECT, ["AiRedirectHotkeyModifiers", "AiRedirectHotkeyKey"]),
];

/// 1 to 9, 0 and the keys after it. Not in the order of the toolbar: people know these.
const DRAWING: [(&str, u32); 15] = [
    ("select", 0x31),
    ("arrow", 0x32),
    ("curvedArrow", 0x33),
    ("text", 0x34),
    ("highlight", 0x35),
    ("blur", 0x36),
    ("step", 0x37),
    ("draw", 0x38),
    ("line", 0x39),
    ("ruler", 0x30),
    ("magnifier", 0xBD),
    ("rectShape", 0xBB),
    ("circleShape", 0xDB),
    ("emoji", 0xDD),
    ("eraser", 0xDC),
];

pub const NEEDS_MODIFIER: (&str, &str) =
    ("Hotkey needs a modifier", "Use Ctrl, Alt, Shift, or Win with this key. Print Screen and F1-F24 can be used by themselves.");

/// {0} is the shortcut.
pub const FUNCTION_KEY: Question = Question {
    title: "Use a function key by itself?",
    text: "{0} may already be used by Windows, a game, or another app. OddSnap can only capture it while no other app has reserved it.\n\nUse it anyway?",
    yes: "Use hotkey",
    no: "Cancel",
};

/// {0} is the shortcut, {1} what has it now.
pub const REPLACE: Question =
    Question { title: "Hotkey conflict", text: "{0} is already used by \"{1}\".\n\nReplace it?", yes: "Replace", no: "Cancel" };

pub fn keys_of(tool: &str) -> Option<[&'static str; 2]> {
    OWN.iter().find(|(id, _)| *id == tool).map(|(_, keys)| *keys)
}

pub fn own_keys() -> impl Iterator<Item = [&'static str; 2]> {
    OWN.iter().map(|(_, keys)| *keys).chain([["RulerHotkeyModifiers", "RulerHotkeyKey"]])
}

/// The whole system would lose this key. Print Screen, Scroll Lock, Pause and F1 to F24 are fine alone.
/// Tab with or without Shift moves between controls.
pub fn needs_modifier(modifiers: u32, key: u32) -> bool {
    let is_tab = key == 0x09 && matches!(modifiers, 0 | 4);
    let alone = matches!(key, 0 | 0x2C | 0x91 | 0x13) || is_lone_function_key(modifiers, key);
    is_tab || modifiers == 0 && !alone
}

pub fn is_lone_function_key(modifiers: u32, key: u32) -> bool {
    modifiers == 0 && (0x70..=0x87).contains(&key)
}

impl Values {
    /// Modifiers and key. A key of 0 is no shortcut.
    pub fn shortcut(&self, tool: &str) -> (u32, u32) {
        if let Some([modifiers, key]) = keys_of(tool) {
            return (self.int(modifiers) as u32, self.int(key) as u32);
        }
        if let Some([modifiers, key, ..]) = self.get("ToolHotkeys")[tool].as_array().map(Vec::as_slice) {
            return (modifiers.as_u64().unwrap_or(0) as u32, key.as_u64().unwrap_or(0) as u32);
        }
        let usual = DRAWING.iter().find(|(id, _)| *id == tool);
        (0, usual.filter(|_| self.tool_is_on(tool)).map_or(0, |(_, key)| *key))
    }

    /// Its shortcut in every program. Drawing tools also have keys that only count while capturing: the ruler's 0 must not be
    /// taken from the whole system.
    pub fn shortcut_everywhere(&self, command: &str) -> (u32, u32) {
        let (modifiers, key) = match command {
            "ruler" => (self.int("RulerHotkeyModifiers") as u32, self.int("RulerHotkeyKey") as u32),
            _ => self.shortcut(command),
        };
        if needs_modifier(modifiers, key) { (0, 0) } else { (modifiers, key) }
    }

    /// 0 and 0 takes the shortcut away.
    pub fn set_shortcut(&mut self, tool: &str, modifiers: u32, key: u32) {
        if let Some([modifiers_key, key_key]) = keys_of(tool) {
            self.set(modifiers_key, json!(modifiers));
            self.set(key_key, json!(key));
        } else if tools::find(tool).is_some() {
            let mut all = self.get("ToolHotkeys").as_object().cloned().unwrap_or_default();
            all.insert(tool.to_owned(), json!([modifiers, key]));
            self.set("ToolHotkeys", all.into());
        }
    }

    /// Drawing tools only listen while capturing, so any key is fine for them.
    pub fn can_be_shortcut(&self, tool: &str, modifiers: u32, key: u32) -> bool {
        tools::find(tool).is_some_and(|t| t.kind == Kind::Drawing) || !needs_modifier(modifiers, key)
    }

    /// What else has this shortcut: its id and its name in English.
    pub fn shortcut_owner(&self, except: &str, modifiers: u32, key: u32) -> Option<(&'static str, &'static str)> {
        let all = tools::all().map(|t| (t.id, t.label)).chain([(AI_REDIRECT, "AI Redirect")]);
        // The AI shortcut may be the same as that of a drawing tool, which is only used while capturing.
        let counts = |id: &str| except != AI_REDIRECT || tools::find(id).is_none_or(|t| t.kind != Kind::Drawing);
        all.filter(|(id, _)| key != 0 && *id != except && counts(id)).find(|(id, _)| self.shortcut(id) == (modifiers, key))
    }

    /// The drawing tool of a key that was pressed while capturing.
    pub fn drawing_tool(&self, modifiers: u32, key: u32, visible: impl Fn(&str) -> bool) -> Option<&'static str> {
        let mut drawing = tools::all().filter(|t| t.kind == Kind::Drawing && visible(t.id)).map(|t| t.id);
        drawing.find(|id| key != 0 && self.shortcut(id) == (modifiers, key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::tests::from;

    #[test]
    fn no_plain_key_is_taken_from_other_programs() {
        assert_eq!(from("{}").shortcut_everywhere("ruler"), (0, 0));
        assert_eq!(from("{}").shortcut_everywhere("rect"), (5, 'S' as u32));
        assert_eq!(from(r#"{"RulerHotkeyModifiers":5,"RulerHotkeyKey":77}"#).shortcut_everywhere("ruler"), (5, 77));
        assert_eq!(from(r#"{"PickerHotkeyModifiers":0,"PickerHotkeyKey":65}"#).shortcut_everywhere("picker"), (0, 0));
        assert_eq!(from(r#"{"PickerHotkeyModifiers":0,"PickerHotkeyKey":112}"#).shortcut_everywhere("picker"), (0, 112));
    }

    #[test]
    fn usual_shortcuts() {
        let values = from("{}");
        for (tool, key) in [("rect", 'S'), ("ocr", 'T'), ("picker", 'C'), ("_record", 'R')] {
            assert_eq!(values.shortcut(tool), (5, key as u32), "{tool}");
        }
        for (tool, key) in [("select", 0x31), ("arrow", 0x32), ("ruler", 0x30), ("magnifier", 0xBD), ("eraser", 0xDC)] {
            assert_eq!(values.shortcut(tool), (0, key), "{tool}");
        }
        for tool in [
            "scan",
            "sticker",
            "center",
            "_fullscreen",
            "_activeWindow",
            "_scrollCapture",
            "_pinLast",
            "_recent",
            "_copyOnly",
            "_lastRegion",
            "cutout",
            "none",
        ] {
            assert_eq!(values.shortcut(tool), (0, 0), "{tool}");
        }
    }

    #[test]
    fn saved_shortcuts_stay_when_the_usual_ones_change() {
        let values = from(
            r#"{"HotkeyModifiers":1,"HotkeyKey":192,"OcrHotkeyModifiers":5,"OcrHotkeyKey":192,"PickerHotkeyModifiers":1,
            "PickerHotkeyKey":67,"GifHotkeyModifiers":0,"GifHotkeyKey":0}"#,
        );
        let all = ["rect", "ocr", "picker", "_record"].map(|tool| values.shortcut(tool));
        assert_eq!(all, [(1, 0xC0), (5, 0xC0), (1, 0x43), (0, 0)]);
    }

    #[test]
    fn a_shortcut_goes_where_it_belongs() {
        let mut values = from("{}");
        values.set_shortcut("rect", 2, 0x41);
        assert_eq!((values.int("HotkeyModifiers"), values.int("HotkeyKey")), (2, 0x41));
        values.set_shortcut("arrow", 4, 0x46);
        assert_eq!(values.get("ToolHotkeys").to_string(), r#"{"arrow":[4,70]}"#);
        values.set_shortcut("arrow", 0, 0);
        assert_eq!(values.shortcut("arrow"), (0, 0));
        assert_eq!(from(r#"{"EnabledTools":["rect"]}"#).shortcut("arrow"), (0, 0));
    }

    #[test]
    fn finds_the_drawing_tool_of_a_key() {
        let values = from("{}");
        assert_eq!(values.drawing_tool(0, 0x31, |_| true), Some("select"));
        assert_eq!(values.drawing_tool(0, 0xDC, |_| true), Some("eraser"));
        assert_eq!(values.drawing_tool(0, 0, |_| true), None);
        assert_eq!(values.drawing_tool(0, 0x31, |id| id == "arrow"), None);
        assert_eq!(values.drawing_tool(5, 'S' as u32, |_| true), None);
    }

    #[test]
    fn keys_that_need_a_modifier() {
        for (modifiers, key, needs) in [
            (0, 0x41, true),
            (0, 0x09, true),
            (4, 0x09, true),
            (1, 0x09, false),
            (0, 0, false),
            (0, 0x2C, false),
            (0, 0x91, false),
            (0, 0x13, false),
            (0, 0x70, false),
            (0, 0x87, false),
            (0, 0x88, true),
            (4, 0x41, false),
        ] {
            assert_eq!(needs_modifier(modifiers, key), needs, "{modifiers} {key:x}");
        }
        assert!(is_lone_function_key(0, 0x70) && !is_lone_function_key(1, 0x70) && !is_lone_function_key(0, 0x6F));
        assert!(from("{}").can_be_shortcut("arrow", 0, 0x41) && !from("{}").can_be_shortcut("_record", 0, 0x41));
    }

    #[test]
    fn finds_who_has_a_shortcut() {
        let mut values = from("{}");
        assert_eq!(values.shortcut_owner("ocr", 5, 'S' as u32), Some(("rect", "Rectangle select")));
        assert_eq!(values.shortcut_owner("rect", 5, 'S' as u32), None);
        assert_eq!(values.shortcut_owner("rect", 0, 0), None);
        assert_eq!(values.shortcut_owner("rect", 0, 0x32), Some(("arrow", "Arrow")));
        assert_eq!(values.shortcut_owner(AI_REDIRECT, 0, 0x32), None);
        values.set_shortcut(AI_REDIRECT, 3, 0x42);
        assert_eq!(values.shortcut_owner("rect", 3, 0x42), Some((AI_REDIRECT, "AI Redirect")));
    }
}
