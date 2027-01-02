//! A sticker and the picture it was cut from, so parts can be brought back or erased with a brush. The file is a zip,
//! the same as the C# app makes. It is kept next to the drawings of screenshots, on this computer only.

use crate::effects::with_effects;
use crate::picture::{divided, multiplied, part, png, read};
use crate::scale::{scale, Outside};
use crate::{Error, Result};
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;
use serde_json::{json, Value};
use std::io::{Read, Seek, Write};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

// The same name and field as for drawings, so cleaning up treats both alike.
const INDEX: &str = "drawing.json";
const SOURCE: &str = "source.png";
const CUTOUT: &str = "cutout.png";
const MASK: &str = "mask";

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    /// Not there for stickers from before it was kept: those can only be erased, not extended.
    source: Option<Image>,
    cutout: Image,
    mask: Vec<u8>,
    pub outline: bool,
    pub shadow: bool,
}

/// A new sticker and what to keep for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sticker {
    pub image: Image,
    /// Not there when the cutout has another shape than the picture.
    pub document: Option<Document>,
    /// What made it.
    pub provider: String,
}

type Place = (f32, f32);

impl Document {
    /// `None` when the cutout is not the same view as the picture.
    pub fn new(picture: &Image, cutout: &Image, outline: bool, shadow: bool) -> Option<Self> {
        let shape = |image: &Image| f64::from(image.width) / f64::from(image.height);
        // Online services may send it back smaller.
        if (shape(picture) / shape(cutout) - 1.0).abs() > 0.02 {
            return None;
        }
        let cutout = resized(cutout, picture.width, picture.height);
        Some(Self { source: Some(picture.clone()), mask: alpha(&cutout), cutout, outline, shadow })
    }

    /// For a sticker without its picture. Its outline or shadow is part of it by now.
    pub fn from_sticker(sticker: Image) -> Self {
        Self { source: None, mask: alpha(&sticker), cutout: sticker, outline: false, shadow: false }
    }

    pub fn width(&self) -> i32 {
        self.cutout.width
    }

    pub fn height(&self) -> i32 {
        self.cutout.height
    }

    /// The picture it was cut from. Without it, the sticker itself.
    pub fn source(&self) -> &Image {
        self.source.as_ref().unwrap_or(&self.cutout)
    }

    pub fn has_source(&self) -> bool {
        self.source.is_some()
    }

    /// How much of each pixel is there, from 0 to 255.
    pub fn mask(&self) -> &[u8] {
        &self.mask
    }

    /// For undo. The mask has to be one of this sticker.
    pub fn set_mask(&mut self, mask: Vec<u8>) {
        assert_eq!(mask.len(), self.mask.len());
        self.mask = mask;
    }

    fn all(&self) -> Rect {
        Rect::new(0, 0, self.width(), self.height())
    }

    /// One dab of a round brush with a soft edge. Returns what may have changed.
    pub fn dab(&mut self, at: Place, radius: f32, bring_back: bool) -> Rect {
        let start = |at: f32| (at - radius).floor() as i32;
        let end = |at: f32| ((at + radius).ceil() as i32).saturating_add(1);
        let area = Rect::edges(start(at.0).max(0), start(at.1).max(0), end(at.0).min(self.width()), end(at.1).min(self.height()));
        if area.is_empty() {
            return Rect::EMPTY;
        }
        let soft = (radius * 0.18).max(1.0);
        for y in area.y..area.bottom() {
            for x in area.x..area.right() {
                let (dx, dy) = (x as f32 + 0.5 - at.0, y as f32 + 0.5 - at.1);
                let inside = (radius - (dx * dx + dy * dy).sqrt()) / soft;
                if inside <= 0.0 {
                    continue;
                }
                let i = y as usize * self.cutout.width as usize + x as usize;
                let strength = (inside.min(1.0) * 255.0) as u8;
                self.mask[i] = if bring_back {
                    let most = if self.has_source() { 255 } else { (self.cutout.pixels[i] >> 24) as u8 };
                    self.mask[i].max(strength.min(most))
                } else {
                    self.mask[i].min(255 - strength)
                };
            }
        }
        area
    }

