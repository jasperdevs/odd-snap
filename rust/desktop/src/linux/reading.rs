//! Reads text with Tesseract, which every distribution has.

use super::programs;
use crate::plain::tesseract;
use oddsnap_core::image::Image;
use oddsnap_core::look::Color;
use oddsnap_core::read_text::{best_size, put_together, Line};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// Its name in the history. With another one, pictures are read again.
pub const NAME: &str = "tesseract-v1";
const MISSING: &str = "Text recognition needs Tesseract. Install the package tesseract-ocr with the software manager of your system and try again.";
const LONGEST: i32 = 32_000;

/// What reads text here. All of it is slow, so not for the main thread.
struct Engine {
    program: PathBuf,
    tag: &'static str,
}

/// The tags of the languages that are installed. Asked for once, and again when there was none.
fn installed() -> Vec<&'static str> {
    static KNOWN: Mutex<Vec<&str>> = Mutex::new(Vec::new());
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if known.is_empty() {
        let said = programs::find("tesseract").and_then(|program| programs::run(&program, &["--list-langs"], Duration::from_secs(10)));
        // Older ones write it to the other output.
        *known = said.map(|said| tesseract::installed(&format!("{}\n{}", said.text, said.problem))).unwrap_or_default();
    }
    known.clone()
}

fn engine(chosen: &str, own: &str) -> Result<Engine, String> {
    let program = programs::find("tesseract").ok_or(MISSING)?;
    let tag = tesseract::choose(&installed(), chosen, own).ok_or(MISSING)?;
    Ok(Engine { program, tag })
}

fn recognize(engine: &Engine, picture: &Image) -> Result<Vec<Line>, String> {
    const FAILED: &str = "The text could not be read.";
    let (name, _) = tesseract::names(engine.tag).ok_or(FAILED)?;
    let file = std::env::temp_dir().join(format!("oddsnap-text-{}.png", oddsnap_core::file_name::random()));
    let written = picture.png().ok_or_else(|| FAILED.to_owned()).and_then(|png| super::write_private(&file, &png).map_err(|error| error.to_string()));
    let said = written.map(|()| programs::run(&engine.program, &[&file.to_string_lossy(), "stdout", "-l", name, "--psm", "3", "tsv"], Duration::from_secs(120)));
    let _ = std::fs::remove_file(&file);
    let said = said?.ok_or(FAILED)?;
    if !said.is_good {
        return Err(said.problem.lines().rev().find(|line| !line.trim().is_empty()).unwrap_or(FAILED).to_owned());
    }
    Ok(tesseract::read(&said.text))
}

/// `chosen` is a language tag or "auto", `own` what the user reads.
pub fn read(image: &Image, chosen: &str, own: &str) -> Result<String, String> {
    let engine = engine(chosen, own)?;
    let (w, h) = best_size(image.width, image.height, engine.tag);
    let share = (f64::from(LONGEST) / f64::from(w.max(h))).min(1.0);
    let (w, h) = (((f64::from(w) * share) as i32).max(1), ((f64::from(h) * share) as i32).max(1));
    let scaled = if (w, h) == (image.width, image.height) { None } else { Some(image.scaled(w, h, Color::rgb(255, 255, 255))) };
    let lines = recognize(&engine, scaled.as_ref().unwrap_or(image))?;
    let whole: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
    Ok(put_together(&lines, &whole.join("\n"), engine.tag, tesseract::is_right_to_left(engine.tag), "\n"))
}

/// The words of a picture with their places.
pub fn lines(image: &Image, chosen: &str, own: &str) -> Result<Vec<Line>, String> {
    recognize(&engine(chosen, own)?, image)
}

/// The one that is used for these: its tag, and whether it is written from the right.
pub fn language(chosen: &str, own: &str) -> Option<(String, bool)> {
    engine(chosen, own).ok().map(|engine| (engine.tag.to_owned(), tesseract::is_right_to_left(engine.tag)))
}

/// Of a picture that can be read.
pub fn longest_side() -> i32 {
    LONGEST
}

/// The tags of the languages that can be read, and their names in English.
pub fn languages() -> Vec<(String, String)> {
    installed().into_iter().filter_map(|tag| Some((tag.to_owned(), tesseract::names(tag)?.1.to_owned()))).collect()
}
