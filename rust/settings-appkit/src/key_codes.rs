//! Keys as a Mac numbers them, and as they are in the settings: with the numbers of Windows.

/// Those that are in the same place on every keyboard, or have no letter.
const FIXED: [(u32, u16); 50] = [
    (0x08, 51), (0x09, 48), (0x0D, 36), (0x1B, 53), (0x20, 49), (0x21, 116), (0x22, 121), (0x23, 119), (0x24, 115), (0x25, 123),
    (0x26, 126), (0x27, 124), (0x28, 125), (0x2D, 114), (0x2E, 117), (0x60, 82), (0x61, 83), (0x62, 84), (0x63, 85), (0x64, 86),
    (0x65, 87), (0x66, 88), (0x67, 89), (0x68, 91), (0x69, 92), (0x6A, 67), (0x6B, 69), (0x6D, 78), (0x6E, 65), (0x6F, 75),
    (0x70, 122), (0x71, 120), (0x72, 99), (0x73, 118), (0x74, 96), (0x75, 97), (0x76, 98), (0x77, 100), (0x78, 101), (0x79, 109),
    (0x7A, 103), (0x7B, 111), (0x7C, 105), (0x7D, 107), (0x7E, 113), (0x7F, 106), (0x80, 64), (0x81, 79), (0x82, 80), (0x83, 90),
];

/// Where the letters are on an American keyboard. A space is a key without one.
const AMERICAN: &str = "asdfhgzxcv bqweryt123465=97-80]ou[ip lj'k;\\,/nm.";

const SIGNS: [(char, u32); 11] = [
    (';', 0xBA), ('=', 0xBB), (',', 0xBC), ('-', 0xBD), ('.', 0xBE), ('/', 0xBF), ('`', 0xC0), ('[', 0xDB), ('\\', 0xDC), (']', 0xDD), ('\'', 0xDE),
];

/// `letter` is what the key types on the keyboard in use, which is another one on a French keyboard than on an American
/// one. 0 for a key that cannot be in the settings.
pub fn key(code: u16, letter: Option<char>) -> u32 {
    if let Some((key, _)) = FIXED.iter().find(|(_, other)| *other == code) {
        return *key;
    }
    let american = || if code == 50 { Some('`') } else { AMERICAN.chars().nth(code.into()).filter(|c| *c != ' ') };
    letter.and_then(of_letter).or_else(|| american().and_then(of_letter)).unwrap_or(0)
}

fn of_letter(letter: char) -> Option<u32> {
    match letter {
        'a'..='z' | 'A'..='Z' | '0'..='9' => Some(letter.to_ascii_uppercase().into()),
        _ => SIGNS.iter().find(|(sign, _)| *sign == letter).map(|(_, key)| *key),
    }
}

/// As in the settings: Option is Alt, Command is Ctrl, and Control is the Windows key.
pub fn modifiers(option: bool, command: bool, shift: bool, control: bool) -> u32 {
    u32::from(option) | u32::from(command) << 1 | u32::from(shift) << 2 | u32::from(control) << 3
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::key_names::{shortcut, Style};

    #[test]
    fn keys_have_the_numbers_of_windows() {
        assert_eq!([0, 1, 18, 29, 50, 36, 53, 122].map(|code| key(code, None)), [0x41, 0x53, 0x31, 0x30, 0xC0, 0x0D, 0x1B, 0x70]);
        // On a French keyboard, the A is where Americans have the Q.
        assert_eq!(key(12, Some('a')), 0x41);
        // A letter that is in no settings, like a Russian one.
        assert_eq!(key(1, Some('\u{44b}')), 0x53);
        assert_eq!(key(10, None), 0);
    }

    #[test]
    fn every_letter_and_sign_can_be_pressed() {
        let all: Vec<u32> = (0..=50).map(|code| key(code, None)).collect();
        for wanted in ('A'..='Z').chain('0'..='9').map(u32::from).chain(SIGNS.map(|(_, key)| key)) {
            assert!(all.contains(&wanted), "{wanted:x}");
        }
    }

    #[test]
    fn modifiers_are_written_with_the_signs_of_a_mac() {
        let written = |modifiers| shortcut(modifiers, 0x53, Style::Mac).unwrap();
        assert_eq!(written(modifiers(true, false, false, false)), "\u{2325}S");
        assert_eq!(written(modifiers(true, true, true, true)), "\u{2303}\u{2325}\u{21E7}\u{2318}S");
    }
}
