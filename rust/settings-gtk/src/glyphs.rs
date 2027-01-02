//! The icons of the pages. They are named after the characters of Segoe Fluent Icons, which only Windows has, so their
//! outlines come from Fluent System Icons, on a square of 20.

const DATA: &str = include_str!("../data/glyphs.tsv");

pub const ACCEPTED: char = '\u{e73e}';
pub const CLEAR: char = '\u{e711}';
pub const GRIP: char = '\u{e76f}';
pub const MORE: char = '\u{e712}';
pub const OPENS_PAGE: char = '\u{e8a7}';
pub const PICTURE: char = '\u{e8b9}';
pub const PLAY: char = '\u{e768}';
pub const SEARCH: char = '\u{e721}';
pub const VIDEO: char = '\u{e714}';

pub fn outline(glyph: char) -> Option<&'static str> {
    DATA.lines().find_map(|line| {
        let (code, path) = line.split_once('\t')?;
        (u32::from_str_radix(code, 16) == Ok(glyph.into())).then_some(path)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::icons::render_on;
    use oddsnap_pages::{pages, Icon};

    #[test]
    fn every_icon_of_the_pages_is_there() {
        let of_rows = pages().iter().flat_map(|page| &page.groups).flat_map(|group| &group.rows).filter_map(|row| row.icon);
        let glyphs = pages().iter().map(|page| page.icon).chain(of_rows).filter_map(|icon| match icon {
            Icon::Glyph(glyph) => Some(glyph),
            Icon::Drawing(_) => None,
        });
        for glyph in glyphs.chain([ACCEPTED, CLEAR, GRIP, MORE, OPENS_PAGE, PICTURE, PLAY, SEARCH, VIDEO]) {
            let path = outline(glyph).unwrap_or_else(|| panic!("no icon {:x}: add it to Icons.ttf", u32::from(glyph)));
            let ink: u32 = render_on(path, 20.0, 20).into_iter().map(u32::from).sum();
            assert!((255 * 5..255 * 300).contains(&ink), "{:x}: {ink}", u32::from(glyph));
        }
    }

    #[test]
    fn the_logo_fits_its_square() {
        let logo = render_on(oddsnap_pages::LOGO, 40.0, 40);
        let is_inked = |x: usize, y: usize| logo[y * 40 + x] > 200;
        assert!(is_inked(20, 3) && !is_inked(20, 17) && !is_inked(20, 37));
    }
}
