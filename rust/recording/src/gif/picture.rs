//! One picture of a GIF: only the part that changed, with the colors that suit it best.

use super::colors::Colors;
use super::packed::Packer;
use crate::Size;
use oddsnap_core::geometry::Rect;

const COLOR: u32 = 0xFF_FFFF;
/// Where the time of a picture is, from its start.
pub const DELAY_AT: usize = 4;

/// What one thread needs to make them, kept because asking for it each time takes longer.
#[derive(Default)]
pub struct Painter {
    colors: Colors,
    packer: Packer,
    indexes: Vec<u8>,
    /// What the pixels of the next row still have to make up for.
    below: Vec<[i32; 3]>,
}

fn is_same(a: u32, b: u32) -> bool {
    (a ^ b) & COLOR == 0
}

fn row(from: &[u32], size: Size, part: Rect, y: i32) -> &[u32] {
    &from[y as usize * size.w as usize + part.x as usize..][..part.w as usize]
}

/// Everything that is another color than before.
pub fn changed(pixels: &[u32], before: &[u32], size: Size) -> Rect {
    let w = size.w as usize;
    let rows = || pixels.chunks_exact(w).zip(before.chunks_exact(w));
    // Comparing all bytes of a row at once is fastest. Then the few that differ are looked at closely.
    let differs = |(a, b): (&[u32], &[u32])| a != b && a.iter().zip(b).any(|(a, b)| !is_same(*a, *b));
    let Some(top) = rows().position(differs) else { return Rect::EMPTY };
    let bottom = rows().rposition(differs).map_or(top, |bottom| bottom + 1);
    let (mut left, mut right) = (w, 0);
    for (a, b) in rows().take(bottom).skip(top) {
        left = a[..left].iter().zip(b).position(|(a, b)| !is_same(*a, *b)).unwrap_or(left);
        right += a[right..].iter().zip(&b[right..]).rposition(|(a, b)| !is_same(*a, *b)).map_or(0, |last| last + 1);
    }
    Rect::edges(left as i32, top as i32, right as i32, bottom as i32)
}

impl Painter {
    /// `before` is the picture before it, if that is still there where nothing is drawn now. `delay` is in hundredths of
    /// a second.
    pub fn paint(&mut self, pixels: &[u32], before: Option<&[u32]>, size: Size, delay: u16) -> Vec<u8> {
        let all = Rect::new(0, 0, size.w, size.h);
        let part = before.map_or(all, |before| changed(pixels, before, size));
        if part.is_empty() {
            return self.nothing(delay);
        }
        let row = |from, y| row(from, size, part, y);
        self.colors.clear();
        for y in part.y..part.bottom() {
            self.count(row(pixels, y), before.map(|before| row(before, y)));
        }
        let is_exact = self.colors.choose();
        let same = self.colors.palette.len();
        self.indexes.clear();
        self.below.clear();
        self.below.resize(part.w as usize + 2, [0; 3]);
        for y in part.y..part.bottom() {
            let (pixels, before) = (row(pixels, y), before.map(|before| row(before, y)));
            if is_exact { self.take_exactly(pixels, before, same as u8) } else { self.take_nearest(pixels, before, same as u8) }
        }

        // One more for what stays as it was.
        let bits = (same + 1).next_power_of_two().trailing_zeros().max(2);
        let mut output = Vec::with_capacity(1024 + self.indexes.len() / 4);
        begin(&mut output, part, delay, bits, same as u8);
        for i in 0..1 << bits {
            let [b, g, r, _] = self.colors.palette.get(i).map_or([0; 4], |color| color.to_le_bytes());
            output.extend([r, g, b]);
        }
        self.packer.pack(&self.indexes, bits, &mut output);
        output
    }

    /// The smallest picture there is: a pixel that stays as it was.
    fn nothing(&mut self, delay: u16) -> Vec<u8> {
        let mut output = Vec::with_capacity(40);
        begin(&mut output, Rect::new(0, 0, 1, 1), delay, 2, 0);
        output.extend([0; 12]);
        self.packer.pack(&[0], 2, &mut output);
        output
    }

    fn count(&mut self, pixels: &[u32], before: Option<&[u32]>) {
        let (mut last, mut times) = (0, 0);
        let mut see = |pixel: u32| {
            if is_same(pixel, last) {
                times += 1;
            } else {
                if times > 0 {
                    self.colors.count(last, times);
                }
                (last, times) = (pixel, 1);
            }
        };
        match before {
            None => pixels.iter().for_each(|pixel| see(*pixel)),
            Some(before) => pixels.iter().zip(before).filter(|(pixel, before)| !is_same(**pixel, **before)).for_each(|(pixel, _)| see(*pixel)),
        }
        if times > 0 {
            self.colors.count(last, times);
        }
    }

    fn take_exactly(&mut self, pixels: &[u32], before: Option<&[u32]>, same: u8) {
        let (mut last, mut index) = (None, 0);
        for (x, pixel) in pixels.iter().enumerate() {
            if before.is_some_and(|before| is_same(*pixel, before[x])) {
                self.indexes.push(same);
                continue;
            }
            if last != Some(*pixel) {
                (last, index) = (Some(*pixel), self.colors.exact(pixel | 0xFF00_0000));
            }
            self.indexes.push(index);
        }
    }

    /// What a color is off goes to the pixels beside and below it, a half and two quarters, so areas look right from
    /// further away. A pixel whose color is there keeps that, or flat areas near text and pictures would get dots.
    fn take_nearest(&mut self, pixels: &[u32], before: Option<&[u32]>, same: u8) {
        let Self { colors, indexes, below, .. } = self;
        let mut beside = [0i32; 3];
        // What was under the pixel before this one, which gets another part yet.
        let mut left = [0i32; 3];
        for (x, pixel) in pixels.iter().enumerate() {
            let owed = below[x + 1];
            let mut off = [0i32; 3];
            let index = if before.is_some_and(|before| is_same(*pixel, before[x])) {
                same
            } else {
                let index = colors.nearest(*pixel);
                if is_same(colors.palette[usize::from(index)], *pixel) {
                    index
                } else {
                    let wanted = [0, 1, 2].map(|i| ((pixel >> (i * 8) & 255) as i32 + beside[i] + owed[i]).clamp(0, 255));
                    let index = colors.nearest((wanted[0] | wanted[1] << 8 | wanted[2] << 16) as u32);
                    let color = colors.palette[usize::from(index)];
                    off = [0, 1, 2].map(|i| wanted[i] - (color >> (i * 8) & 255) as i32);
                    index
                }
            };
            indexes.push(index);
            let quarter = off.map(|off| off >> 2);
            below[x] = [0, 1, 2].map(|i| left[i] + quarter[i]);
            left = quarter;
            beside = [0, 1, 2].map(|i| off[i] - 2 * quarter[i]);
        }
        below[pixels.len()] = left;
    }
}

/// Everything up to the colors. What was there before stays where the picture has `same`.
pub fn begin(output: &mut Vec<u8>, part: Rect, delay: u16, bits: u32, same: u8) {
    output.extend([0x21, 0xF9, 4, 1 << 2 | 1]);
    output.extend(delay.to_le_bytes());
    output.extend([same, 0, 0x2C]);
    for side in [part.x, part.y, part.w, part.h] {
        output.extend((side as u16).to_le_bytes());
    }
    output.push(0x80 | (bits - 1) as u8);
}
