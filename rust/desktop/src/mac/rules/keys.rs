//! The keys as Windows numbers them, which is how shortcuts are saved, and as a Mac does. As in `MacKeys.cs`.

const FIXED: [(u32, u16); 60] = [
    (0x08, 51), (0x09, 48), (0x0D, 36), (0x10, 56), (0x11, 55), (0x12, 58), (0x14, 57), (0x1B, 53), (0x20, 49), (0x21, 116), (0x22, 121),
    (0x23, 119), (0x24, 115), (0x25, 123), (0x26, 126), (0x27, 124), (0x28, 125), (0x2D, 114), (0x2E, 117), (0x5B, 59), (0x5C, 62), (0x5D, 110),
    (0x60, 82), (0x61, 83), (0x62, 84), (0x63, 85), (0x64, 86), (0x65, 87), (0x66, 88), (0x67, 89), (0x68, 91), (0x69, 92),
    (0x6A, 67), (0x6B, 69), (0x6D, 78), (0x6E, 65), (0x6F, 75), (0x70, 122), (0x71, 120), (0x72, 99), (0x73, 118), (0x74, 96),
    (0x75, 97), (0x76, 98), (0x77, 100), (0x78, 101), (0x79, 109), (0x7A, 103), (0x7B, 111), (0x7C, 105), (0x7D, 107), (0x7E, 113),
    (0x7F, 106), (0x80, 64), (0x81, 79), (0x82, 80), (0x83, 90),
    // Keyboards for Windows have these where a Mac has F13 to F15.
    (0x2C, 105), (0x91, 107), (0x13, 113),
];

/// Keys that a Mac tells apart and OddSnap does not: those on the right, and Enter beside the numbers.
const TWINS: [(u32, u16); 4] = [(0x0D, 76), (0x10, 60), (0x11, 54), (0x12, 61)];

/// What is on the keys of an American keyboard, in the order of their numbers. A line is a key without a sign.
const AMERICAN: &str = "asdfhgzxcv|bqweryt123465=97-80]ou[ip|lj'k;\\,/nm.||`";

const SIGNS: [(u32, char); 11] =
    [(0xBA, ';'), (0xBB, '='), (0xBC, ','), (0xBD, '-'), (0xBE, '.'), (0xBF, '/'), (0xC0, '`'), (0xDB, '['), (0xDC, '\\'), (0xDD, ']'), (0xDE, '\'')];

/// The last of them that has a letter.
const LAST: u16 = 50;

fn character(key: u32) -> Option<char> {
    match key {
        0x41..=0x5A => char::from_u32(key + 32),
        0x30..=0x39 => char::from_u32(key),
        _ => SIGNS.iter().find(|(sign, _)| *sign == key).map(|(_, character)| *character),
    }
}

fn key_of(character: char) -> Option<u32> {
    match character {
        'a'..='z' => Some(character as u32 - 32),
        '0'..='9' => Some(character as u32),
        _ => SIGNS.iter().find(|(_, sign)| *sign == character).map(|(key, _)| *key),
    }
}

/// The key with this letter on the keyboard in use, which is somewhere else on a French one than on an American one.
/// `typed` says what a key types there.
pub fn to_code(key: u32, typed: impl Fn(u16) -> Option<char>) -> Option<u16> {
    if let Some((_, code)) = FIXED.iter().find(|(fixed, _)| *fixed == key) {
        return Some(*code);
    }
    let character = character(key)?;
    (0..=LAST).find(|code| typed(*code) == Some(character)).or_else(|| AMERICAN.chars().position(|sign| sign == character).map(|code| code as u16))
}

/// 0 for a key that Windows does not have.
pub fn to_key(code: u16, typed: impl Fn(u16) -> Option<char>) -> u32 {
    if let Some((key, _)) = FIXED.iter().chain(&TWINS).find(|(_, fixed)| *fixed == code) {
        return *key;
    }
    // French numbers need Shift, and their keys type something that Windows has no key for.
    typed(code).and_then(key_of).or_else(|| AMERICAN.chars().nth(code.into()).and_then(key_of)).unwrap_or(0)
}

/// The part of `NSEventModifierFlags` that shortcuts have.
pub const SHIFT: usize = 1 << 17;
pub const CONTROL: usize = 1 << 18;
pub const OPTION: usize = 1 << 19;
pub const COMMAND: usize = 1 << 20;

/// From those flags to the numbers that shortcuts are saved with. What is Ctrl on Windows is Command here, and what is the
/// Windows key is Control.
pub fn to_modifiers(flags: usize) -> u32 {
    [(OPTION, 1), (COMMAND, 2), (SHIFT, 4), (CONTROL, 8)].iter().filter(|(flag, _)| flags & flag != 0).map(|(_, bit)| bit).sum()
}

/// The same for the older half of macOS that takes shortcuts.
pub fn to_carbon(modifiers: u32) -> u32 {
    [(1, 0x800), (2, 0x100), (4, 0x200), (8, 0x1000)].iter().filter(|(bit, _)| modifiers & bit != 0).map(|(_, held)| held).sum()
}

/// Which flag a key like Shift changes.
pub fn flag_of(key: u32) -> Option<usize> {
    match key {
        0x10 => Some(SHIFT),
        0x11 => Some(COMMAND),
        0x12 => Some(OPTION),
        0x5B | 0x5C => Some(CONTROL),
        _ => None,
    }
}

