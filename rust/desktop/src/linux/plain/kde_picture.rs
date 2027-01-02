//! The pixels that KDE sends.

use oddsnap_core::image::Image;

/// None when the colors are kept in a way that is not known here. `format` is a number of QImage. The screen has nothing
/// see-through, so only the order of the colors matters.
pub fn read(bytes: &[u8], width: u32, height: u32, stride: u32, format: u32) -> Option<Image> {
    let is_red_first = match format {
        4..=6 => false,
        16..=18 => true,
        _ => return None,
    };
    let (row, stride) = (width as usize * 4, stride as usize);
    if row == 0 || stride < row || bytes.len() < stride.checked_mul(height as usize)? {
        return None;
    }
    let pixels = bytes.chunks_exact(stride).take(height as usize).flat_map(|line| line[..row].chunks_exact(4)).map(|pixel| {
        // By bytes: Rust 1.95 never finishes an optimized build when this is done with shifts.
        let (blue, red) = if is_red_first { (pixel[2], pixel[0]) } else { (pixel[0], pixel[2]) };
        u32::from_le_bytes([blue, pixel[1], red, 0xFF])
    });
    Some(Image { pixels: pixels.collect(), width: width as i32, height: height as i32 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_orders_of_colors_are_read() {
        let bytes = [1, 2, 3, 0, 4, 5, 6, 0, 9, 9, 7, 8, 9, 0, 1, 1, 1, 0, 9, 9];
        let picture = read(&bytes, 2, 2, 10, 4).unwrap();
        assert_eq!((picture.width, picture.height, picture.pixels), (2, 2, vec![0xFF03_0201, 0xFF06_0504, 0xFF09_0807, 0xFF01_0101]));
        assert_eq!(read(&bytes, 2, 2, 10, 18).unwrap().pixels[0], 0xFF01_0203);
        assert_eq!(read(&bytes, 2, 2, 10, 24), None);
        assert_eq!(read(&bytes, 2, 3, 10, 4), None);
    }
}
