//! The keys as Windows numbers them, which is how shortcuts are saved, and as X, the portals and KDE name them.

pub const ALT: u32 = 1;
pub const CTRL: u32 = 2;
pub const SHIFT: u32 = 4;
pub const WINDOWS: u32 = 8;

const TABLE: [(u32, u32); 61] = [
    (0x08, 0xFF08), (0x09, 0xFF09), (0x0D, 0xFF0D), (0x10, 0xFFE1), (0x11, 0xFFE3), (0x12, 0xFFE9), (0x13, 0xFF13), (0x14, 0xFFE5),
    (0x1B, 0xFF1B), (0x20, 0x20), (0x21, 0xFF55), (0x22, 0xFF56), (0x23, 0xFF57), (0x24, 0xFF50), (0x25, 0xFF51), (0x26, 0xFF52),
    (0x27, 0xFF53), (0x28, 0xFF54), (0x2C, 0xFF61), (0x2D, 0xFF63), (0x2E, 0xFFFF), (0x5B, 0xFFEB), (0x5C, 0xFFEC), (0x5D, 0xFF67),
    (0x6A, 0xFFAA), (0x6B, 0xFFAB), (0x6D, 0xFFAD), (0x6E, 0xFFAE), (0x6F, 0xFFAF), (0x90, 0xFF7F), (0x91, 0xFF14), (0xA0, 0xFFE1),
    (0xA1, 0xFFE2), (0xA2, 0xFFE3), (0xA3, 0xFFE4), (0xA4, 0xFFE9), (0xA5, 0xFFEA), (0xBA, b';' as u32), (0xBB, b'=' as u32),
    (0xBC, b',' as u32), (0xBD, b'-' as u32), (0xBE, b'.' as u32), (0xBF, b'/' as u32), (0xC0, b'`' as u32), (0xDB, b'[' as u32),
    (0xDC, b'\\' as u32), (0xDD, b']' as u32), (0xDE, b'\'' as u32), (0xE2, b'<' as u32), (0xAD, 0x1008_FF12), (0xAE, 0x1008_FF11),
    (0xAF, 0x1008_FF13), (0xB0, 0x1008_FF17), (0xB1, 0x1008_FF16), (0xB3, 0x1008_FF14),
    // The numbers without Num Lock are the same keys as the ones beside them.
    (0x24, 0xFF95), (0x25, 0xFF96), (0x26, 0xFF97), (0x27, 0xFF98), (0x28, 0xFF99), (0x2E, 0xFF9F),
];

pub fn symbol(key: u32) -> Option<u32> {
    match key {
        0x41..=0x5A => Some(key + 32),
        0x30..=0x39 => Some(key),
        0x60..=0x69 => Some(0xFFB0 + key - 0x60),
        0x70..=0x87 => Some(0xFFBE + key - 0x70),
        _ => TABLE.iter().find(|entry| entry.0 == key).map(|entry| entry.1),
    }
}

/// 0 for one that Windows has no number for.
pub fn key(symbol: u32) -> u32 {
    match symbol {
        0x41..=0x5A => symbol,
        0x61..=0x7A => symbol - 32,
        0x30..=0x39 => symbol,
        0xFFB0..=0xFFB9 => symbol - 0xFFB0 + 0x60,
        0xFFBE..=0xFFD5 => symbol - 0xFFBE + 0x70,
        // Enter next to the numbers.
        0xFF8D => 0x0D,
        // Tab with Shift.
        0xFE20 => 0x09,
        0xFF9A => 0x21,
        0xFF9B => 0x22,
        0xFF9C => 0x23,
        0xFF9E => 0x2D,
        _ => TABLE.iter().find(|entry| entry.1 == symbol).map_or(0, |entry| entry.0),
    }
}

/// Which key types what, as X says it.
#[derive(Clone, Debug, Default)]
pub struct Layout {
    /// The number of the first key.
    pub first: u8,
    /// For each key the layouts, up to four, and what the key gives there: alone, with Shift, with AltGr, with both.
    pub keys: Vec<Vec<[u32; 4]>>,
}

