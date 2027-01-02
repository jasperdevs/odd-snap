//! Pixels, and where letters are.

/// A letter has a start and an end, which macOS tells as places in the line: how far, for which half of a letter, and
/// whether it is where that starts. Not all have both, for example those that are one sign together with others.
pub fn edges(line: &str, stops: &[(f64, usize, bool)]) -> Vec<(i32, i32)> {
    let find = |units: std::ops::Range<usize>, is_start: bool| {
        let mut found = stops.iter().filter(|(_, unit, starts)| units.contains(unit) && *starts == is_start).map(|stop| stop.0.round() as i32);
        if is_start { found.next() } else { found.next_back() }
    };
    let (mut at, mut before) = (0, 0);
    let edge = |character: char| {
        let units = at..at + character.len_utf16();
        at = units.end;
        let start = find(units.clone(), true).unwrap_or(before);
        let end = find(units, false).unwrap_or(start);
        before = end;
        (start, end)
    };
    line.chars().map(edge).collect()
}

/// Before each letter, and after the last one.
pub fn carets(edges: &[(i32, i32)]) -> Vec<i32> {
    edges.iter().map(|edge| edge.0).chain([edges.last().map_or(0, |last| last.1)]).collect()
}

/// macOS gives colors that are multiplied by how solid they are.
pub fn divided(pixel: u32) -> u32 {
    let alpha = pixel >> 24;
    let part = |shift: u32| (((pixel >> shift & 255) * 255 + alpha / 2).checked_div(alpha).unwrap_or(0)).min(255) << shift;
    if alpha == 255 { pixel } else { alpha << 24 | part(16) | part(8) | part(0) }
}

/// The icon for turning with an edge, so it shows on anything. macOS has no such pointer.
pub fn turn_cursor(size: i32) -> Vec<u32> {
    let icon = size * 9 / 16;
    let mask = oddsnap_core::icons::IconCache::default().get("rotateRight", false, icon).to_vec();
    let start = (size - icon) / 2;
    let cover = |x: i32, y: i32| {
        let (x, y) = (x - start, y - start);
        if (0..icon).contains(&x) && (0..icon).contains(&y) { u32::from(mask[(y * icon + x) as usize]) } else { 0 }
    };
    let pixel = |x: i32, y: i32| {
        let near = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)));
        let alpha = near.map(|(dx, dy)| cover(x + dx, y + dy)).max().unwrap_or(0);
        // White with black on it.
        (alpha << 24) | ((255 - cover(x, y)) * 0x01_0101)
    };
    (0..size).flat_map(|y| (0..size).map(move |x| (x, y))).map(|(x, y)| pixel(x, y)).collect()
}

/// Puts a picture on another one, both not multiplied.
pub fn put(to: &mut [u32], width: i32, picture: &oddsnap_core::image::Image, (left, top): (i32, i32)) {
    for (i, over) in picture.pixels.iter().enumerate() {
        let (x, y) = (left + i as i32 % picture.width, top + i as i32 / picture.width);
        let alpha = over >> 24;
        if alpha == 0 || x < 0 || x >= width || y < 0 {
            continue;
        }
        if let Some(under) = to.get_mut((y as usize) * width as usize + x as usize) {
            let part = |shift: u32| (((over >> shift & 255) * alpha + (*under >> shift & 255) * (255 - alpha) + 127) / 255) << shift;
            *under = 0xFF00_0000 | part(16) | part(8) | part(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::image::Image;

    #[test]
    fn letters_have_edges_in_both_directions() {
        // "aש": the second one is written from the right.
        let stops = [(0.0, 0, true), (10.2, 0, false), (10.2, 1, false), (19.7, 1, true)];
        assert_eq!(edges("aש", &stops), [(0, 10), (20, 10)]);
        assert_eq!(carets(&edges("aש", &stops)), [0, 20, 10]);
        assert_eq!(carets(&edges("", &[])), [0]);
    }

    #[test]
    fn halves_and_joined_signs_take_no_room() {
        // An emoji of two halves, one of several signs, and a letter.
        let line = "😀👨\u{200D}👩b";
        let stops = [(0.0, 0, true), (20.0, 1, false), (20.0, 2, true), (40.0, 6, false), (40.0, 7, true), (48.0, 7, false)];
        assert_eq!(edges(line, &stops), [(0, 20), (20, 20), (20, 20), (20, 40), (40, 48)]);
    }

    #[test]
    fn colors_come_back_from_being_multiplied() {
        assert_eq!([divided(0x8080_0000), divided(0), divided(0xFF12_3456)], [0x80FF_0000, 0, 0xFF12_3456]);
    }

    #[test]
    fn the_cursor_for_turning_is_black_with_a_white_edge() {
        let pixels = turn_cursor(32);
        let has = |is_dark: bool| pixels.iter().any(|pixel| pixel >> 24 > 100 && if is_dark { pixel & 255 < 100 } else { pixel & 255 > 200 });
        assert!(has(true) && has(false) && pixels[0] >> 24 == 0);
    }

    #[test]
    fn a_pointer_is_put_on_a_picture_and_may_hang_over_its_edge() {
        let pointer = Image { pixels: vec![0xFFFF_FFFF, 0x80FF_FFFF, 0, 0xFF01_0203], width: 2, height: 2 };
        let mut picture = vec![0xFF00_0000; 4];
        put(&mut picture, 2, &pointer, (0, 0));
        assert_eq!(picture, [0xFFFF_FFFF, 0xFF80_8080, 0xFF00_0000, 0xFF01_0203]);
        for at in [(-1, -1), (1, 1), (5, 5), (-9, 0)] {
            put(&mut [0; 4], 2, &pointer, at);
        }
    }
}
