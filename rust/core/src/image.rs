//! A captured picture, and the files made of it.

use crate::at_once::{rows, threads_for};
use crate::capture::Outcome;
use crate::geometry::Rect;
use crate::jpeg_file;
use crate::look::Color;
use crate::png_file::{self, Effort};
use crate::shape;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Png,
    Jpeg,
    Bmp,
    Webp,
}

impl Format {
    pub fn ending(self) -> &'static str {
        match self {
            Format::Png => "png",
            Format::Jpeg => "jpg",
            Format::Bmp => "bmp",
            Format::Webp => "webp",
        }
    }
}

/// 96 dots per inch. PNG counts them per meter.
const DOTS_PER_METER: u32 = 3780;

/// The colors of the screen, at the size of the screen. Some apps guess when a file does not say so.
fn describe<W: std::io::Write>(png: &mut png::Encoder<W>) {
    png.set_pixel_dims(Some(png::PixelDimensions { xppu: DOTS_PER_METER, yppu: DOTS_PER_METER, unit: png::Unit::Meter }));
    png.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
}

/// On white, for what knows nothing see-through. Colors are not multiplied by their alpha.
fn on_white(pixel: u32) -> u32 {
    let alpha = pixel >> 24;
    if alpha == 255 {
        return pixel;
    }
    let channel = |shift: u32| (((pixel >> shift & 255) * alpha + 255 * (255 - alpha) + 127) / 255) << shift;
    0xFF00_0000 | channel(16) | channel(8) | channel(0)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub pixels: Vec<u32>,
    pub width: i32,
    pub height: i32,
}

impl Image {
    /// What was chosen on a frozen picture of the screen.
    pub fn cut(frozen: &[u32], width: i32, outcome: &Outcome) -> Option<Self> {
        let (area, outline) = match outcome {
            Outcome::Area(area) | Outcome::Window(area) => (*area, None),
            Outcome::Shape(points) => (shape::bounds(points)?, Some(shape::figure(points))),
            _ => return None,
        };
        let area = area.intersect(Rect::new(0, 0, width, frozen.len() as i32 / width));
        if area.is_empty() {
            return None;
        }
        let mut pixels = Vec::with_capacity(area.w as usize * area.h as usize);
        let outline = outline.map(|outline| shape::Sides::new(&outline, area.y, area.bottom()));
        let mut spans = Vec::new();
        for y in area.y..area.bottom() {
            let row = &frozen[y as usize * width as usize..][..width as usize];
            let Some(outline) = &outline else {
                pixels.extend_from_slice(&row[area.x as usize..area.right() as usize]);
                continue;
            };
            let end = pixels.len() + area.w as usize;
            outline.spans(y, &mut spans);
            for (from, to) in &spans {
                let [from, to] = [from, to].map(|x| (*x).clamp(area.x, area.right()));
                pixels.resize(end - (area.right() - from) as usize, 0);
                pixels.extend_from_slice(&row[from as usize..to as usize]);
            }
            pixels.resize(end, 0);
        }
        Some(Self { pixels, width: area.w, height: area.h })
    }

    /// As large as asked, over a background, so it has no empty pixels any more.
    pub fn scaled(&self, width: i32, height: i32, under: Color) -> Self {
        let (across, down) = (parts(self.width, width), parts(self.height, height));
        let under = [under.b, under.g, under.r].map(f32::from);
        let mut pixels = vec![0; width as usize * height as usize];
        let threads = threads_for(self.pixels.len().max(pixels.len()));
        rows(&mut pixels, width as usize, threads, |first, pixels| {
            let mut row = vec![[0f32; 4]; width as usize];
            for (rows, pixels) in down[first..].iter().zip(pixels.chunks_exact_mut(width as usize)) {
                row.fill([0.0; 4]);
                for (y, part) in rows {
                    let from = &self.pixels[y * self.width as usize..][..self.width as usize];
                    for (to, columns) in row.iter_mut().zip(&across) {
                        for (x, share) in columns {
                            let (pixel, share) = (from[*x], part * share);
                            if pixel >> 24 != 0 {
                                for (i, sum) in to[..3].iter_mut().enumerate() {
                                    *sum += (pixel >> (i * 8) & 255) as f32 * share;
                                }
                                to[3] += share;
                            }
                        }
                    }
                }
                for (pixel, sum) in pixels.iter_mut().zip(&row) {
                    let channel = |i: usize| (sum[i] + under[i] * (1.0 - sum[3]) + 0.5).clamp(0.0, 255.0) as u32;
                    *pixel = 0xFF00_0000 | channel(2) << 16 | channel(1) << 8 | channel(0);
                }
            }
        });
        Self { pixels, width, height }
    }