    /// A line of dabs, close enough together to look like one stroke.
    pub fn stroke(&mut self, from: Place, to: Place, radius: f32, bring_back: bool) -> Rect {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let steps = ((dx * dx + dy * dy).sqrt() / (radius * 0.25).max(1.0)).ceil().max(1.0) as i32;
        (0..=steps).fold(Rect::EMPTY, |changed, i| {
            let part = |start: f32, all: f32| start + all * i as f32 / steps as f32;
            changed.union(self.dab((part(from.0, dx), part(from.1, dy)), radius, bring_back))
        })
    }

    /// The subject in an area. For drawing on a screen its colors have to be multiplied by the alpha.
    pub fn result(&self, area: Rect, multiply: bool) -> Vec<u32> {
        let area = area.intersect(self.all());
        let mut pixels = Vec::with_capacity(area.w as usize * area.h as usize);
        for y in area.y..area.bottom() {
            for x in area.x..area.right() {
                let i = y as usize * self.cutout.width as usize + x as usize;
                let (alpha, cut) = (u32::from(self.mask[i]), self.cutout.pixels[i]);
                // The cutout has clean edges without the old background in them. Whatever was brought back comes from the picture.
                let pixel = if alpha > cut >> 24 { self.source().pixels[i] } else { cut };
                let color = |shift: u32| {
                    let color = pixel >> shift & 255;
                    if multiply { part(color, alpha) << shift } else { color << shift }
                };
                pixels.push(alpha << 24 | color(16) | color(8) | color(0));
            }
        }
        pixels
    }

    /// The finished sticker.
    pub fn render(&self) -> Image {
        with_effects(&Image { pixels: self.result(self.all(), false), ..self.cutout }, self.outline, self.shadow)
    }

    /// `saved_as` is the file of the sticker. It is only for cleaning up.
    pub fn write(&self, to: impl Write + Seek, saved_as: Option<&str>) -> Result<()> {
        let mut file = ZipWriter::new(to);
        // Pictures are packed already.
        let plain = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let packed = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let mut add = |name: &str, bytes: &[u8], how: SimpleFileOptions| -> Result<()> {
            file.start_file(name, how.large_file(bytes.len() > 0xFFFF_0000)).map_err(bad)?;
            Ok(file.write_all(bytes)?)
        };
        if let Some(source) = &self.source {
            add(SOURCE, &png(source)?, plain)?;
        }
        add(CUTOUT, &png(&self.cutout)?, plain)?;
        add(MASK, &self.mask, packed.compression_level(Some(1)))?;
        let index = json!({ "Outline": self.outline, "Shadow": self.shadow, "SavedAs": saved_as });
        add(INDEX, index.to_string().as_bytes(), packed)?;
        file.finish().map_err(bad)?;
        Ok(())
    }

    pub fn read(from: impl Read + Seek) -> Result<Self> {
        let mut file = ZipArchive::new(from).map_err(bad)?;
        let index = entry(&mut file, INDEX)?.ok_or_else(|| missing(INDEX))?;
        let index: Value = serde_json::from_slice(&index).map_err(bad)?;
        if !index.is_object() {
            return Err(Error::new("The sticker is empty."));
        }
        let cutout = read(&entry(&mut file, CUTOUT)?.ok_or_else(|| missing(CUTOUT))?)?;
        let source = entry(&mut file, SOURCE)?.map(|source| read(&source)).transpose()?;
        if source.as_ref().is_some_and(|source| (source.width, source.height) != (cutout.width, cutout.height)) {
            return Err(Error::new("The sticker does not fit its picture."));
        }
        let mut mask = entry(&mut file, MASK)?.ok_or_else(|| missing(MASK))?;
        if mask.len() < cutout.pixels.len() {
            return Err(Error::new("The mask is too short."));
        }
        mask.truncate(cutout.pixels.len());
        let flag = |name: &str| index[name].as_bool().unwrap_or(false);
        Ok(Self { source, mask, outline: flag("Outline"), shadow: flag("Shadow"), cutout })
    }
}

fn bad(error: impl std::fmt::Display) -> Error {
    Error::new(error.to_string())
}

fn missing(name: &str) -> Error {
    Error::new(format!("{name} is missing."))
}

