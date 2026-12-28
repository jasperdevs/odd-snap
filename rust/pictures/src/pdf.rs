//! A picture as a PDF without losing anything: each page shows it at the size it has on the screen. A long scrolling
//! capture becomes several pages, because PDF pages can be at most 200 inches long. The text in the picture is written on
//! top of it, where it is, without being shown: so it can be searched, selected and copied in any PDF reader.

use crate::paint::channel;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use oddsnap_core::image::Image;
use oddsnap_core::read_text::{Line, Word};
use std::collections::HashMap;
use std::io::Write;

/// The largest page that PDF readers have to support, in points.
const MOST_POINTS: f64 = 14_400.0;
/// A pixel on a 100% screen is three quarters of a point.
const POINTS_PER_PIXEL: f64 = 0.75;
/// Every letter of Courier is this wide, for a letter one point tall.
const LETTER_WIDTH: f64 = 0.6;
/// The letters one font can hold: a byte each, without the ones below a space. The space is the same in all.
const FIRST_LETTER: usize = 0x21;
const LETTERS_PER_FONT: usize = 0x100 - FIRST_LETTER;

/// How much larger the picture should be for reading its text.
pub const READING_SCALE: f32 = 2.0;

/// `text` is what was read from the picture. A PDF without it is better than none.
pub fn write(picture: &Image, text: &[Line]) -> Vec<u8> {
    let scale = POINTS_PER_PIXEL.min(MOST_POINTS / f64::from(picture.width));
    let rows_per_page = ((MOST_POINTS / scale) as usize).max(1);
    let words: Vec<&Word> =
        text.iter().flat_map(|line| &line.words).filter(|word| !word.text.is_empty() && word.w > 0.0 && word.h > 0.0).collect();
    let letters = Letters::of(&words);

    let mut pdf = Objects { file: b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec(), starts: Vec::new() };
    // 1 is the catalog, 2 the page list, then two objects for each font: the font and what its letters mean. Then three
    // for each page: page, drawing, picture.
    let fonts = letters.all.len().div_ceil(LETTERS_PER_FONT);
    let first_page = 3 + fonts * 2;
    let pages: Vec<&[u32]> = picture.pixels.chunks(rows_per_page * picture.width as usize).collect();
    pdf.add("<< /Type /Catalog /Pages 2 0 R >>");
    let kids = joined((0..pages.len()).map(|i| format!("{} 0 R", first_page + i * 3)));
    pdf.add(&format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()));
    for font in 0..fonts {
        let meaning = 4 + font * 2;
        pdf.add(&format!("<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding /ToUnicode {meaning} 0 R >>"));
        pdf.add_stream("", letters.meaning(font).as_bytes());
    }

    let fonts = match fonts {
        0 => String::new(),
        n => format!(" /Font << {} >>", joined((0..n).map(|font| format!("/F{font} {} 0 R", 3 + font * 2)))),
    };
    for (i, pixels) in pages.into_iter().enumerate() {
        let (top, height) = (i * rows_per_page, pixels.len() / picture.width as usize);
        let (drawing, image) = (first_page + i * 3 + 1, first_page + i * 3 + 2);
        let (width, tall) = (number(f64::from(picture.width) * scale), number(height as f64 * scale));
        pdf.add(&format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {tall}] /Resources << /XObject << /Im0 {image} 0 R >>{fonts} >> /Contents {drawing} 0 R >>"
        ));
        let mut content = format!("q {width} 0 0 {tall} 0 0 cm /Im0 Do Q");
        let (top, bottom) = (top as f64, (top + height) as f64);
        // A word belongs to the page its middle is on.
        for word in words.iter().filter(|word| (top..bottom).contains(&(word.y + word.h / 2.0))) {
            write_word(&mut content, word, &letters, scale, bottom);
        }
        pdf.add_stream("/Filter /FlateDecode ", &packed(|to| to.write_all(content.as_bytes())));
        // Each row says how it differs from the row above or the pixel before, as in a PNG: that packs far smaller.
        let columns = picture.width;
        pdf.add_stream(
            &format!("/Type /XObject /Subtype /Image /Width {columns} /Height {height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /DecodeParms << /Predictor 15 /Colors 3 /BitsPerComponent 8 /Columns {columns} >> "),
            &packed(|to| write_rows(pixels, columns as usize, to)),
        );
    }
    pdf.finish()
}