    /// Nothing in it is see-through.
    pub fn is_whole(&self) -> bool {
        // Many at once, and no further than needed.
        self.pixels.chunks(4096).all(|part| part.iter().fold(u32::MAX, |all, p| all & p) >> 24 == 255)
    }

    /// Red, green and blue, on white.
    #[cfg(test)]
    fn rgb(&self) -> Vec<u8> {
        self.pixels.iter().map(|p| on_white(*p)).flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, p as u8]).collect()
    }

    /// Made fast.
    pub fn png(&self) -> Option<Vec<u8>> {
        self.png_with(Effort::Fast)
    }

    /// Takes a few times as long, and can be a third smaller.
    pub fn tight_png(&self) -> Option<Vec<u8>> {
        self.png_with(Effort::Tight)
    }

    fn png_with(&self, effort: Effort) -> Option<Vec<u8>> {
        if self.width < 1 || self.height < 1 || self.pixels.len() != self.width as usize * self.height as usize {
            return None;
        }
        let whole = self.is_whole();
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, self.width as u32, self.height as u32);
        encoder.set_color(if whole { png::ColorType::Rgb } else { png::ColorType::Rgba });
        describe(&mut encoder);
        let mut writer = encoder.write_header().ok()?;
        png_file::write_pixels(&mut writer, self, whole, effort)?;
        writer.finish().ok()?;
        Some(file)
    }

    /// A header and then the rows from the bottom up, which every Windows app can paste.
    pub fn dib(&self) -> Vec<u8> {
        self.dib_after(Vec::new())
    }

    fn dib_after(&self, mut dib: Vec<u8>) -> Vec<u8> {
        dib.reserve_exact(40 + self.pixels.len() * 4);
        for n in [40, self.width as u32, self.height as u32, 32 << 16 | 1, 0, self.pixels.len() as u32 * 4, 0, 0, 0, 0] {
            dib.extend(n.to_le_bytes());
        }
        let whole = self.is_whole();
        let mut row = vec![0; self.width as usize * 4];
        for from in self.pixels.chunks_exact(self.width as usize).rev() {
            let to = row.chunks_exact_mut(4).zip(from);
            if whole {
                to.for_each(|(to, pixel)| to.copy_from_slice(&pixel.to_le_bytes()));
            } else {
                to.for_each(|(to, pixel)| to.copy_from_slice(&on_white(*pixel).to_le_bytes()));
            }
            dib.extend_from_slice(&row);
        }
        dib
    }

    /// WebP needs more than is here, so it is none.
    pub fn file(&self, format: Format, jpeg_quality: u8) -> Option<Vec<u8>> {
        match format {
            Format::Webp => None,
            Format::Png => self.png(),
            Format::Bmp => {
                let mut file = b"BM".to_vec();
                for n in [self.pixels.len() as u32 * 4 + 54, 0, 54] {
                    file.extend(n.to_le_bytes());
                }
                Some(self.dib_after(file))
            }
            Format::Jpeg => jpeg_file::write(&self.pixels, self.width, self.height, jpeg_quality, on_white),
        }
    }
}

