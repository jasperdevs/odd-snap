//! Opens pictures from files and from the clipboard.

use crate::webp;
use image::metadata::Orientation;
use image::{ImageDecoder, ImageReader, Limits};
use oddsnap_core::image::Image;
use oddsnap_core::{at_once, png_file};
use std::io::Cursor;
use std::path::Path;

pub const ENDINGS: [&str; 6] = ["png", "jpg", "jpeg", "bmp", "webp", "gif"];
/// What a file can be written again as. A GIF would lose colors.
pub const WRITABLE: [&str; 5] = ["png", "jpg", "jpeg", "bmp", "webp"];

pub const NOT_READ: &str = "The file is not a picture OddSnap can read.";

pub fn is_picture(path: &Path) -> bool {
    has_ending(path, &ENDINGS)
}

pub fn can_replace(path: &Path) -> bool {
    has_ending(path, &WRITABLE)
}

fn has_ending(path: &Path, endings: &[&str]) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| endings.iter().any(|one| e.eq_ignore_ascii_case(one)))
}

/// The error is for the user, below "OddSnap could not open this image."
pub fn file(path: &Path) -> Result<Image, String> {
    read(&oddsnap_core::patient::read(path).map_err(|error| error.to_string())?)
}

/// What the file is counts, not its name. The first picture, if it moves. Turned as the camera was held.
pub fn read(file: &[u8]) -> Result<Image, String> {
    let (image, turn) = if webp::is_webp(file) {
        let turn = webp::exif(file).and_then(Orientation::from_exif_chunk);
        (webp::read(file).ok_or(NOT_READ)?, turn.unwrap_or(Orientation::NoTransforms))
    } else if let Some(own) = png_file::read(file) {
        (own, Orientation::NoTransforms)
    } else {
        decode(file).ok_or(NOT_READ)?
    };
    Ok(turned(image, turn))
}

fn decode(file: &[u8]) -> Option<(Image, Orientation)> {
    let mut reader = ImageReader::new(Cursor::new(file)).with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(2 << 30);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    let turn = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let (width, height) = decoder.dimensions();
    let color = decoder.color_type();
    let size = usize::try_from(decoder.total_bytes()).ok().filter(|size| *size <= 2 << 30)?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(size).ok()?;
    bytes.resize(size, 0);
    // Of a file that was cut off, what is there is still shown.
    if decoder.read_image(&mut bytes).is_err() && bytes.iter().all(|b| *b == 0) {
        return None;
    }
    let channels = color.channel_count() as usize;
    let wide = color.bytes_per_pixel() as usize / channels;
    if wide > 2 {
        return None;
    }
    // The more important half of a number of two bytes.
    let high = if cfg!(target_endian = "little") { wide - 1 } else { 0 };
    let count = bytes.len() / (channels * wide);
    let mut pixels = Vec::new();
    pixels.try_reserve_exact(count).ok()?;
    pixels.resize(count, 0);
    at_once::rows(&mut pixels, width as usize, at_once::threads_for(count), |first, to| {
        let from = &bytes[first * width as usize * channels * wide..];
        match (channels, wide) {
            // Nearly every file.
            (3, 1) => to.iter_mut().zip(from.chunks_exact(3)).for_each(|(to, p)| *to = 0xFF00_0000 | u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2])),
            (4, 1) => to.iter_mut().zip(from.chunks_exact(4)).for_each(|(to, p)| *to = u32::from_be_bytes([p[3], p[0], p[1], p[2]])),
            _ => to.iter_mut().zip(from.chunks_exact(channels * wide)).for_each(|(to, p)| {
                let at = |i: usize| u32::from(p[i * wide + high]);
                let (r, g, b) = if channels < 3 { (at(0), at(0), at(0)) } else { (at(0), at(1), at(2)) };
                let a = if channels.is_multiple_of(2) { at(channels - 1) } else { 255 };
                *to = a << 24 | r << 16 | g << 8 | b;
            }),
        }
    });
    Some((Image { pixels, width: width.try_into().ok()?, height: height.try_into().ok()? }, turn))
}

