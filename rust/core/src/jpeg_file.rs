//! Writes JPEG with all of the processor: in strips, with a mark between them that every program knows.

use crate::at_once;
use jpeg_encoder::{Encoder, ImageBuffer, JpegColorType};

/// How high a strip is. A multiple of the largest square that is packed together, so nothing changes at its edge.
const STRIP: usize = 128;

struct Strip<'a, F> {
    pixels: &'a [u32],
    width: u16,
    color: F,
}

impl<F: Fn(u32) -> u32> ImageBuffer for Strip<'_, F> {
    fn get_jpeg_color_type(&self) -> JpegColorType {
        JpegColorType::Ycbcr
    }

    fn width(&self) -> u16 {
        self.width
    }

    fn height(&self) -> u16 {
        (self.pixels.len() / usize::from(self.width)) as u16
    }

    fn fill_buffers(&self, y: u16, buffers: &mut [Vec<u8>; 4]) {
        let width = usize::from(self.width);
        let row = &self.pixels[usize::from(y) * width..][..width];
        // As `rgb_to_ycbcr` of the package, but one channel after another, which the processor can do at once.
        let part = |p: u32, of: [i32; 3], more: i32| {
            let p = (self.color)(p);
            let [b, g, r] = [0, 8, 16].map(|shift| (p >> shift & 255) as i32);
            ((of[0] * r + of[1] * g + of[2] * b + more + 0x7FFF) >> 16) as u8
        };
        buffers[0].extend(row.iter().map(|p| part(*p, [19_595, 38_470, 7_471], 0)));
        buffers[1].extend(row.iter().map(|p| part(*p, [-11_059, -21_709, 32_768], 128 << 16)));
        buffers[2].extend(row.iter().map(|p| part(*p, [32_768, -27_439, -5_329], 128 << 16)));
    }
}

/// `color` gives each pixel without anything see-through. None when it is too large for the format.
pub fn write(pixels: &[u32], width: i32, height: i32, quality: u8, color: impl Fn(u32) -> u32 + Sync) -> Option<Vec<u8>> {
    let (wide, high) = (u16::try_from(width).ok()?, u16::try_from(height).ok()?);
    if wide == 0 || high == 0 || pixels.len() != usize::from(wide) * usize::from(high) {
        return None;
    }
    let square = if quality < 90 { 16 } else { 8 };
    let across = usize::from(wide).div_ceil(square);
    // The number of squares in a strip has to fit into two bytes.
    let rows = (STRIP / square).min(65_535 / across) * square;
    let strips: Vec<&[u32]> = pixels.chunks(rows * usize::from(wide)).collect();
    let files = at_once::each(strips.len(), at_once::threads_for(pixels.len()), |i| {
        let mut file = Vec::with_capacity(strips[i].len() / 8 + 1024);
        Encoder::new(&mut file, quality).encode_image(Strip { pixels: strips[i], width: wide, color: &color }).ok()?;
        Some(file)
    });
    let files: Vec<Vec<u8>> = files.into_iter().collect::<Option<_>>()?;
    let [first, .., _] = &files[..] else { return files.into_iter().next() };

    let (size, scan, data) = places(first)?;
    let mut file = Vec::with_capacity(files.iter().map(Vec::len).sum());
    file.extend_from_slice(&first[..scan]);
    file[size..size + 2].copy_from_slice(&high.to_be_bytes());
    file.extend([0xFF, 0xDD, 0, 4]);
    file.extend(u16::to_be_bytes((across * rows / square) as u16));
    file.extend_from_slice(&first[scan..data]);
    for (i, strip) in files.iter().enumerate() {
        if i > 0 {
            file.extend([0xFF, 0xD0 + ((i - 1) % 8) as u8]);
        }
        // All have the same beginning, and two bytes at the end.
        file.extend_from_slice(strip.get(data..strip.len() - 2)?);
    }
    file.extend([0xFF, 0xD9]);
    Some(file)
}

/// Where the height is, where the part before the pixels starts, and where the pixels do.
fn places(file: &[u8]) -> Option<(usize, usize, usize)> {
    let (mut at, mut size) = (2, None);
    loop {
        let [0xFF, kind, high, low] = *file.get(at..at + 4)? else { return None };
        let end = at + 2 + usize::from(u16::from_be_bytes([high, low]));
        match kind {
            0xC0 => size = Some(at + 5),
            0xDA => return Some((size?, at, end)),
            _ => {}
        }
        at = end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_hold_the_same_as_one_piece() {
        for (width, height) in [(50, 40), (500, 129), (333, 1030), (9000, 300)] {
            let pixels: Vec<u32> = (0..width * height).map(|i: i32| 0xFF00_0000 | ((i.wrapping_mul(7919) as u32 >> 3 & 0x1F1F1F) + (i % width / 7) as u32 * 0x01_0301)).collect();
            for quality in [70, 85, 92] {
                let mut plain = Vec::new();
                let rgb: Vec<u8> = pixels.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
                Encoder::new(&mut plain, quality).encode(&rgb, width as u16, height as u16, jpeg_encoder::ColorType::Rgb).unwrap();
                let file = write(&pixels, width, height, quality, |p| p).unwrap();
                assert!(file.len() <= plain.len() + plain.len() / 100 + 20, "{} {}", file.len(), plain.len());
                if height <= STRIP as i32 {
                    assert!(file == plain);
                }
                // What is packed is the same: see the test with a reader in the package for pictures.
                let (_, _, data) = places(&plain).unwrap();
                let (_, _, own) = places(&file).unwrap();
                assert_eq!(own - data, if height > STRIP as i32 { 6 } else { 0 });
            }
        }
        assert!(write(&[0; 70_000], 70_000, 1, 80, |p| p).is_none());
    }
}