/// Which pixels each new pixel is made of, and how much of each. Smaller: all that it covers. Larger: the two beside it.
fn parts(from: i32, to: i32) -> Vec<Vec<(usize, f32)>> {
    let step = from as f32 / to as f32;
    (0..to)
        .map(|i| {
            if step <= 1.0 {
                let middle = ((i as f32 + 0.5) * step - 0.5).clamp(0.0, (from - 1) as f32);
                let share = middle.fract();
                let next = (middle as usize + 1).min(from as usize - 1);
                return vec![(middle as usize, 1.0 - share), (next, share)];
            }
            let (start, end) = (i as f32 * step, ((i + 1) as f32 * step).min(from as f32));
            (start as usize..(end.ceil() as usize).min(from as usize))
                .map(|x| (x, (end.min(x as f32 + 1.0) - start.max(x as f32)).max(0.0) / (end - start)))
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point;

    fn frozen() -> Vec<u32> {
        (0..30 * 20).map(|i| 0xFF00_0000 | (i * 7919)).collect()
    }

    fn decode(png: &[u8]) -> (Vec<u8>, png::ColorType) {
        let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
        let mut bytes = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut bytes).unwrap();
        (bytes, info.color_type)
    }

    #[test]
    fn png_has_exactly_the_pixels_of_the_area() {
        let image = Image::cut(&frozen(), 30, &Outcome::Area(Rect::new(3, 4, 10, 5))).unwrap();
        assert_eq!((image.width, image.height, image.pixels[11]), (10, 5, frozen()[5 * 30 + 4]));
        let (bytes, color) = decode(&image.png().unwrap());
        assert_eq!((bytes, color), (image.rgb(), png::ColorType::Rgb));
        let file = image.png().unwrap();
        let reader = png::Decoder::new(std::io::Cursor::new(&file)).read_info().unwrap();
        assert_eq!((reader.info().pixel_dims.map(|size| size.xppu), reader.info().srgb.is_some()), (Some(3780), true));
    }

    #[test]
    fn a_shape_is_empty_around_it() {
        let shape = [(2, 2), (22, 2), (2, 12)].map(|(x, y)| Point { x, y }).to_vec();
        let image = Image::cut(&frozen(), 30, &Outcome::Shape(shape)).unwrap();
        assert_eq!((image.width, image.height), (20, 10));
        assert_eq!((image.pixels[0], image.pixels[199]), (frozen()[2 * 30 + 2], 0));
        let (bytes, color) = decode(&image.png().unwrap());
        assert_eq!((color, bytes[199 * 4 + 3], bytes[3]), (png::ColorType::Rgba, 0, 255));
        // Where there is no transparency it is white.
        assert_eq!(image.dib()[40 + 19 * 4..][..4], [255; 4]);
    }

    #[test]
    fn what_is_half_see_through_is_mixed_with_white() {
        let image = Image { pixels: vec![0x8000_0000, 0x4000_00FF, 0, 0xFF12_3456], width: 4, height: 1 };
        let pasted: Vec<u32> = image.dib()[40..].chunks(4).map(|p| u32::from_le_bytes(p.try_into().unwrap())).collect();
        assert_eq!(pasted, [0xFF7F_7F7F, 0xFFBF_BFFF, 0xFFFF_FFFF, 0xFF12_3456]);
        assert_eq!(image.rgb()[..3], [0x7F; 3]);
    }

    #[test]
    fn dib_goes_from_the_bottom_up() {
        let image = Image { pixels: (1..=6).map(|n| 0xFF00_0000 | n).collect(), width: 2, height: 3 };
        let numbers: Vec<u8> = image.dib()[40..].iter().copied().step_by(4).collect();
        assert_eq!(numbers, [5, 6, 3, 4, 1, 2]);
        assert_eq!(image.file(Format::Bmp, 0).unwrap().len(), 54 + 24);
        assert_eq!(image.file(Format::Jpeg, 85).unwrap()[..2], [0xFF, 0xD8]);
    }

    #[test]
    fn scaling_keeps_the_average_and_the_edges() {
        let gray = Color::rgb(100, 100, 100);
        let dots = Image { pixels: (0..64).map(|i| if (i % 8 + i / 8) % 2 == 0 { 0xFFFF_FFFF } else { 0xFF00_0000 }).collect(), width: 8, height: 8 };
        assert!(dots.scaled(2, 2, gray).pixels.iter().all(|p| *p == 0xFF80_8080));
        let two = Image { pixels: vec![0xFF00_0000, 0xFFFF_FFFF], width: 2, height: 1 };
        let large = two.scaled(8, 3, gray);
        assert_eq!((large.pixels[0], large.pixels[23]), (0xFF00_0000, 0xFFFF_FFFF));
        let empty = Image { pixels: vec![0; 9], width: 3, height: 3 };
        assert!(empty.scaled(2, 2, gray).pixels.iter().all(|p| *p == 0xFF64_6464));
        for (from, to) in [(2560, 415), (7, 3), (3, 7), (1, 5), (5, 1)] {
            for all in parts(from, to) {
                assert!((all.iter().map(|p| p.1).sum::<f32>() - 1.0).abs() < 0.001, "{from} {to}");
            }
        }
    }
}