fn turned(image: Image, turn: Orientation) -> Image {
    use Orientation::*;
    let (w, h) = (image.width, image.height);
    let sideways = matches!(turn, Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH);
    let (width, height) = if sideways { (h, w) } else { (w, h) };
    let from = |x: i32, y: i32| match turn {
        NoTransforms => (x, y),
        FlipHorizontal => (w - 1 - x, y),
        Rotate180 => (w - 1 - x, h - 1 - y),
        FlipVertical => (x, h - 1 - y),
        Rotate90FlipH => (y, x),
        Rotate90 => (y, h - 1 - x),
        Rotate270FlipH => (w - 1 - y, h - 1 - x),
        Rotate270 => (w - 1 - y, x),
    };
    if turn == NoTransforms {
        return image;
    }
    let pixels = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    let pixels = pixels.map(|(x, y)| from(x, y)).map(|(x, y)| image.pixels[(y * w + x) as usize]).collect();
    Image { pixels, width, height }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::image::Format;

    fn sample() -> Image {
        Image { pixels: (0..30 * 20).map(|i| 0xFF00_0000 | (i * 7919)).collect(), width: 30, height: 20 }
    }

    #[test]
    fn what_was_saved_can_be_opened() {
        for format in [Format::Png, Format::Bmp] {
            assert!(read(&sample().file(format, 90).unwrap()).unwrap() == sample(), "{format:?}");
        }
        let jpeg = read(&sample().file(Format::Jpeg, 90).unwrap()).unwrap();
        assert_eq!((jpeg.width, jpeg.height), (30, 20));
        let clear = Image { pixels: vec![0x8012_3456, 0, 0xFFFF_FFFF, 0x0100_0000], width: 2, height: 2 };
        assert!(read(&clear.png().unwrap()).unwrap() == clear);
    }

    #[test]
    fn a_jpeg_in_strips_holds_what_each_strip_does_alone() {
        let (width, height) = (700, 900);
        let whole = Image { pixels: (0..width * height).map(|i: i32| 0xFF00_0000 | ((i % width) * 90 / (1 + i / width / 50)) as u32 & 0x3F_7F3F).collect(), width, height };
        let all = read(&whole.file(Format::Jpeg, 92).unwrap()).unwrap();
        for (i, rows) in whole.pixels.chunks(128 * width as usize).enumerate() {
            let one = Image { pixels: rows.to_vec(), width, height: rows.len() as i32 / width };
            let one = read(&one.file(Format::Jpeg, 92).unwrap()).unwrap();
            assert!(all.pixels[i * 128 * width as usize..][..rows.len()] == one.pixels, "{i}");
        }
    }

    #[test]
    fn a_damaged_file_is_refused_or_partly_shown() {
        let photo = Image { pixels: (0..90 * 60).map(|i: u32| i.wrapping_mul(2_654_435_761) | 0xFF00_0000).collect(), width: 90, height: 60 };
        let mut whole: Vec<_> = [Format::Png, Format::Bmp, Format::Jpeg].map(|format| photo.file(format, 80).unwrap()).into();
        whole.push(webp::write(&photo).unwrap());
        let mut gif = Vec::new();
        let frame = image::Frame::new(image::RgbaImage::from_pixel(90, 60, image::Rgba([9, 90, 200, 255])));
        image::codecs::gif::GifEncoder::new(&mut gif).encode_frames([frame.clone(), frame]).unwrap();
        whole.push(gif);
        let mut dice = 7_u64;
        let mut roll = |most: usize| {
            dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (dice >> 33) as usize % most
        };
        for _ in 0..6000 {
            let mut file = whole[roll(whole.len())].clone();
            for _ in 0..=roll(5) {
                let end = if roll(3) == 0 { file.len() } else { 70 };
                let at = roll(end);
                let any = roll(256) as u8;
                file[at] = [0, 1, 0x7F, 0x80, 0xFF, any][roll(6)];
            }
            if roll(4) == 0 {
                let length = roll(file.len());
                file.truncate(length);
            }
            if let Ok(picture) = read(&file) {
                assert_eq!(picture.pixels.len(), picture.width as usize * picture.height as usize);
            }
        }
    }

    #[test]
    fn a_photo_is_turned_as_the_camera_was_held() {
        // What a camera writes when it is held upright: turn it to the right.
        let mut exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".to_vec();
        let mut jpeg = sample().file(Format::Jpeg, 95).unwrap();
        let plain = read(&jpeg).unwrap();
        let mut part = b"\xFF\xE1".to_vec();
        part.extend((exif.len() as u16 + 8).to_be_bytes());
        part.extend(b"Exif\0\0");
        part.append(&mut exif);
        jpeg.splice(2..2, part);
        let turned = read(&jpeg).unwrap();
        assert_eq!((turned.width, turned.height), (20, 30));
        assert_eq!(turned.pixels[19], plain.pixels[0]);
        assert_eq!(turned.pixels[0], plain.pixels[19 * 30]);
    }

    #[test]
    fn only_pictures_are_opened() {
        assert!(is_picture(Path::new("a.JPEG")) && is_picture(Path::new("C:/x/b.gif")));
        assert!(!is_picture(Path::new("a.tiff")) && !is_picture(Path::new("png")));
        assert!(can_replace(Path::new("a.webp")) && !can_replace(Path::new("a.gif")));
        assert_eq!(read(b"hello"), Err(NOT_READ.to_owned()));
        assert_eq!(read(b""), Err(NOT_READ.to_owned()));
    }
}
