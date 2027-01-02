//! Turns what a monitor shows into an ordinary picture: HDR into normal colors, and turned monitors upright.

/// How far a monitor is turned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    No,
    Quarter,
    Half,
    ThreeQuarters,
}

impl Turn {
    pub fn is_sideways(self) -> bool {
        matches!(self, Turn::Quarter | Turn::ThreeQuarters)
    }

    /// `width` and `height` are those of the picture as it comes from the graphics card.
    pub fn upright(self, pixels: Vec<u32>, width: usize, height: usize) -> Vec<u32> {
        let (w, h) = if self.is_sideways() { (height, width) } else { (width, height) };
        let from = |x: usize, y: usize| match self {
            Turn::No => (x, y),
            Turn::Quarter => (y, height - 1 - x),
            Turn::Half => (width - 1 - x, height - 1 - y),
            Turn::ThreeQuarters => (width - 1 - y, x),
        };
        if self == Turn::No {
            return pixels;
        }
        let mut upright = Vec::with_capacity(pixels.len());
        for y in 0..h {
            upright.extend((0..w).map(|x| {
                let (x, y) = from(x, y);
                pixels[y * width + x]
            }));
        }
        upright
    }
}

/// Whether nearly nothing is in a picture, which is what Windows gives for a game or a video that it cannot copy.
/// Looks only at a few pixels.
pub fn is_black(pixels: &[u32], width: usize) -> bool {
    is_black_part(pixels, width, width, pixels.len() / width.max(1))
}

/// Sample one monitor without copying its rows. The slice starts at its top left pixel.
pub fn is_black_part(pixels: &[u32], stride: usize, width: usize, height: usize) -> bool {
    let (across, down) = ((width / 12).max(1), (height / 12).max(1));
    let (mut all, mut black) = (0, 0);
    for y in (0..height).step_by(down) {
        for pixel in pixels[y * stride..][..width].iter().step_by(across) {
            let [b, g, r, a] = pixel.to_le_bytes();
            all += 1;
            black += usize::from(a <= 4 || r <= 6 && g <= 6 && b <= 6);
        }
    }
    black * 10 >= all * 9
}

/// The value of a number with 16 bits.
fn half(bits: u16) -> f32 {
    let (exponent, part) = (i32::from(bits >> 10 & 31), f32::from(bits & 1023) / 1024.0);
    let size = match exponent {
        0 => part * 2f32.powi(-14),
        31 => f32::INFINITY,
        _ => (1.0 + part) * 2f32.powi(exponent - 15),
    };
    if bits >> 15 == 1 { -size } else { size }
}

fn encode(light: f32) -> u32 {
    let light = light.clamp(0.0, 1.0);
    let value = if light <= 0.0031308 { light * 12.92 } else { 1.055 * light.powf(1.0 / 2.4) - 0.055 };
    (value * 255.0 + 0.5) as u32
}

/// Makes normal colors of HDR ones. White stays white, and what is brighter keeps its hue instead of being cut off.
pub struct Mapper {
    white: f32,
    /// The answer for each possible number up to white, which is nearly all there is on a screen.
    quick: Vec<u8>,
}

impl Mapper {
    /// `white` is how bright paper white is on the monitor, in multiples of 80 nits.
    pub fn new(white: f32) -> Self {
        let white = if white.is_finite() && white > 0.0 { white } else { 1.0 };
        Self { white, quick: (0..=u16::MAX).map(|bits| encode(half(bits) / white) as u8).collect() }
    }

    pub fn white(&self) -> f32 {
        self.white
    }

    /// A pixel of four numbers with 16 bits: red, green, blue, and one that is not used.
    pub fn map(&self, pixel: [u16; 4]) -> u32 {
        let [r, g, b, _] = pixel;
        // Among numbers that are not negative, a larger one also has larger bits.
        let brightest = half([r, g, b].into_iter().filter(|bits| bits >> 15 == 0).max().unwrap_or(0));
        let [r, g, b] = if brightest <= self.white {
            [r, g, b].map(|bits| u32::from(self.quick[bits as usize]))
        } else {
            // All three together, which is what keeps the hue.
            let brightest = brightest.min(65504.0);
            [r, g, b].map(|bits| encode(half(bits).min(65504.0) / brightest))
        };
        0xFF00_0000 | r << 16 | g << 8 | b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_of_nothing_is_black() {
        let mut pixels = vec![0xFF00_0000; 240 * 120];
        assert!(is_black(&pixels, 240) && is_black(&[], 0));
        pixels[..240 * 8].fill(0xFFFF_FFFF);
        assert!(is_black(&pixels, 240)); // a bar at the top is not enough
        pixels[..240 * 40].fill(0xFF20_2020);
        assert!(!is_black(&pixels, 240));
        assert!(is_black(&[0x00FF_FFFF; 100], 10)); // nothing is seen of it
    }

    #[test]
    fn only_the_monitor_in_question_counts() {
        let mut pixels = vec![0xFFFF_FFFF; 57 * 32];
        for row in pixels.chunks_exact_mut(57).skip(7) {
            row[16..].fill(0xFF00_0000);
        }
        assert!(is_black_part(&pixels[7 * 57 + 16..], 57, 41, 25));
        assert!(!is_black_part(&pixels[7 * 57..], 57, 16, 25));
        assert!(!is_black_part(&pixels[16..], 57, 41, 7));
    }

    #[test]
    fn numbers_with_16_bits() {
        assert_eq!([0x0000, 0x3C00, 0x4000, 0x3800, 0xBC00, 0x7BFF].map(half), [0.0, 1.0, 2.0, 0.5, -1.0, 65504.0]);
        assert!((half(0x0001) - 5.96e-8).abs() < 1e-9);
    }

    #[test]
    fn white_stays_white_and_highlights_keep_their_hue() {
        let one = Mapper::new(1.0);
        assert_eq!(one.map([0x3C00, 0x3C00, 0x3C00, 0]), 0xFFFF_FFFF);
        assert_eq!(one.map([0, 0, 0, 0]), 0xFF00_0000);
        // Half the light is not half the number.
        assert_eq!(one.map([0x3800, 0x3800, 0x3800, 0]), 0xFFBC_BCBC);
        // 2, 1, 0 has the hue of 1, a half, 0.
        assert_eq!(one.map([0x4000, 0x3C00, 0, 0]), one.map([0x3C00, 0x3800, 0, 0]));
        // With white at 2, that is no highlight.
        assert_eq!(Mapper::new(2.0).map([0x4000, 0x4000, 0x4000, 0]), 0xFFFF_FFFF);
        // Colors that a normal monitor does not have.
        assert_eq!(one.map([0x3C00, 0xB800, 0, 0]), 0xFFFF_0000);
        assert_eq!(one.map([0x7C00, 0, 0, 0]), 0xFFFF_0000);
    }

    #[test]
    fn turned_monitors_come_out_upright() {
        // 1 2 3
        // 4 5 6
        let picture = vec![1, 2, 3, 4, 5, 6];
        assert_eq!(Turn::Quarter.upright(picture.clone(), 3, 2), [4, 1, 5, 2, 6, 3]);
        assert_eq!(Turn::Half.upright(picture.clone(), 3, 2), [6, 5, 4, 3, 2, 1]);
        assert_eq!(Turn::ThreeQuarters.upright(picture.clone(), 3, 2), [3, 6, 2, 5, 1, 4]);
        assert_eq!(Turn::No.upright(picture.clone(), 3, 2), picture);
    }
}