impl Layout {
    /// From the old answer of X, which has two layouts: two columns of each, then those with AltGr.
    pub fn of_two(first: u8, each: usize, symbols: &[u32]) -> Self {
        let of_key = |row: &[u32]| {
            let at = |columns: [usize; 4]| columns.map(|column| row.get(column).copied().unwrap_or(0));
            let (one, other) = (at([0, 1, 4, 5]), at([2, 3, 6, 7]));
            if other == [0; 4] { vec![one] } else { vec![one, other] }
        };
        Self { first, keys: symbols.chunks(each.max(1)).map(of_key).collect() }
    }

    fn layouts(&self, code: u8) -> &[[u32; 4]] {
        code.checked_sub(self.first).and_then(|row| self.keys.get(usize::from(row))).map_or(&[], Vec::as_slice)
    }

    /// What the key gives in the layout in use. A key that has fewer layouts begins again with its first.
    fn in_use(&self, code: u8, state: u32) -> [u32; 4] {
        let all = self.layouts(code);
        all.get((state >> 13 & 3) as usize % all.len().max(1)).copied().unwrap_or_default()
    }

    /// `state` is that of the event: which keys are held, and which of the layouts is in use.
    pub fn symbol(&self, code: u8, state: u32) -> u32 {
        const LOCK: u32 = 2;
        const NUM_LOCK: u32 = 16;
        const ALT_GR: u32 = 128;
        let symbols = self.in_use(code, state);
        let third = if state & ALT_GR != 0 && symbols[2] != 0 { 2 } else { 0 };
        let (plain, shifted) = (symbols[third], symbols[third + 1]);
        let is_letter = typed(plain).is_some_and(|text| text.chars().all(char::is_lowercase)) && shifted != 0;
        let is_number = (0xFF80..=0xFFBD).contains(&shifted);
        let mut is_shifted = state & 1 != 0;
        if (is_letter && state & LOCK != 0) || (is_number && state & NUM_LOCK != 0) {
            is_shifted = !is_shifted;
        }
        if is_shifted && shifted != 0 { shifted } else { plain }
    }

    /// The number that Windows has for the key. A layout without Latin letters has them on the same keys as one of the others.
    pub fn key(&self, code: u8, state: u32) -> u32 {
        let all = self.layouts(code);
        let keypad = all.first().map_or(0, |first| first[1]);
        if (0xFFB0..=0xFFB9).contains(&keypad) || keypad == 0xFFAE {
            return key(self.symbol(code, state & 0x11));
        }
        let own = self.in_use(code, state);
        std::iter::once(&own).chain(all).flat_map(|symbols| [symbols[0], symbols[1]]).map(key).find(|key| *key != 0).unwrap_or(0)
    }

    pub fn code(&self, symbol: u32) -> Option<u8> {
        // The first layout counts most, and what needs no AltGr.
        let find = |at: usize| self.keys.iter().position(|all| all.get(at / 2 % 4).is_some_and(|symbols| symbols[at / 8 * 2 + at % 2] == symbol));
        (0..16).find_map(find).map(|row| self.first + row as u8)
    }
}

/// Gives the letter for a symbol that is older than Unicode, 0 for none. The keyboards of Russia, Greece, Israel, Thailand,
/// Poland and many others have those.
pub type Older = Box<dyn Fn(u32) -> u32 + Send + Sync>;
pub static OLDER: std::sync::OnceLock<Option<Older>> = std::sync::OnceLock::new();

/// What the key types. None for a key such as Enter or a space, which have names.
pub fn typed(symbol: u32) -> Option<String> {
    let letter = match symbol {
        0x1A1..=0x20FF => OLDER.get()?.as_ref()?(symbol),
        0x21..=0x7E | 0xA1..=0xFF => symbol,
        0xFFB0..=0xFFB9 => symbol - 0xFFB0 + u32::from(b'0'),
        0x100_0100..=0x110_FFFF => symbol - 0x100_0000,
        _ => return None,
    };
    char::from_u32(letter).filter(|letter| !letter.is_control()).map(String::from)
}