/// Writes a word where it is in the picture, as wide and tall as it is there, without showing it. Every letter is equally
/// wide in this font, so the width is right whatever the letters are. `bottom` is the last row of the page.
fn write_word(content: &mut String, word: &Word, letters: &Letters, scale: f64, bottom: f64) {
    let runs = letters.runs(&word.text);
    let count: usize = runs.iter().map(|run| run.1.len()).sum();
    if count == 0 {
        return;
    }
    let size = (word.h * scale).max(1.0);
    let stretch = word.w * scale / (count as f64 * LETTER_WIDTH * size) * 100.0;
    // Letters hang a little below the line they stand on.
    let y = number((bottom - (word.y + word.h)) * scale + size * 0.2);
    let mut x = word.x * scale;
    *content += &format!("\nBT 3 Tr {} Tz", number(stretch));
    for (i, (font, codes)) in runs.iter().enumerate() {
        // The space is there so words are apart when they are copied.
        let space = if i == runs.len() - 1 { "20" } else { "" };
        *content += &format!(" /F{font} {} Tf 1 0 0 1 {} {y} Tm <{}{space}> Tj", number(size), number(x), hex(codes));
        x += word.w * scale * codes.len() as f64 / count as f64;
    }
    *content += " ET";
}

/// The pixels as red, green and blue, with anything see-through on white, as on paper. In front of each row is the way it
/// was written that leaves the smallest numbers.
fn write_rows(pixels: &[u32], width: usize, to: &mut impl Write) -> std::io::Result<()> {
    let (mut row, mut above) = (vec![0u8; width * 3], vec![0u8; width * 3]);
    let (mut tried, mut best) = (vec![0u8; width * 3 + 1], vec![0u8; width * 3 + 1]);
    for pixels in pixels.chunks_exact(width) {
        for (to, pixel) in row.chunks_exact_mut(3).zip(pixels) {
            let alpha = pixel >> 24;
            for (to, shift) in to.iter_mut().zip([16, 8, 0]) {
                *to = ((channel(*pixel, shift) * alpha + 255 * (255 - alpha)) / 255) as u8;
            }
        }
        let mut smallest = u64::MAX;
        // As it is, from the pixel before, from the row above, or from whichever of the three around is closest.
        for kind in [0, 1, 2, 4] {
            tried[0] = kind;
            let mut sum = 0;
            for (i, value) in row.iter().enumerate() {
                let (left, up_left) = if i >= 3 { (row[i - 3], above[i - 3]) } else { (0, 0) };
                let guess = match kind {
                    0 => 0,
                    1 => left,
                    2 => above[i],
                    _ => closest(left, above[i], up_left),
                };
                let value = value.wrapping_sub(guess);
                tried[i + 1] = value;
                sum += u64::from((value as i8).unsigned_abs());
            }
            if sum < smallest {
                smallest = sum;
                std::mem::swap(&mut tried, &mut best);
            }
        }
        to.write_all(&best)?;
        std::mem::swap(&mut row, &mut above);
    }
    Ok(())
}

/// The Paeth guess of PNG.
fn closest(left: u8, up: u8, up_left: u8) -> u8 {
    let guess = i32::from(left) + i32::from(up) - i32::from(up_left);
    let far = |value: u8| (guess - i32::from(value)).abs();
    if far(left) <= far(up) && far(left) <= far(up_left) {
        left
    } else if far(up) <= far(up_left) {
        up
    } else {
        up_left
    }
}

fn packed(write: impl FnOnce(&mut ZlibEncoder<Vec<u8>>) -> std::io::Result<()>) -> Vec<u8> {
    let mut to = ZlibEncoder::new(Vec::new(), Compression::default());
    write(&mut to).and_then(|()| to.finish()).expect("memory takes everything")
}

/// At most three digits after the point.
fn number(value: f64) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;
    if rounded == 0.0 { "0".into() } else { rounded.to_string() }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02X}")).collect()
}

fn joined(parts: impl Iterator<Item = String>) -> String {
    parts.collect::<Vec<_>>().join(" ")
}

