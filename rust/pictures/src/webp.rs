//! WebP pictures. They are written without losing anything, like a PNG, and come out smaller.

use libwebp_sys as webp;
use oddsnap_core::image::Image;
use std::mem::MaybeUninit;

/// The format has no larger ones.
pub const LONGEST_SIDE: i32 = 16_383;

/// None when it is too large for the format, or there is no memory for it.
pub fn write(image: &Image) -> Option<Vec<u8>> {
    if image.width.max(image.height) > LONGEST_SIDE || image.pixels.len() != image.width as usize * image.height as usize {
        return None;
    }
    // How hard it tries to make the file small, not how much it gives up. Both are those of the C# app.
    let mut config = webp::WebPConfig::new_with_preset(webp::WebPPreset::WEBP_PRESET_DEFAULT, 75.0).ok()?;
    config.lossless = 1;
    config.method = 0;
    let mut picture = webp::WebPPicture::new().ok()?;
    // libwebp clears the colors of what cannot be seen, so it gets its own copy.
    let mut pixels = image.pixels.clone();
    picture.use_argb = 1;
    picture.width = image.width;
    picture.height = image.height;
    picture.argb = pixels.as_mut_ptr();
    picture.argb_stride = image.width;
    let mut file = MaybeUninit::uninit();
    // SAFETY: the picture points at width times height pixels that live until the end of this function. The writer is
    // made ready before it is used, stays where it is, and its memory is copied before it is given back.
    unsafe {
        webp::WebPMemoryWriterInit(file.as_mut_ptr());
        let mut file = file.assume_init();
        picture.writer = Some(webp::WebPMemoryWrite);
        picture.custom_ptr = (&raw mut file).cast();
        let done = webp::WebPEncode(&config, &mut picture) != 0;
        let bytes = (done && !file.mem.is_null()).then(|| std::slice::from_raw_parts(file.mem, file.size).to_vec());
        webp::WebPPictureFree(&mut picture);
        webp::WebPMemoryWriterClear(&mut file);
        bytes
    }
}

pub fn is_webp(file: &[u8]) -> bool {
    file.len() > 12 && file.starts_with(b"RIFF") && &file[8..12] == b"WEBP"
}

/// The first picture, if it moves.
pub fn read(file: &[u8]) -> Option<Image> {
    let data = webp::WebPData { bytes: file.as_ptr(), size: file.len() };
    let mut options = MaybeUninit::uninit();
    let mut info = webp::WebPAnimInfo::default();
    let mut shown = std::ptr::null_mut();
    let mut time = 0;
    // SAFETY: the options are made ready before they are used, and the file outlives the decoder. A frame is width
    // times height pixels of four bytes, which belong to the decoder, so they are copied before it is deleted.
    unsafe {
        if webp::WebPAnimDecoderOptionsInit(options.as_mut_ptr()) == 0 {
            return None;
        }
        let mut options: webp::WebPAnimDecoderOptions = options.assume_init();
        options.color_mode = webp::WEBP_CSP_MODE::MODE_BGRA;
        let decoder = webp::WebPAnimDecoderNew(&data, &options);
        if decoder.is_null() {
            return None;
        }
        let ready = webp::WebPAnimDecoderGetInfo(decoder, &mut info) != 0 && webp::WebPAnimDecoderGetNext(decoder, &mut shown, &mut time) != 0;
        let size = info.canvas_width as usize * info.canvas_height as usize * 4;
        let image = (ready && !shown.is_null()).then(|| Image {
            pixels: std::slice::from_raw_parts(shown, size).chunks_exact(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]])).collect(),
            width: info.canvas_width as i32,
            height: info.canvas_height as i32,
        });
        webp::WebPAnimDecoderDelete(decoder);
        image
    }
}

/// What a camera wrote about the picture.
pub fn exif(file: &[u8]) -> Option<&[u8]> {
    let mut rest = file.get(12..)?;
    while rest.len() >= 8 {
        let size = u32::from_le_bytes(rest[4..8].try_into().ok()?) as usize;
        if &rest[..4] == b"EXIF" {
            let exif = rest.get(8..8usize.checked_add(size)?)?;
            return Some(exif.strip_prefix(b"Exif\0\0").unwrap_or(exif));
        }
        rest = rest.get(size.checked_add(8 + size % 2)?..)?;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_comes_back_exactly() {
        let pixels = (0..120 * 80).map(|i: u32| if i.is_multiple_of(7) { 0 } else { i.wrapping_mul(2_654_435_761) | 0x0100_0000 }).collect();
        let image = Image { pixels, width: 120, height: 80 };
        let file = write(&image).unwrap();
        assert!(is_webp(&file) && read(&file).unwrap() == image);
    }

    #[test]
    fn what_is_no_webp_is_not_read() {
        let file = write(&Image { pixels: vec![0xFF12_3456; 600], width: 30, height: 20 }).unwrap();
        for length in 0..file.len() {
            assert!(read(&file[..length]).is_none() && exif(&file[..length]).is_none());
        }
        assert!(read(b"RIFFxxxxWEBPVP8 hello, this is nothing").is_none());
        assert!(write(&Image { pixels: vec![0; 17_000], width: 1, height: 17_000 }).is_none());
    }
}
