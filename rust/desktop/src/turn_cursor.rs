//! The cursor for turning something, which no system has: the icon, with an edge so it shows on anything.

/// Black on white, not multiplied by how solid it is. Its middle is what it points at.
pub fn pixels(size: i32) -> Vec<u32> {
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
        (alpha << 24) | ((255 - cover(x, y)) * 0x01_0101)
    };
    (0..size).flat_map(|y| (0..size).map(move |x| (x, y))).map(|(x, y)| pixel(x, y)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_black_with_a_white_edge() {
        let pixels = pixels(32);
        // The lines are thin, so few pixels are only black.
        let solid = |light: std::ops::Range<u32>| pixels.iter().filter(|pixel| **pixel >> 24 > 200 && light.contains(&(**pixel & 0xFF))).count();
        assert!(solid(0..80) > 5 && solid(200..256) > 20 && pixels[0] >> 24 == 0, "{} {}", solid(0..80), solid(200..256));
    }
}