/// Which font and byte stands for each letter. A font here has room for 223 letters, so text in several scripts needs
/// more than one. What is drawn does not matter, since it is not shown: only what it means.
struct Letters {
    all: Vec<char>,
    places: HashMap<char, usize>,
}

impl Letters {
    fn of(words: &[&Word]) -> Self {
        let mut letters = Self { all: Vec::new(), places: HashMap::new() };
        for letter in words.iter().flat_map(|word| word.text.chars()).filter(|letter| *letter > ' ') {
            letters.places.entry(letter).or_insert_with(|| {
                letters.all.push(letter);
                letters.all.len() - 1
            });
        }
        letters
    }

    /// The word in pieces that each use one font.
    fn runs(&self, text: &str) -> Vec<(usize, Vec<u8>)> {
        let mut runs: Vec<(usize, Vec<u8>)> = Vec::new();
        for place in text.chars().filter_map(|letter| self.places.get(&letter)) {
            let (font, code) = (place / LETTERS_PER_FONT, (FIRST_LETTER + place % LETTERS_PER_FONT) as u8);
            match runs.last_mut().filter(|run| run.0 == font) {
                Some(run) => run.1.push(code),
                None => runs.push((font, vec![code])),
            }
        }
        runs
    }

    /// The table that tells a reader which letter each byte of a font is.
    fn meaning(&self, font: usize) -> String {
        let mut entries = vec!["<20> <0020>".to_owned()];
        for (i, letter) in self.all.iter().skip(font * LETTERS_PER_FONT).take(LETTERS_PER_FONT).enumerate() {
            let utf16: String = letter.encode_utf16(&mut [0; 2]).iter().map(|unit| format!("{unit:04X}")).collect();
            entries.push(format!("<{:02X}> <{utf16}>", FIRST_LETTER + i));
        }
        let mut table = "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n".to_owned();
        // A list may have a hundred entries.
        for part in entries.chunks(100) {
            table += &format!("{} beginbfchar\n{}\nendbfchar\n", part.len(), part.join("\n"));
        }
        table + "endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend"
    }
}

/// Writes numbered objects and remembers where each starts, for the table at the end.
struct Objects {
    file: Vec<u8>,
    starts: Vec<usize>,
}

impl Objects {
    fn begin(&mut self) {
        self.starts.push(self.file.len());
        self.file.extend(format!("{} 0 obj\n", self.starts.len()).bytes());
    }

    fn add(&mut self, content: &str) {
        self.begin();
        self.file.extend(format!("{content}\nendobj\n").bytes());
    }

    fn add_stream(&mut self, about: &str, content: &[u8]) {
        self.begin();
        self.file.extend(format!("<< {about}/Length {} >>\nstream\n", content.len()).bytes());
        self.file.extend(content);
        self.file.extend(b"\nendstream\nendobj\n");
    }

