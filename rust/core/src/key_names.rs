//! What shortcuts are called. Modifiers are 1 Alt, 2 Ctrl, 4 Shift, 8 Win, and keys are the numbers of Windows.

/// How a system writes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Windows,
    Linux,
    /// Signs with nothing in between. Cmd is where Ctrl is on the others.
    Mac,
}

pub const HERE: Style = if cfg!(target_os = "macos") {
    Style::Mac
} else if cfg!(target_os = "linux") {
    Style::Linux
} else {
    Style::Windows
};

pub fn key(code: u32) -> String {
    let name = match code {
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0D => "Enter",
        0x13 => "Pause",
        0x14 => "Caps Lock",
        0x1B => "Esc",
        0x20 => "Space",
        0x21 => "Page Up",
        0x22 => "Page Down",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "Left",
        0x26 => "Up",
        0x27 => "Right",
        0x28 => "Down",
        0x2C => "PrintScreen",
        0x2D => "Insert",
        0x2E => "Delete",
        0x5D => "Menu",
        0x6A => "Num *",
        0x6B => "Num +",
        0x6D => "Num -",
        0x6E => "Num .",
        0x6F => "Num /",
        0x90 => "Num Lock",
        0x91 => "Scroll Lock",
        0xBA => ";",
        0xBB => "=",
        0xBC => ",",
        0xBD => "-",
        0xBE => ".",
        0xBF => "/",
        0xC0 => "`",
        0xDB => "[",
        0xDC => "\\",
        0xDD => "]",
        0xDE => "'",
        _ => "",
    };
    match code {
        0x30..=0x39 | 0x41..=0x5A => char::from(code as u8).to_string(),
        0x60..=0x69 => format!("Num {}", code - 0x60),
        0x70..=0x87 => format!("F{}", code - 0x6F),
        _ if name.is_empty() => format!("Key {code}"),
        _ => name.to_owned(),
    }
}

/// Nothing for a key of 0, which is no shortcut.
pub fn shortcut(modifiers: u32, code: u32, style: Style) -> Option<String> {
    if code == 0 {
        return None;
    }
    let held = |names: [(u32, &'static str); 4]| names.into_iter().filter(|(bit, _)| modifiers & bit != 0).map(|(_, name)| name).collect::<Vec<_>>();
    let name = key(code);
    Some(match style {
        Style::Mac => held([(8, "\u{2303}"), (1, "\u{2325}"), (4, "\u{21E7}"), (2, "\u{2318}")]).concat() + &name,
        _ => {
            let mut parts = held([(8, if style == Style::Linux { "Super" } else { "Win" }), (2, "Ctrl"), (1, "Alt"), (4, "Shift")]);
            parts.push(&name);
            parts.join("+")
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_as_on_each_system() {
        let all = |modifiers, code| [Style::Windows, Style::Linux, Style::Mac].map(|style| shortcut(modifiers, code, style).unwrap());
        assert_eq!(all(5, 0x53), ["Alt+Shift+S", "Alt+Shift+S", "\u{2325}\u{21E7}S"]);
        assert_eq!(all(10, 0x2C), ["Win+Ctrl+PrintScreen", "Super+Ctrl+PrintScreen", "\u{2303}\u{2318}PrintScreen"]);
        assert_eq!([key(0x31), key(0x87), key(0x63), key(0xDC)], ["1", "F24", "Num 3", "\\"]);
        assert_eq!(shortcut(5, 0, Style::Windows), None);
    }
}