/// As the shortcuts portal writes them, like CTRL+SHIFT+Print.
pub fn trigger(modifiers: u32, key: u32) -> Option<String> {
    let name = match key {
        0x41..=0x5A | 0x30..=0x39 => char::from_u32(key)?.to_ascii_lowercase().to_string(),
        0x60..=0x69 => format!("KP_{}", key - 0x60),
        0x70..=0x87 => format!("F{}", key - 0x6F),
        _ => match key {
            0x08 => "BackSpace",
            0x09 => "Tab",
            0x0D => "Return",
            0x13 => "Pause",
            0x1B => "Escape",
            0x20 => "space",
            0x21 => "Page_Up",
            0x22 => "Page_Down",
            0x23 => "End",
            0x24 => "Home",
            0x25 => "Left",
            0x26 => "Up",
            0x27 => "Right",
            0x28 => "Down",
            0x2C => "Print",
            0x2D => "Insert",
            0x2E => "Delete",
            0x91 => "Scroll_Lock",
            0xBA => "semicolon",
            0xBB => "equal",
            0xBC => "comma",
            0xBD => "minus",
            0xBE => "period",
            0xBF => "slash",
            0xC0 => "grave",
            0xDB => "bracketleft",
            0xDC => "backslash",
            0xDD => "bracketright",
            0xDE => "apostrophe",
            _ => return None,
        }
        .to_owned(),
    };
    let held = [(CTRL, "CTRL+"), (ALT, "ALT+"), (SHIFT, "SHIFT+"), (WINDOWS, "LOGO+")];
    let held: String = held.iter().filter(|(one, _)| modifiers & one != 0).map(|(_, name)| *name).collect();
    Some(held + &name)
}

