//! Shortcuts are kept with the numbers that keys have on Windows. This finds them for the keys of GTK.

pub const ESCAPE: u32 = 0x1B;
pub const TAB: u32 = 0x09;

/// Keys that say the same on every keyboard, by their number in `keysymdef.h`.
fn named(value: u32) -> Option<u32> {
    Some(match value {
        0x20 => 0x20,
        0xFF08 => 0x08,
        // Shift+Tab has its own.
        0xFF09 | 0xFE20 => TAB,
        0xFF0D | 0xFF8D => 0x0D,
        0xFF13 | 0xFF6B => 0x13,
        0xFF14 => 0x91,
        0xFF1B => ESCAPE,
        0xFFE5 => 0x14,
        0xFF55 | 0xFF9A => 0x21,
        0xFF56 | 0xFF9B => 0x22,
        0xFF57 | 0xFF9C => 0x23,
        0xFF50 | 0xFF95 => 0x24,
        0xFF51..=0xFF54 => value - 0xFF51 + 0x25,
        0xFF96..=0xFF99 => value - 0xFF96 + 0x25,
        0xFF9D => 0x0C,
        // With Alt, the key for PrintScreen says SysRq.
        0xFF61 | 0xFF15 => 0x2C,
        0xFF63 | 0xFF9E => 0x2D,
        0xFFFF | 0xFF9F => 0x2E,
        0xFF67 => 0x5D,
        0xFFB0..=0xFFB9 => value - 0xFFB0 + 0x60,
        0xFFAA..=0xFFAF => value - 0xFFAA + 0x6A,
        0xFFBE..=0xFFD5 => value - 0xFFBE + 0x70,
        0x1008_FF11 => 0xAE,
        0x1008_FF12 => 0xAD,
        0x1008_FF13 => 0xAF,
        0x1008_FF14 => 0xB3,
        0x1008_FF15 => 0xB2,
        0x1008_FF16 => 0xB1,
        0x1008_FF17 => 0xB0,
        _ => return None,
    })
}

fn letter(value: u32) -> Option<u32> {
    char::from_u32(value).filter(char::is_ascii_alphabetic).map(|c| c.to_ascii_uppercase().into())
}

fn sign(value: u32) -> Option<u32> {
    Some(match char::from_u32(value)? {
        ';' => 0xBA,
        '=' => 0xBB,
        ',' => 0xBC,
        '-' => 0xBD,
        '.' => 0xBE,
        '/' => 0xBF,
        '`' => 0xC0,
        '[' => 0xDB,
        '\\' => 0xDC,
        ']' => 0xDD,
        '\'' => 0xDE,
        _ => return None,
    })
}

/// What a key at this place says on an American keyboard. The places are those of X11.
fn at_place(place: u32) -> Option<u32> {
    let rows: [(u32, &[u8]); 4] = [(10, b"1234567890"), (24, b"QWERTYUIOP"), (38, b"ASDFGHJKL"), (52, b"ZXCVBNM")];
    let in_row = |(start, keys): (u32, &[u8])| keys.get(place.checked_sub(start)? as usize).map(|key| u32::from(*key));
    rows.into_iter().find_map(in_row).or(match place {
        20 => Some(0xBD),
        21 => Some(0xBB),
        34 => Some(0xDB),
        35 => Some(0xDD),
        47 => Some(0xBA),
        48 => Some(0xDE),
        49 => Some(0xC0),
        51 => Some(0xDC),
        59 => Some(0xBC),
        60 => Some(0xBE),
        61 => Some(0xBF),
        94 => Some(0xE2),
        _ => None,
    })
}

/// `value` is what the key says now, and `plain` what it says without Shift: first in the layout that is on, then in the
/// others that the user has.
pub fn code(value: u32, plain: &[u32], place: u32) -> Option<u32> {
    // The digits need Shift on a French keyboard, and are digits for Windows all the same.
    let digit = || at_place(place).filter(|_| (10..20).contains(&place));
    named(value)
        .or_else(digit)
        // A Russian keyboard has no Latin letters, but often there is an English one beside it.
        .or_else(|| plain.iter().copied().find_map(letter))
        .or_else(|| plain.first().copied().and_then(sign))
        .or_else(|| at_place(place))
}

/// Shift, Ctrl, Alt, Super and the keys that only change what others say.
pub fn is_modifier(value: u32) -> bool {
    matches!(value, 0xFFE1..=0xFFE4 | 0xFFE6..=0xFFEE | 0xFE03 | 0xFF7E | 0xFF7F)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::key_names::key;

    #[test]
    fn keys_have_the_numbers_of_windows() {
        let name = |value: u32, plain: char, place: u32| key(code(value, &[plain.into()], place).unwrap());
        assert_eq!(name('S'.into(), 's', 39), "S");
        assert_eq!(name(0xFF61, '\0', 107), "PrintScreen");
        assert_eq!(name(0xFF15, '\0', 107), "PrintScreen");
        assert_eq!(name(0xFE20, '\0', 23), "Tab");
        assert_eq!(name(0xFFBE, '\0', 67), "F1");
        assert_eq!(name(0xFFC9, '\0', 96), "F12");
        assert_eq!(name(0xFF53, '\0', 114), "Right");
        assert_eq!(name(0xFFFF, '\0', 119), "Delete");
    }

    #[test]
    fn a_keyboard_of_another_country_works() {
        // The key for 1 in France, and the one for A.
        assert_eq!(code('&'.into(), &['&'.into()], 10), Some(0x31));
        assert_eq!(code('a'.into(), &['a'.into()], 24), Some(0x41));
        // In Russia, with an English layout beside it and without.
        assert_eq!(code(0x6CA, &[0x6CA, 'q'.into()], 24), Some(0x51));
        assert_eq!(code(0x6CA, &[0x6CA], 24), Some(0x51));
        // The minus of a German keyboard is where the slash is in America.
        assert_eq!(code('_'.into(), &['-'.into()], 61), Some(0xBD));
        assert_eq!(code(0, &[], 200), None);
    }

    #[test]
    fn the_number_pad_is_not_the_row_of_digits() {
        assert_eq!(code(0xFFB7, &[0xFF95], 79), Some(0x67));
        assert_eq!(code(0xFF95, &[0xFF95], 79), Some(0x24));
        assert_eq!(code(0xFFAB, &[0xFFAB], 86), Some(0x6B));
    }

    #[test]
    fn modifiers_wait_for_another_key() {
        assert!([0xFFE1, 0xFFE3, 0xFFE9, 0xFFEB, 0xFE03].into_iter().all(is_modifier));
        assert!(![0xFFE5, 0xFF1B, 'a' as u32].into_iter().any(is_modifier));
    }
}