    fn finish(mut self) -> Vec<u8> {
        let (table, count) = (self.file.len(), self.starts.len() + 1);
        let starts: String = self.starts.iter().map(|start| format!("{start:010} 00000 n \n")).collect();
        self.file.extend(
            format!("xref\n0 {count}\n0000000000 65535 f \n{starts}trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n").bytes(),
        );
        self.file
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn picture(width: i32, height: i32) -> Image {
        Image { pixels: vec![0; width as usize * height as usize], width, height }
    }

    fn text(file: &[u8]) -> String {
        file.iter().map(|byte| char::from(*byte)).collect()
    }

    /// What is in the streams whose description has these words.
    fn streams(file: &[u8], about: &str) -> Vec<Vec<u8>> {
        let text: String = text(file);
        let positions: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
        let mut found = Vec::new();
        for (at, _) in text.match_indices(">>\nstream\n") {
            let head = &text[text[..at].rfind("obj\n").unwrap()..at];
            if head.contains(about) {
                let length: usize = head.rsplit(' ').find_map(|part| part.parse().ok()).unwrap();
                let start = positions.binary_search(&at).unwrap() + 10;
                let mut out = Vec::new();
                flate2::read::ZlibDecoder::new(&file[start..start + length]).read_to_end(&mut out).unwrap();
                found.push(out);
            }
        }
        found
    }

    #[test]
    fn a_picture_is_one_page_of_its_own_size() {
        let pdf = text(&write(&picture(800, 600), &[]));
        assert_eq!(pdf.matches("/Type /Page /").count(), 1);
        assert!(pdf.contains("/MediaBox [0 0 600 450]")); // 800 x 600 pixels at 100% are 600 x 450 points
        assert!(pdf.contains("/Width 800 /Height 600"));
        assert!(!pdf.contains("/Font"));
    }

    #[test]
    fn a_long_scrolling_capture_is_split_into_pages() {
        let file = write(&picture(300, 45_000), &[]);
        let pdf = text(&file);
        assert!(pdf.contains("/Count 3") && pdf.contains("/MediaBox [0 0 225 14400]"));
        assert!(pdf.contains("/MediaBox [0 0 225 4950]")); // what is left: 45000 - 2 x 19200 rows
        // Every object is where the table says.
        let table: usize = pdf.rsplit('\n').nth(2).unwrap().parse().unwrap();
        assert!(file[table..].starts_with(b"xref"));
        let starts: Vec<usize> = text(&file[table..]).lines().filter_map(|line| line.strip_suffix(" 00000 n ")?.parse().ok()).collect();
        assert_eq!(starts.len(), 2 + 3 * 3);
        for (i, start) in starts.iter().enumerate() {
            assert!(file[*start..].starts_with(format!("{} 0 obj", i + 1).as_bytes()));
        }
    }

    #[test]
    fn the_picture_comes_back_exactly() {
        let mut picture = picture(97, 61);
        for (i, pixel) in picture.pixels.iter_mut().enumerate() {
            let i = i as u32;
            *pixel = 0xFF00_0000 | if i < 3000 { i % 97 * 0x02_0100 } else { i.wrapping_mul(2_654_435_761) >> 8 };
        }
        picture.pixels[5] = 0x8000_0000;
        let data = streams(&write(&picture, &[]), "/Image").remove(0);
        assert_eq!(data.len(), (97 * 3 + 1) * 61);
        let mut above = vec![0u8; 97 * 3];
        for (y, line) in data.chunks_exact(97 * 3 + 1).enumerate() {
            let mut row = vec![0u8; 97 * 3];
            for i in 0..row.len() {
                let (left, up_left) = if i >= 3 { (row[i - 3], above[i - 3]) } else { (0, 0) };
                let guess = [0, left, above[i], 0, closest(left, above[i], up_left)][usize::from(line[0])];
                row[i] = line[i + 1].wrapping_add(guess);
            }
            for (x, rgb) in row.chunks_exact(3).enumerate() {
                let expected = if (x, y) == (5, 0) { 0x7F_7F7F } else { picture.pixels[y * 97 + x] & 0xFF_FFFF };
                assert_eq!(u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]]), expected);
            }
            above = row;
        }
    }

    #[test]
    fn the_text_is_written_where_it_is_without_being_shown() {
        let word = |text: &str, x: f64, y: f64, w: f64| Word { text: text.into(), x, y, w, h: 20.0 };
        let words = vec![word("Hello", 100.0, 200.0, 80.0), word("Größe", 200.0, 200.0, 80.0), word("日本語", 100.0, 25_000.0, 60.0)];
        let file = write(&picture(300, 30_000), &[Line { text: String::new(), words }]);
        let pdf = text(&file);
        assert!(pdf.contains("/BaseFont /Courier") && pdf.contains("/Font << /F0 3 0 R >>"));
        // What each byte means, as UTF-16: H, ö and 日.
        assert!(pdf.contains("<21> <0048>") && pdf.contains("<00F6>") && pdf.contains("<65E5>"));

        let drawings: Vec<String> = streams(&file, "<< /Filter").iter().map(|bytes| text(bytes)).collect();
        assert_eq!(drawings.len(), 2);
        // Not shown, 20 pixels tall, and stretched to the 80 pixels the word is wide: 60 points over 5 letters of 9.
        assert!(drawings[0].contains("BT 3 Tr 133.333 Tz /F0 15 Tf 1 0 0 1 75 14238 Tm <212223232420> Tj ET"), "{}", drawings[0]);
        assert_eq!((drawings[0].matches("BT ").count(), drawings[1].matches("BT ").count()), (2, 1));
    }
}
