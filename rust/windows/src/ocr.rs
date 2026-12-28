//! Reads text with what Windows has for it.

use oddsnap_core::image::Image;
use oddsnap_core::look::Color;
use oddsnap_core::read_text::{best_size, in_lines, is_long, put_together, Line, Word};
use oddsnap_pictures::read::Reader;
use std::sync::{Mutex, PoisonError};
use windows::core::{Result, HSTRING};
use windows::Globalization::{Language, LanguageLayoutDirection};
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;

/// One picture at a time: each needs a lot of memory, and Windows is not faster with more.
static ONE: Mutex<()> = Mutex::new(());

/// Slow, so not on the thread of the windows. `chosen` is a language tag or "auto", `own` what the user reads.
pub fn read(image: &Image, chosen: &str, own: &str) -> std::result::Result<String, String> {
    read_with(image, chosen, own).map_err(|error| error.message())
}

/// For the search in history. A long scrolling capture is read in strips: small letters are lost when it is shrunk.
pub fn read_for_search(image: &Image, chosen: &str, own: &str) -> std::result::Result<String, String> {
    if !is_long(image.width, image.height) {
        return read(image, chosen, own);
    }
    let Some(engine) = engine(chosen, own) else { return Ok(String::new()) };
    let mut one = |strip: &Image| recognize(&engine, strip).map(|(lines, _)| lines).map_err(|error| error.message());
    let lines = Reader { longest_side: longest_side(), read: &mut one }.words(image, 1.0, false)?;
    let language = || -> Result<(String, bool)> {
        let language = engine.RecognizerLanguage()?;
        Ok((language.LanguageTag()?.to_string(), language.LayoutDirection()? == LanguageLayoutDirection::Rtl))
    };
    let (tag, right_to_left) = language().map_err(|error| error.message())?;
    Ok(in_lines(&lines, &tag, right_to_left, "\r\n"))
}

fn read_with(image: &Image, chosen: &str, own: &str) -> Result<String> {
    // None of the languages can be read when none is installed. That is no text, as in the C# app.
    let Some(engine) = engine(chosen, own) else { return Ok(String::new()) };
    let language = engine.RecognizerLanguage()?;
    let tag = language.LanguageTag()?.to_string();
    let most = OcrEngine::MaxImageDimension()? as i32;
    let (w, h) = best_size(image.width, image.height, &tag);
    let share = (f64::from(most) / f64::from(w.max(h))).min(1.0);
    let (w, h) = (((f64::from(w) * share) as i32).max(1), ((f64::from(h) * share) as i32).max(1));
    let scaled = if (w, h) == (image.width, image.height) { None } else { Some(image.scaled(w, h, Color::rgb(255, 255, 255))) };
    let (lines, whole) = recognize(&engine, scaled.as_ref().unwrap_or(image))?;
    let right_to_left = language.LayoutDirection()? == LanguageLayoutDirection::Rtl;
    Ok(put_together(&lines, &whole, &tag, right_to_left, "\r\n"))
}

/// The lines as they are in this picture, and all of its text.
fn recognize(engine: &OcrEngine, picture: &Image) -> Result<(Vec<Line>, String)> {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let writer = DataWriter::new()?;
    writer.WriteBytes(&picture.pixels.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<u8>>())?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&writer.DetachBuffer()?, BitmapPixelFormat::Bgra8, picture.width, picture.height)?;
    let result = engine.RecognizeAsync(&bitmap)?.join()?;
    let mut lines = Vec::new();
    for line in result.Lines()? {
        let mut words = Vec::new();
        for word in line.Words()? {
            let place = word.BoundingRect()?;
            let [x, y, w, h] = [place.X, place.Y, place.Width, place.Height].map(f64::from);
            words.push(Word { text: word.Text()?.to_string(), x, y, w, h });
        }
        lines.push(Line { text: line.Text()?.to_string(), words });
    }
    Ok((lines, result.Text()?.to_string()))
}

/// The words of a picture with their places. Unlike `read` it is an error when Windows has no language for it, because
/// "there is nothing" would be wrong.
pub fn lines(image: &Image, chosen: &str, own: &str) -> std::result::Result<Vec<Line>, String> {
    let engine = engine(chosen, own).ok_or("Windows has no language for reading text")?;
    recognize(&engine, image).map(|(lines, _)| lines).map_err(|error| error.message())
}

/// Of a picture that can be read.
pub fn longest_side() -> i32 {
    OcrEngine::MaxImageDimension().map_or(2600, |most| most as i32)
}

/// The tags of the languages that Windows can read, and their names in the language of Windows.
pub fn languages() -> Vec<(String, String)> {
    let all = || -> Result<Vec<(String, String)>> {
        OcrEngine::AvailableRecognizerLanguages()?
            .into_iter()
            .map(|language| Ok((language.LanguageTag()?.to_string(), language.DisplayName()?.to_string())))
            .collect()
    };
    all().unwrap_or_default()
}

fn engine(chosen: &str, own: &str) -> Option<OcrEngine> {
    let of = |tag: &str| OcrEngine::TryCreateFromLanguage(&Language::CreateLanguage(&HSTRING::from(tag)).ok()?).ok();
    let chosen = Some(chosen.trim()).filter(|tag| !tag.is_empty() && *tag != "auto");
    chosen
        .and_then(of)
        .or_else(|| of(own))
        .or_else(|| OcrEngine::TryCreateFromUserProfileLanguages().ok())
        .or_else(|| OcrEngine::TryCreateFromLanguage(&OcrEngine::AvailableRecognizerLanguages().ok()?.GetAt(0).ok()?).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::WindowsFonts;
    use oddsnap_core::text::{Fonts, Style};

    #[test]
    fn reads_what_windows_wrote() {
        if engine("auto", "en-US").is_none() {
            eprintln!("NOT TESTED: this Windows has no language for reading text");
            return;
        }
        let mask = WindowsFonts::default().draw("Capture the screen\nwith OddSnap 2026", &Style::plain(32.0));
        let (w, h) = (mask.width + 60, mask.height + 60);
        let mut pixels = vec![0xFFFF_FFFF; (w * h) as usize];
        for (i, cover) in mask.cover.iter().enumerate() {
            let (x, y) = (i as i32 % mask.width + 30, i as i32 / mask.width + 30);
            pixels[(y * w + x) as usize] = 0xFF00_0000 | (u32::from(255 - cover) * 0x01_0101);
        }
        let image = Image { pixels, width: w, height: h };
        assert_eq!(read(&image, "auto", "en-US").unwrap(), "Capture the screen\r\nwith OddSnap 2026");
        // The same at the end of a long capture.
        let mut long = Image { pixels: vec![0xFFFF_FFFF; (w * 6100) as usize], width: w, height: 6100 };
        let end = long.pixels.len() - image.pixels.len();
        long.pixels[end..].copy_from_slice(&image.pixels);
        let found = read_for_search(&long, "auto", "en-US").unwrap();
        assert!(found.contains("Capture the screen") && found.contains("OddSnap 2026"), "{found}");
        assert_eq!(read(&Image { pixels: vec![0xFFFF_FFFF; 40 * 40], width: 40, height: 40 }, "xx", "en-US").unwrap(), "");
    }
}
