//! Pixels of pictures as this package needs them, and reading picture files.

use crate::{Error, Result};
use oddsnap_core::image::Image;
use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
use zune_jpeg::JpegDecoder;

/// Blue, green, red and alpha.
pub fn channels(pixel: u32) -> [u8; 4] {
    pixel.to_le_bytes()
}

/// A part of 255.
pub fn part(value: u32, of: u32) -> u32 {
    (value * of + 127) / 255
}

/// The color again after it was multiplied by its alpha. GDI+ rounds down here, which shows in the end.
pub fn undo(value: u32, alpha: u32) -> u32 {
    0xFF_0000u32.checked_div(alpha).map_or(0, |times| ((value * times) >> 16).min(255))
}

/// Colors multiplied by their alpha.
pub fn multiplied(pixel: u32) -> [u8; 4] {
    let [b, g, r, a] = channels(pixel);
    let part = |color: u8| part(color.into(), a.into()) as u8;
    [part(b), part(g), part(r), a]
}

pub fn divided([b, g, r, a]: [u8; 4]) -> u32 {
    let undo = |color: u8| undo(color.into(), a.into()) as u8;
    u32::from_le_bytes([undo(b), undo(g), undo(r), a])
}

/// What copying a picture with GDI+ makes of it: nearly see-through colors are not what they were. The C# app does it
/// to each sticker, so without it the files would differ.
pub fn copied(picture: &Image) -> Image {
    let copy = |pixel: &u32| if pixel >> 24 == 255 { *pixel } else { divided(multiplied(*pixel)) };
    Image { pixels: picture.pixels.iter().map(copy).collect(), ..*picture }
}

pub fn png(picture: &Image) -> Result<Vec<u8>> {
    picture.png().ok_or_else(|| Error::new("The picture could not be saved."))
}

/// A PNG or JPEG file.
pub fn read(file: &[u8]) -> Result<Image> {
    let bad = |error: String| Error::new(format!("The picture cannot be read: {error}"));
    if file.starts_with(&[0xFF, 0xD8]) {
        return read_jpeg(file).map_err(bad);
    }
    read_png(file).map_err(|error| bad(error.to_string()))
}

fn read_png(file: &[u8]) -> std::result::Result<Image, png::DecodingError> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info()?;
    let mut bytes = vec![0; reader.output_buffer_size().ok_or(png::DecodingError::LimitsExceeded)?];
    let info = reader.next_frame(&mut bytes)?;
    let bytes = &bytes[..info.buffer_size()];
    let pixels = match info.color_type {
        png::ColorType::GrayscaleAlpha => bytes.chunks_exact(2).map(|p| u32::from_le_bytes([p[0], p[0], p[0], p[1]])).collect(),
        _ => bytes.chunks_exact(4).map(|p| u32::from_le_bytes([p[2], p[1], p[0], p[3]])).collect(),
    };
    Ok(Image { pixels, width: info.width as i32, height: info.height as i32 })
}

fn read_jpeg(file: &[u8]) -> std::result::Result<Image, String> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(file), options);
    let bytes = decoder.decode().map_err(|error| error.to_string())?;
    let (width, height) = decoder.dimensions().ok_or("It has no size.")?;
    let pixels = bytes.chunks_exact(3).map(|p| u32::from_le_bytes([p[2], p[1], p[0], 255])).collect();
    Ok(Image { pixels, width: width as i32, height: height as i32 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::noise;
    use oddsnap_core::image::Format;

    #[test]
    fn a_file_keeps_every_pixel() {
        let picture = noise(41, 30, true);
        assert_eq!(read(&png(&picture).unwrap()).unwrap(), picture);
        let whole = noise(41, 30, false);
        assert_eq!(read(&png(&whole).unwrap()).unwrap(), whole);
        assert!(read(b"no picture").is_err());
    }

    #[test]
    fn reads_a_jpeg() {
        let picture = Image { pixels: vec![0xFF20_80C0; 400], width: 20, height: 20 };
        let read = read(&picture.file(Format::Jpeg, 100).unwrap()).unwrap();
        assert_eq!((read.width, read.height), (20, 20));
        assert!(channels(read.pixels[200]).iter().zip(channels(0xFF20_80C0)).all(|(a, b)| a.abs_diff(b) < 4));
    }
}