/// Keys that type nothing have signs of their own in what macOS says they type.
pub fn is_typed(text: &str) -> bool {
    text.chars().next().is_some_and(|first| !first.is_control() && !('\u{F700}'..='\u{F8FF}').contains(&first))
}

/// What a menu needs to show a shortcut that is written out, such as "Ctrl+Shift+S" or "⇧⌘S": the key and its flags.
pub fn equivalent(shortcut: &str) -> Option<(char, usize)> {
    const HELD: [(&str, usize); 10] = [
        ("Ctrl+", COMMAND), ("Shift+", SHIFT), ("Alt+", OPTION), ("Win+", CONTROL), ("Super+", CONTROL), ("\u{2303}", CONTROL), ("\u{2325}", OPTION),
        ("\u{21E7}", SHIFT), ("\u{2318}", COMMAND), ("Cmd+", COMMAND),
    ];
    let (mut key, mut flags) = (shortcut, 0);
    while let Some((name, flag)) = HELD.iter().find(|(name, _)| key.len() > name.len() && key.starts_with(name)) {
        key = &key[name.len()..];
        flags |= flag;
    }
    let mut letters = key.chars();
    let sign = match (letters.next()?, letters.next()) {
        (only, None) => only.to_lowercase().next()?,
        ('F', Some(_)) => char::from_u32(0xF703 + key[1..].parse::<u32>().ok().filter(|number| (1..=35).contains(number))?)?,
        _ => match key {
            "Enter" => '\r',
            "Esc" => '\u{1B}',
            "Tab" => '\t',
            "Space" => ' ',
            "Backspace" => '\u{8}',
            "Delete" | "Del" => '\u{7F}',
            "Up" => '\u{F700}',
            "Down" => '\u{F701}',
            "Left" => '\u{F702}',
            "Right" => '\u{F703}',
            "Home" => '\u{F729}',
            "End" => '\u{F72B}',
            "Page Up" => '\u{F72C}',
            "Page Down" => '\u{F72D}',
            _ => return None,
        },
    };
    Some((sign, flags))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn american(code: u16) -> Option<char> {
        AMERICAN.chars().nth(code.into()).filter(|sign| *sign != '|')
    }

    /// Where a French keyboard differs.
    fn french(code: u16) -> Option<char> {
        match code {
            0 => Some('q'),
            12 => Some('a'),
            6 => Some('w'),
            13 => Some('z'),
            41 => Some('m'),
            18 => Some('&'),
            46 => Some(','),
            _ => american(code),
        }
    }

    #[test]
    fn keys_go_both_ways() {
        for key in (0x41..=0x5A).chain(0x30..=0x39).chain(SIGNS.map(|sign| sign.0)).chain(0x60..=0x69).chain(0x70..=0x83).chain(0x21..=0x28) {
            let code = to_code(key, american).unwrap_or_else(|| panic!("{key:x}"));
            assert_eq!(to_key(code, american), key, "{key:x} {code}");
        }
        assert_eq!([to_code(0x41, american), to_code(0xC0, american), to_code(0x42, american), to_code(0xE0, american)], [Some(0), Some(50), Some(11), None]);
        assert_eq!([to_key(76, american), to_key(60, american), to_key(54, american), to_key(200, american)], [0x0D, 0x10, 0x11, 0]);
    }

    #[test]
    fn letters_are_where_the_keyboard_has_them() {
        assert_eq!([to_code(0x41, french), to_code(0x5A, french), to_code(0x4D, french)], [Some(12), Some(13), Some(41)]);
        assert_eq!([to_key(12, french), to_key(0, french), to_key(18, french)], [0x41, 0x51, 0x31]);
        // Nothing types a 1 there without Shift, so it is where it always is.
        assert_eq!(to_code(0x31, french), Some(18));
    }

    #[test]
    fn print_screen_scroll_lock_and_pause_are_f13_to_f15() {
        let codes = |keys: [u32; 3]| keys.map(|key| to_code(key, american));
        assert_eq!(codes([0x2C, 0x91, 0x13]), codes([0x7C, 0x7D, 0x7E]));
        assert_eq!(to_key(105, american), 0x7C);
    }

    #[test]
    fn command_is_ctrl_and_control_is_the_windows_key() {
        assert_eq!([to_modifiers(COMMAND), to_modifiers(CONTROL), to_modifiers(SHIFT | OPTION | 1 << 16)], [2, 8, 5]);
        assert_eq!([to_carbon(2), to_carbon(8), to_carbon(5)], [0x100, 0x1000, 0xA00]);
        for key in [0x10, 0x11, 0x12, 0x5B] {
            assert!(flag_of(key).is_some_and(|flag| to_modifiers(flag) != 0));
        }
    }

    #[test]
    fn menus_understand_shortcuts() {
        assert_eq!(equivalent("Ctrl+Shift+S"), Some(('s', COMMAND | SHIFT)));
        assert_eq!(equivalent("\u{21E7}\u{2318}S"), Some(('s', COMMAND | SHIFT)));
        assert_eq!(equivalent("Ctrl++"), Some(('+', COMMAND)));
        assert_eq!([equivalent("F5"), equivalent("F"), equivalent("Delete")], [Some(('\u{F708}', 0)), Some(('f', 0)), Some(('\u{7F}', 0))]);
        assert_eq!([equivalent(""), equivalent("Num 5"), equivalent("Fine")], [None, None, None]);
    }

    #[test]
    fn arrows_type_nothing() {
        assert_eq!(["a", "é", "\u{F700}", "\u{7F}", "\r", ""].map(is_typed), [true, true, false, false, false, false]);
    }
}