fn entry(file: &mut ZipArchive<impl Read + Seek>, name: &str) -> Result<Option<Vec<u8>>> {
    let mut entry = match file.by_name(name) {
        Ok(entry) => entry,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(error) => return Err(bad(error)),
    };
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

fn alpha(picture: &Image) -> Vec<u8> {
    picture.pixels.iter().map(|pixel| (pixel >> 24) as u8).collect()
}

fn resized(picture: &Image, width: i32, height: i32) -> Image {
    if (picture.width, picture.height) == (width, height) {
        return picture.clone();
    }
    let size = |width: i32, height: i32| (width as usize, height as usize);
    let pixels: Vec<[u8; 4]> = picture.pixels.iter().map(|pixel| multiplied(*pixel)).collect();
    let pixels = scale(&pixels, size(picture.width, picture.height), size(width, height), Outside::Nothing);
    Image { pixels: pixels.into_iter().map(divided).collect(), width, height }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::noise;
    use std::io::Cursor;

    const GREEN: u32 = 0xFF00_8000;
    const RED: u32 = 0xFFFF_0000;

    /// A green picture of which only the left half, in red, was cut out.
    fn half(width: i32, height: i32) -> Option<Document> {
        let picture = Image { pixels: vec![GREEN; 6000], width: 100, height: 60 };
        let pixels = (0..width * height).map(|i| if i % width < width / 2 { RED } else { 0 }).collect();
        Document::new(&picture, &Image { pixels, width, height }, false, false)
    }

    fn at(image: &Image, x: i32, y: i32) -> u32 {
        image.pixels[(y * image.width + x) as usize]
    }

    #[test]
    fn bringing_back_uses_the_picture_and_keeps_the_cutout() {
        let mut sticker = half(100, 60).unwrap();
        assert_eq!(sticker.mask()[30 * 100 + 75], 0);
        sticker.stroke((20.0, 30.0), (75.0, 30.0), 10.0, true);
        let result = sticker.render();
        assert_eq!([at(&result, 75, 30), at(&result, 20, 30), at(&result, 75, 5) >> 24], [GREEN, RED, 0]);
    }

    #[test]
    fn erasing_stays_inside_the_brush_and_the_picture() {
        let mut sticker = half(100, 60).unwrap();
        let before = sticker.mask().to_vec();
        assert_eq!(sticker.dab((2.0, 2.0), 8.0, false), Rect::new(0, 0, 11, 11));
        assert_eq!((sticker.mask()[202], sticker.mask()[3030]), (0, 255));
        assert_eq!(sticker.dab((-500.0, -500.0), 8.0, false), Rect::EMPTY);
        sticker.set_mask(before);
        assert_eq!(sticker, half(100, 60).unwrap());
    }

    #[test]
    fn without_the_picture_only_what_was_there_comes_back() {
        let mut sticker = Document::from_sticker(half(100, 60).unwrap().render());
        sticker.dab((20.0, 30.0), 10.0, false);
        sticker.stroke((20.0, 30.0), (80.0, 30.0), 10.0, true);
        assert!(!sticker.has_source());
        assert_eq!((sticker.mask()[3020], sticker.mask()[3080]), (255, 0));
    }

    #[test]
    fn saving_keeps_everything() {
        for with_source in [true, false] {
            let (picture, cutout) = (noise(41, 150, false), noise(41, 150, true));
            let mut sticker = if with_source { Document::new(&picture, &cutout, true, false).unwrap() } else { Document::from_sticker(cutout) };
            sticker.dab((30.0, 30.0), 6.0, true);
            let mut file = Cursor::new(Vec::new());
            sticker.write(&mut file, Some("a.png")).unwrap();
            assert_eq!(Document::read(file).unwrap(), sticker);
        }
        assert!(Document::read(Cursor::new(b"no zip")).is_err());
    }

    #[test]
    fn cutouts_of_another_size_are_scaled_and_other_shapes_refused() {
        let sticker = half(50, 30).unwrap();
        assert_eq!((sticker.width(), sticker.height()), (100, 60));
        assert!(half(60, 60).is_none());
    }

    #[test]
    fn colors_for_the_screen_are_multiplied() {
        let sticker = Document::from_sticker(Image { pixels: vec![0x80FF_4000; 4], width: 2, height: 2 });
        let area = Rect::new(1, 1, 5, 5);
        assert_eq!((sticker.result(area, false), sticker.result(area, true)), (vec![0x80FF_4000], vec![0x8080_2000]));
    }
}
