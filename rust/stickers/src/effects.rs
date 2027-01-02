//! The outline and shadow of a sticker. Both are the subject in one color, drawn many times beside itself.

use crate::picture::{channels, copied, multiplied, part, undo};
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;
use std::sync::Mutex;

const SHADOW_ROOM: i32 = 18;
const OUTLINE_ROOM: i32 = 4;
const OUTLINE: i32 = 3;
/// How far it is moved, right and down, and how strong it is.
const SHADOWS: [(i32, i32, f32); 3] = [(7, 8, 0.12), (5, 6, 0.09), (3, 4, 0.06)];
/// Parts of the picture that are looked at at once.
const CELL: usize = 16;

/// The subject in one color, moved by this much.
struct Copy {
    x: i32,
    y: i32,
    /// The gray and alpha for each alpha of the subject, multiplied.
    colors: [(u32, u32); 256],
}

fn colors(white: bool, strength: f32) -> [(u32, u32); 256] {
    std::array::from_fn(|alpha| {
        let gray = if white { undo(alpha as u32, alpha as u32) } else { 0 };
        // With more digits than the strength has: 0.06 is really a little less, which decides where it is rounded to.
        let alpha = (alpha as f64 * f64::from(strength) + 0.5) as u32;
        (part(gray, alpha), alpha)
    })
}

/// The sticker with what the user chose around it. It gets larger by the room for that.
pub fn with_effects(subject: &Image, outline: bool, shadow: bool) -> Image {
    if !outline && !shadow {
        return copied(subject);
    }
    let room = if shadow { SHADOW_ROOM } else { 0 } + if outline { OUTLINE_ROOM } else { 0 };
    let mut copies = Vec::new();
    if shadow {
        copies.extend(SHADOWS.map(|(x, y, strength)| Copy { x, y, colors: colors(false, strength) }));
    }
    if outline {
        let white = colors(true, 0.95);
        let near = (-OUTLINE..=OUTLINE).flat_map(|y| (-OUTLINE..=OUTLINE).map(move |x| (x, y)));
        copies.extend(near.filter(|(x, y)| (1..=OUTLINE * OUTLINE).contains(&(x * x + y * y))).map(|(x, y)| Copy { x, y, colors: white }));
    }

    let (width, height) = (subject.width + room * 2, subject.height + room * 2);
    let mut pixels = vec![0; width as usize * height as usize];
    draw_copies(subject, &copies, room, &mut pixels, width);
    for (y, row) in subject.pixels.chunks_exact(subject.width as usize).enumerate() {
        let start = (y + room as usize) * width as usize + room as usize;
        for (to, pixel) in pixels[start..].iter_mut().zip(row) {
            *to = over(*pixel, *to);
        }
    }
    Image { pixels, width, height }
}

fn over(pixel: u32, under: u32) -> u32 {
    let [b, g, r, a] = multiplied(pixel).map(u32::from);
    if a == 255 || under == 0 && a == 0 {
        return if a == 0 { 0 } else { pixel };
    }
    let old = channels(under).map(u32::from);
    let alpha = a + part(old[3], 255 - a);
    let mix = |color: u32, old_color: u32| undo(color + part(part(old_color, old[3]), 255 - a), alpha);
    alpha << 24 | mix(r, old[2]) << 16 | mix(g, old[1]) << 8 | mix(b, old[0])
}

/// The copies only show near the edges of the subject. Far from those there is nothing, or the subject covers them.
/// There are so many of them that every processor helps.
fn draw_copies(subject: &Image, copies: &[Copy], room: i32, pixels: &mut [u32], width: i32) {
    // The farthest that any copy is moved to each side.
    let far = copies.iter().fold(Rect::new(0, 0, 1, 1), |far, copy| far.union(Rect::new(copy.x, copy.y, 1, 1)));
    let height = pixels.len() as i32 / width;
    let bands = Mutex::new((0..height).step_by(CELL).zip(pixels.chunks_mut(CELL * width as usize)));
    let work = || loop {
        let Some((top, band)) = bands.lock().unwrap().next() else { return };
        for left in (0..width).step_by(CELL) {
            let cell = Rect::edges(left, top, width.min(left + CELL as i32), height.min(top + CELL as i32));
            let seen = Rect::edges(
                cell.x - room - far.right() + 1,
                cell.y - room - far.bottom() + 1,
                cell.right() - room - far.x,
                cell.bottom() - room - far.y,
            );
            if has_edge(subject, seen) {
                copies.iter().for_each(|copy| draw_copy(subject, copy, room, cell, band, width));
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 1..std::thread::available_parallelism().map_or(1, usize::from).min(height as usize / CELL + 1) {
            scope.spawn(work);
        }
        work();
    });
}

/// `band` has the rows of the cell, as wide as the whole picture.
fn draw_copy(subject: &Image, copy: &Copy, room: i32, cell: Rect, band: &mut [u32], width: i32) {
    let (move_x, move_y) = (room + copy.x, room + copy.y);
    let area = cell.intersect(Rect::new(move_x, move_y, subject.width, subject.height));
    for y in area.y..area.bottom() {
        let from = &subject.pixels[((y - move_y) * subject.width + area.x - move_x) as usize..];
        let to = &mut band[((y - cell.y) * width + area.x) as usize..][..area.w as usize];
        for (to, from) in to.iter_mut().zip(from) {
            let (gray, solid) = copy.colors[(from >> 24) as usize];
            if solid == 0 && *to == 0 {
                continue;
            }
            let rest = 255 - solid;
            let gray = gray + part(part(*to & 255, *to >> 24), rest);
            let solid = solid + part(*to >> 24, rest);
            *to = (solid << 24) | (undo(gray, solid) * 0x01_0101);
        }
    }
}

/// If the subject is not the same everywhere here. Outside the picture there is nothing.
fn has_edge(subject: &Image, area: Rect) -> bool {
    let inside = area.intersect(Rect::new(0, 0, subject.width, subject.height));
    if inside.is_empty() {
        return false;
    }
    let row = |y: i32| &subject.pixels[(y * subject.width + inside.x) as usize..][..inside.w as usize];
    let alpha = if inside == area { row(inside.y)[0] >> 24 } else { 0 };
    !matches!(alpha, 0 | 255) || (inside.y..inside.bottom()).any(|y| row(y).iter().any(|pixel| pixel >> 24 != alpha))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers are from the C# app, for a row of dots that are more and more there.
    #[test]
    fn looks_like_the_csharp_app() {
        let mut dots = Image { pixels: vec![0; 45], width: 15, height: 3 };
        for (i, pixel) in [0x0A_102030, 0x60_C04010, 0xFF_336699u32].into_iter().enumerate() {
            dots.pixels[15 + i * 5 + 2] = pixel;
        }
        let sum = |image: Image| image.pixels.iter().fold(0u32, |sum, pixel| sum.rotate_left(5).wrapping_mul(31) ^ pixel);
        let both = with_effects(&dots, true, true);
        assert_eq!((both.width, both.height), (15 + 44, 3 + 44));
        assert_eq!([(true, false), (false, true), (true, true)].map(|(outline, shadow)| sum(with_effects(&dots, outline, shadow))), SUMS);
        assert_eq!(with_effects(&dots, false, false).pixels[15 + 12], 0xFF_336699);
    }

    const SUMS: [u32; 3] = [0x269A_EF45, 0xB3C0_CAFC, 0x9365_0C09];
}
