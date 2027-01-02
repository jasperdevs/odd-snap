//! What the tools for drawing need besides what the bar knows: their letters, shortcuts and tips. As in `ToolDef.cs` and
//! `AppSettings.cs`.

use oddsnap_core::key_names;
use oddsnap_core::tools::{Kind, Tool as Item, ALL};
use oddsnap_drawing::{Modifiers, Tool};
use serde_json::Value;

/// The key that chooses a tool, the same as in other programs where they agree.
pub fn letter(id: &str) -> Option<char> {
    Some(match id {
        "select" => 'V',
        "rect" => 'C',
        "arrow" => 'A',
        "curvedArrow" => 'J',
        "line" => 'L',
        "rectShape" => 'R',
        "circleShape" => 'O',
        "draw" => 'D',
        "text" => 'T',
        "step" => 'N',
        "emoji" => 'M',
        "highlight" => 'H',
        "blackout" => 'X',
        "blur" => 'B',
        "spotlight" => 'S',
        "magnifier" => 'G',
        "eraser" => 'E',
        "cutout" => 'K',
        "ruler" => 'U',
        _ => return None,
    })
}

/// `Tool::Capture` for all that do not draw.
pub fn drawing_tool(id: &str) -> Tool {
    match id {
        "select" => Tool::Select,
        "arrow" => Tool::Arrow,
        "curvedArrow" => Tool::CurvedArrow,
        "line" => Tool::Line,
        "rectShape" => Tool::Rectangle,
        "circleShape" => Tool::Circle,
        "draw" => Tool::Draw,
        "text" => Tool::Text,
        "step" => Tool::Step,
        "emoji" => Tool::Emoji,
        "highlight" => Tool::Highlight,
        "blackout" => Tool::Blackout,
        "blur" => Tool::Blur,
        "spotlight" => Tool::Spotlight,
        "magnifier" => Tool::Magnifier,
        "eraser" => Tool::Eraser,
        "cutout" => Tool::CutOut,
        "ruler" => Tool::Ruler,
        _ => Tool::Capture,
    }
}

/// Tools where the exact pixel matters, so the pixels around the pointer are shown larger.
pub fn shows_lens(tool: Tool) -> bool {
    use Tool::*;
    matches!(tool, Ruler | Line | Arrow | Rectangle | Circle | Highlight | Blur | Blackout | Spotlight | Eraser | CutOut)
}

/// The number keys people know, in an order that never changes.
const NUMBERED: [(&str, u32); 15] = [
    ("select", 0x31), ("arrow", 0x32), ("curvedArrow", 0x33), ("text", 0x34), ("highlight", 0x35), ("blur", 0x36), ("step", 0x37),
    ("draw", 0x38), ("line", 0x39), ("ruler", 0x30), ("magnifier", 0xBD), ("rectShape", 0xBB), ("circleShape", 0xDB), ("emoji", 0xDD),
    ("eraser", 0xDC),
];

/// The shortcuts of the tools for drawing: 1 Alt, 2 Ctrl, 4 Shift, and a key. `all` is everything in the settings file.
pub fn shortcuts(all: &Value) -> Vec<(&'static str, (u32, u32))> {
    let own = &all["ToolHotkeys"];
    let number = |value: &Value| value.as_u64().and_then(|value| u32::try_from(value).ok());
    let chosen = |id: &str| {
        let keys = own.as_object()?.iter().find(|(name, _)| name.eq_ignore_ascii_case(id))?.1;
        Some((number(&keys[0])?, number(&keys[1])?))
    };
    let usual = |id: &str| NUMBERED.iter().find(|(name, _)| *name == id).map(|(_, key)| (0, *key));
    let tools = ALL.iter().filter(|tool| tool.kind == Kind::Drawing);
    tools.filter_map(|tool| Some((tool.id, chosen(tool.id).or_else(|| usual(tool.id))?))).filter(|(_, (_, key))| *key != 0).collect()
}

/// The tool that this key chooses. The shortcuts of the user come before the letters.
pub fn find(tools: &[Item], shortcuts: &[(&'static str, (u32, u32))], code: u32, held: Modifiers, in_editor: bool) -> Option<Item> {
    let mods = u32::from(held.alt) | u32::from(held.ctrl) << 1 | u32::from(held.shift) << 2;
    let has = |tool: &&Item| shortcuts.iter().any(|(id, keys)| *id == tool.id && *keys == (mods, code));
    let by_letter = |tool: &&Item| mods == 0 && letter(tool.id).is_some_and(|letter| u32::from(letter) == code) && (tool.kind == Kind::Drawing || in_editor);
    tools.iter().filter(|tool| tool.kind == Kind::Drawing).find(has).or_else(|| tools.iter().find(by_letter)).copied()
}

pub fn shortcut_of(tool: &Item, shortcuts: &[(&'static str, (u32, u32))]) -> Option<String> {
    let (mods, key) = shortcuts.iter().find(|(id, _)| *id == tool.id)?.1;
    key_names::shortcut(mods, key, key_names::HERE)
}

/// The name of a tool with its keys. `label` is in the language of the user.
pub fn tip(tool: &Item, label: &str, shortcuts: &[(&'static str, (u32, u32))], in_editor: bool) -> String {
    let letter = letter(tool.id).filter(|_| tool.kind == Kind::Drawing || in_editor).map(String::from);
    let keys: Vec<String> = letter.into_iter().chain(shortcut_of(tool, shortcuts)).collect();
    if keys.is_empty() { label.to_owned() } else { format!("{label}  ({})", keys.join(", ")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NONE: Modifiers = Modifiers { shift: false, ctrl: false, alt: false };

    fn found(settings: &Value, code: u32, held: Modifiers, in_editor: bool) -> Option<&'static str> {
        find(&ALL, &shortcuts(settings), code, held, in_editor).map(|tool| tool.id)
    }

    #[test]
    fn letters_and_numbers_choose_tools() {
        let usual = json!({});
        assert_eq!(found(&usual, u32::from('A'), NONE, false), Some("arrow"));
        assert_eq!(found(&usual, 0x32, NONE, false), Some("arrow"));
        assert_eq!(found(&usual, u32::from('C'), NONE, false), None);
        assert_eq!(found(&usual, u32::from('C'), NONE, true), Some("rect"));
        assert_eq!(found(&usual, u32::from('A'), Modifiers { ctrl: true, ..NONE }, true), None);
        let mut letters: Vec<char> = ALL.iter().filter_map(|tool| letter(tool.id)).collect();
        letters.sort_unstable();
        letters.dedup();
        assert_eq!(letters.len(), 19);
        for tool in ALL {
            assert_eq!(drawing_tool(tool.id) != Tool::Capture, tool.kind == Kind::Drawing, "{}", tool.id);
        }
    }

    #[test]
    fn own_shortcuts_come_first() {
        // T is for the arrow, and the pen has no shortcut any more.
        let own = json!({ "ToolHotkeys": { "arrow": [0, 0x54], "DRAW": [0, 0], "blur": "wrong" } });
        assert_eq!(found(&own, 0x54, NONE, true), Some("arrow"));
        assert_eq!(found(&own, 0x32, NONE, true), None);
        assert_eq!(found(&own, 0x38, NONE, true), None);
        assert_eq!(found(&own, 0x36, NONE, true), Some("blur"));
        let arrow = ALL.iter().find(|tool| tool.id == "arrow").unwrap();
        assert_eq!(tip(arrow, "Arrow", &shortcuts(&json!({})), true), "Arrow  (A, 2)");
        assert_eq!(tip(&ALL[1], "Crop", &shortcuts(&json!({})), true), "Crop  (C)");
    }
}