/// As Qt numbers them, which KDE wants. None for keys that it has no number for.
pub fn qt(modifiers: u32, key: u32) -> Option<i32> {
    const SPECIAL: u32 = 0x100_0000;
    const KEYPAD: u32 = 0x2000_0000;
    let number = match key {
        0x41..=0x5A | 0x30..=0x39 | 0x20 => key,
        0x60..=0x69 => KEYPAD | (0x30 + key - 0x60),
        0x70..=0x87 => SPECIAL | (0x30 + key - 0x70),
        0x1B => SPECIAL,
        0x09 => SPECIAL | 0x01,
        0x08 => SPECIAL | 0x03,
        0x0D => SPECIAL | 0x04,
        0x2D => SPECIAL | 0x06,
        0x2E => SPECIAL | 0x07,
        0x13 => SPECIAL | 0x08,
        0x2C => SPECIAL | 0x09,
        0x24 => SPECIAL | 0x10,
        0x23 => SPECIAL | 0x11,
        0x25..=0x28 => SPECIAL | (0x12 + key - 0x25),
        0x21 => SPECIAL | 0x16,
        0x22 => SPECIAL | 0x17,
        0x91 => SPECIAL | 0x26,
        0xBA..=0xC0 | 0xDB..=0xDE => symbol(key)?,
        _ => return None,
    };
    let held = [(SHIFT, 0x200_0000), (CTRL, 0x400_0000), (ALT, 0x800_0000), (WINDOWS, 0x1000_0000)];
    Some(held.iter().filter(|(one, _)| modifiers & one != 0).fold(number, |all, (_, bit)| all | bit) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_comes_back() {
        for code in (0x08..0xE3).filter(|code| symbol(*code).is_some()) {
            let back = key(symbol(code).unwrap());
            // The keys on the left and the right are the same one for shortcuts.
            assert!(back == code || matches!(code, 0xA0 | 0xA2 | 0xA4), "{code:X}: {back:X}");
        }
        assert_eq!([key(0xFF8D), key(0xFE20), key(0x51), key(0x12_3456)], [0x0D, 0x09, 0x51, 0]);
    }

    #[test]
    fn a_layout_says_what_a_key_types_and_which_one_it_is() {
        let symbols = [
            [0x71, 0x51, 0x100_0439, 0x100_0419, 0x40, 0x7D9], // q Q, й Й, @ with AltGr
            [0x26, 0x31, 0x26, 0x31, 0, 0],                   // & 1, as in France
            [0xFF95, 0xFFB7, 0xFF95, 0xFFB7, 0, 0],           // 7 next to the numbers
            [0xFF1B, 0, 0xFF1B, 0, 0, 0],
        ];
        let layout = Layout::of_two(8, 6, &symbols.concat());
        assert_eq!([0, 1, 2, 3, 128, 0x2000, 0x2001].map(|state| layout.symbol(8, state)), [0x71, 0x51, 0x51, 0x71, 0x40, 0x100_0439, 0x100_0419]);
        assert_eq!([layout.symbol(9, 2), layout.symbol(9, 1), layout.symbol(10, 16), layout.symbol(10, 0), layout.symbol(11, 1)], [0x26, 0x31, 0xFFB7, 0xFF95, 0xFF1B]);
        assert_eq!([layout.key(8, 0x2000), layout.key(9, 0), layout.key(10, 16), layout.key(10, 0), layout.key(11, 0), layout.key(99, 0)], [0x51, 0x31, 0x67, 0x24, 0x1B, 0]);
        assert_eq!([layout.code(0x51), layout.code(0xFF1B), layout.code(0x7A)], [Some(8), Some(11), None]);
    }

    #[test]
    fn the_third_layout_types_its_own_letters() {
        let (greek, english, ukrainian) = ([0x7F2, 0x7D2, 0, 0], [0x73, 0x53, 0, 0], [0x6A6, 0x6B6, 0xA7, 0]);
        let layout = Layout { first: 8, keys: vec![vec![greek, english, ukrainian], vec![[0xFF0D, 0, 0, 0]], vec![]] };
        assert_eq!([0, 0x2000, 0x4000, 0x4001, 0x4080, 0x6000].map(|state| layout.symbol(8, state)), [0x7F2, 0x73, 0x6A6, 0x6B6, 0xA7, 0x7F2]);
        assert_eq!([layout.key(8, 0), layout.key(8, 0x4000), layout.key(9, 0x4000), layout.key(10, 0), layout.key(7, 0)], [0x53, 0x53, 0x0D, 0, 0]);
        assert_eq!([layout.code(0x73), layout.code(0xA7), layout.code(0xFF0D), layout.code(0x41)], [Some(8), Some(8), Some(9), None]);
    }

    #[test]
    fn letters_are_what_is_typed() {
        assert_eq!(typed(0x71).as_deref(), Some("q"));
        assert_eq!(typed(0xE9).as_deref(), Some("é"));
        assert_eq!(typed(0xFFB7).as_deref(), Some("7"));
        assert_eq!(typed(0x100_0416).as_deref(), Some("Ж"));
        assert_eq!([typed(0xFF0D), typed(0x20)], [None, None]);
        OLDER.get_or_init(|| Some(Box::new(|symbol| if symbol == 0x6C1 { 0x430 } else { 0 })));
        assert_eq!([typed(0x6C1).as_deref(), typed(0x6C2).as_deref()], [Some("а"), None]);
    }

    #[test]
    fn portals_and_kde_get_their_own_names() {
        assert_eq!(trigger(ALT | SHIFT, 0x53).as_deref(), Some("ALT+SHIFT+s"));
        assert_eq!(trigger(CTRL | WINDOWS, 0x2C).as_deref(), Some("CTRL+LOGO+Print"));
        assert_eq!(trigger(0, 0x7B).as_deref(), Some("F12"));
        assert_eq!(trigger(0, 0xAD), None);
        assert_eq!(qt(ALT | SHIFT, 0x53), Some(0x0A00_0053));
        assert_eq!(qt(0, 0x87), Some(0x100_0047));
        assert_eq!(qt(CTRL, 0x65), Some(0x2400_0035));
        assert_eq!([qt(0, 0xBA), qt(0, 0xDE), qt(0, 0xAD)], [Some(0x3B), Some(0x27), None]);
    }
}
