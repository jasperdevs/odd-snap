//! Puts lines, shapes and pictures on pixels, with smooth edges. What a pixel becomes never depends on the clip, so a
//! part that is drawn again looks as it did in the whole.

use crate::path::{Figure, P};
use crate::turn::turn;
use oddsnap_core::canvas::mix_row;
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;
use oddsnap_core::look::Color;
use oddsnap_core::region::Rows;

pub struct Surface<'a> {
    pixels: &'a mut [u32],
    /// Where on the canvas the pixels are.
    area: Rect,
    clip: Rect,
    /// When only some parts of the clip are drawn.
    rows: Option<&'a Rows>,
    turned: Option<(P, f32)>,
    /// GDI+ counts from the middle of the first pixel, unless it is told not to. Shapes were made for that.
    shift: f32,
}

/// How much of each pixel in an area is covered.
pub struct Mask {
    area: Rect,
    cover: Vec<u8>,
}

impl Mask {
    pub fn new(area: Rect) -> Self {
        let size = if area.is_empty() { 0 } else { area.w as usize * area.h as usize };
        Self { area, cover: vec![0; size] }
    }

    fn at(&self, x: i32, y: i32) -> u8 {
        let (x, y) = (x - self.area.x, y - self.area.y);
        if x < 0 || y < 0 || x >= self.area.w || y >= self.area.h { 0 } else { self.cover[(y * self.area.w + x) as usize] }
    }

    /// From a pixel in it up to the end of its row.
    fn from(&self, x: i32, y: i32) -> &[u8] {
        let start = (y - self.area.y) as usize * self.area.w as usize;
        &self.cover[start + (x - self.area.x) as usize..start + self.area.w as usize]
    }

    fn row(&mut self, x: i32, y: i32) -> &mut [u8] {
        let start = (y - self.area.y) * self.area.w;
        &mut self.cover[(start + x - self.area.x) as usize..(start + self.area.w) as usize]
    }
}

fn channel(pixel: u32, shift: u32) -> u32 {
    pixel >> shift & 255
}

/// One color over another. Both can be see-through.
pub fn over(under: u32, color: u32, alpha: u32) -> u32 {
    if alpha == 0 {
        return under;
    }
    if alpha == 255 {
        return 0xFF00_0000 | color & 0xFF_FFFF;
    }
    let below = under >> 24;
    if below == 255 {
        let part = |shift| (channel(under, shift) * (255 - alpha) + channel(color, shift) * alpha + 127) / 255;
        return 0xFF00_0000 | part(16) << 16 | part(8) << 8 | part(0);
    }
    // In parts of 255 * 255.
    let (top, rest) = (alpha * 255, below * (255 - alpha));
    let all = top + rest;
    let part = |shift| (channel(under, shift) * rest + channel(color, shift) * top + all / 2) / all;
    ((all + 127) / 255) << 24 | part(16) << 16 | part(8) << 8 | part(0)
}

/// One color over a row, covered by a different part of each pixel.
fn over_row(row: &mut [u32], cover: &[u8], color: u32, alpha: u32) {
    const MANY: usize = 16;
    let mut covers = cover[..row.len()].chunks_exact(MANY);
    let mut rows = row.chunks_exact_mut(MANY);
    let each = |row: &mut [u32], cover: &[u8]| {
        for (pixel, cover) in row.iter_mut().zip(cover) {
            *pixel = over(*pixel, color, (alpha * u32::from(*cover) + 127) / 255);
        }
    };
    for (row, cover) in rows.by_ref().zip(covers.by_ref()) {
        if *cover != [cover[0]; MANY] {
            each(row, cover);
            continue;
        }
        let alpha = (alpha * u32::from(cover[0]) + 127) / 255;
        if alpha == 0 {
            continue;
        }
        if alpha == 255 || row.iter().fold(u32::MAX, |all, pixel| all & pixel) >> 24 == 255 {
            mix_row(row, color & 0xFF_FFFF, alpha);
        } else {
            row.iter_mut().for_each(|pixel| *pixel = over(*pixel, color, alpha));
        }
    }
    each(rows.into_remainder(), covers.remainder());
}

fn number(color: Color) -> u32 {
    u32::from(color.a) << 24 | u32::from(color.r) << 16 | u32::from(color.g) << 8 | u32::from(color.b)
}

impl<'a> Surface<'a> {
    pub fn new(image: &'a mut Image, clip: Rect) -> Self {
        Self::part(image, (0, 0), clip)
    }

    /// For a picture of only a part of the canvas, that starts there.
    pub fn part(image: &'a mut Image, start: (i32, i32), clip: Rect) -> Self {
        let area = Rect::new(start.0, start.1, image.width, image.height);
        Self { area, pixels: &mut image.pixels, clip: clip.intersect(area), rows: None, turned: None, shift: 0.5 }
    }

    /// Only some parts of a picture that starts there are drawn. All of them have to be in it.
    pub fn within(image: &'a mut Image, start: (i32, i32), rows: &'a Rows) -> Self {
        Self { rows: Some(rows), ..Self::part(image, start, rows.bounds()) }
    }

    /// Whether anything in an area is drawn.
    pub fn reaches(&self, area: Rect) -> bool {
        let area = area.intersect(self.clip);
        !area.is_empty() && self.rows.is_none_or(|rows| rows.meets(area))
    }

    /// The parts of a line that are drawn, or so close that something of them is.
    pub fn near(&self, line: &[P], reach: f32) -> Vec<Figure> {
        if self.turned.is_some() || line.len() < 3 {
            return vec![Figure::open(line.to_vec())];
        }
        let mut pieces: Vec<Figure> = Vec::new();
        let mut is_on = false;
        for pair in line.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let was_on = std::mem::replace(&mut is_on, self.reaches(around(a, b, reach + 1.0)));
            match pieces.last_mut().filter(|_| was_on) {
                Some(piece) if is_on => piece.points.push(b),
                _ if is_on => pieces.push(Figure::open(vec![a, b])),
                _ => {}
            }
        }
        pieces
    }

    pub fn clip(&self) -> Rect {
        self.clip
    }

    /// Everything drawn from here on is turned around a point.
    pub fn turn(&mut self, around: P, degrees: f32) {
        self.turned = (degrees != 0.0).then_some((around, degrees));
    }

    pub fn upright(&mut self) {
        self.turned = None;
    }

    /// Whole numbers lie between the pixels, so the edges of a box are sharp.
    pub fn sharp(&mut self, sharp: bool) {
        self.shift = if sharp { 0.0 } else { 0.5 };
    }

    /// Gives each row of an area that is drawn: its first pixel, and all of them.
    fn each_row(&mut self, area: Rect, mut change: impl FnMut(i32, i32, &mut [u32])) {
        let area = area.intersect(self.clip);
        for y in area.y..area.bottom() {
            let start = (y - self.area.y) as usize * self.area.w as usize;
            let mut row = |left: i32, right: i32| change(left, y, &mut self.pixels[start + (left - self.area.x) as usize..start + (right - self.area.x) as usize]);
            match self.rows {
                None => row(area.x, area.right()),
                Some(rows) => rows.spans(y, area.x, area.right()).for_each(|(left, right)| row(left, right)),
            }
        }
    }

    fn placed(&self, figures: &[Figure]) -> Vec<Figure> {
        let place = |p: &P| {
            let p = self.turned.map_or(*p, |(around, degrees)| turn(*p, around, degrees));
            (p.0 + self.shift, p.1 + self.shift)
        };
        figures.iter().map(|f| Figure { points: f.points.iter().map(place).collect(), closed: f.closed }).collect()
    }

    fn blend(&mut self, x: i32, y: i32, cover: &[u8], color: Color) {
        let (alpha, color) = (u32::from(color.a), number(color));
        self.each_row(Rect::new(x, y, cover.len() as i32, 1), |left, _, row| over_row(row, &cover[(left - x) as usize..], color, alpha));
    }

    /// With round ends and corners. Where a line crosses itself it is not darker.
    pub fn stroke(&mut self, figures: &[Figure], width: f32, color: Color) {
        stroke_rows(&self.placed(figures), width, self.clip, self.rows, &mut |x, y, cover| self.blend(x, y, cover, color));
    }

    pub fn stroke_within(&mut self, figures: &[Figure], width: f32, color: Color, within: &Mask) {
        let mut part = Vec::new();
        stroke_rows(&self.placed(figures), width, self.clip, self.rows, &mut |x, y, cover| {
            part.clear();
            part.extend((x..).zip(cover).map(|(x, cover)| (u32::from(*cover) * u32::from(within.at(x, y)) / 255) as u8));
            self.blend(x, y, &part, color);
        });
    }

    pub fn fill(&mut self, figures: &[Figure], color: Color) {
        fill_rows(&self.placed(figures), self.clip, self.rows, &mut |x, y, cover| self.blend(x, y, cover, color));
    }

    /// Whole pixels, also when everything else is turned.
    pub fn fill_rect(&mut self, area: Rect, color: Color) {
        let (alpha, color) = (u32::from(color.a), number(color));
        self.each_row(area, |_, _, row| match alpha {
            255 => row.fill(color),
            _ => row.iter_mut().for_each(|pixel| *pixel = over(*pixel, color, alpha)),
        });
    }

    /// The pixels of a picture that is as large as the canvas, and nothing outside of it.
    pub fn copy(&mut self, from: &Image) {
        self.each_row(self.clip, |x, y, row| {
            let here = if y < 0 || y >= from.height { &[][..] } else { &from.pixels[y as usize * from.width as usize..][..from.width as usize] };
            let (before, after) = row.split_at_mut((-x).clamp(0, row.len() as i32) as usize);
            before.fill(0);
            let here = here.get(x.max(0) as usize..).unwrap_or_default();
            let (inside, after) = after.split_at_mut(after.len().min(here.len()));
            inside.copy_from_slice(&here[..inside.len()]);
            after.fill(0);
        });
    }

    /// A row of pixels for each row of an area, made of the same row of `from`: each of the spans shows the pixel
    /// there. Without what `is_hidden`.
    pub fn blocks(&mut self, area: Rect, from: &Image, columns: &[i32], rows: &[i32], is_hidden: impl Fn(i32, i32) -> bool, has_hidden: bool) {
        self.each_row(area, |left, y, row| {
            let line = &from.pixels[rows[(y - area.y) as usize] as usize * from.width as usize..][..from.width as usize];
            let (mut x, mut row) = (left, row);
            for block in columns[(left - area.x) as usize..][..row.len()].chunk_by(|a, b| a == b) {
                let pixel = line[block[0] as usize];
                let (here, rest) = std::mem::take(&mut row).split_at_mut(block.len());
                if !has_hidden && pixel >> 24 == 255 {
                    here.fill(pixel);
                } else {
                    for (x, to) in (x..).zip(here) {
                        *to = if is_hidden(x, y) { *to } else { over(*to, pixel, pixel >> 24) };
                    }
                }
                (x, row) = (x + block.len() as i32, rest);
            }
        });
    }

    /// Replaces what is there, also what is see-through.
    pub fn set(&mut self, area: Rect, pixel: impl Fn(i32, i32) -> Option<u32>) {
        self.change(area, |x, y, _| pixel(x, y));
    }

    /// A pixel at a time, made of what is there.
    pub fn change(&mut self, area: Rect, pixel: impl Fn(i32, i32, u32) -> Option<u32>) {
        self.each_row(area, |left, y, row| {
            for (x, to) in (left..).zip(row) {
                if let Some(pixel) = pixel(x, y, *to) {
                    *to = pixel;
                }
            }
        });
    }

    /// Adds a filled shape to what is covered already.
    pub fn cover(&self, figures: &[Figure], mask: &mut Mask) {
        fill_rows(&self.placed(figures), self.clip.intersect(mask.area), self.rows, &mut |x, y, cover| {
            for (all, new) in mask.row(x, y).iter_mut().zip(cover) {
                *all = (*all).max(*new);
            }
        });
    }

    pub fn fill_mask(&mut self, mask: &Mask, color: Color, inverted: bool) {
        let (alpha, color) = (u32::from(color.a), number(color));
        let mut other = Vec::new();
        self.each_row(mask.area, |left, y, row| {
            let cover = &mask.from(left, y)[..row.len()];
            if inverted {
                other.clear();
                other.extend(cover.iter().map(|cover| 255 - cover));
            }
            over_row(row, if inverted { &other } else { cover }, color, alpha);
        });
    }

    /// Pixels that are looked up one by one, inside of a mask.
    pub fn fill_with(&mut self, mask: &Mask, pixel: impl Fn(i32, i32) -> Option<u32>) {
        self.each_row(mask.area, |left, y, row| {
            for ((x, to), cover) in (left..).zip(row).zip(mask.from(left, y)) {
                if let (cover @ 1.., Some(pixel)) = (*cover, pixel(x, y)) {
                    *to = over(*to, pixel, ((pixel >> 24) * u32::from(cover) + 127) / 255);
                }
            }
        });
    }

    /// Letters, or anything else that is only known by how much of each pixel it covers.
    pub fn letters(&mut self, letters: &oddsnap_core::text::Mask, at: (i32, i32), color: Color) {
        let to = Rect::new(at.0, at.1, letters.width, letters.height);
        let part = |x: i32, y: i32| {
            let (x, y) = (x - to.x, y - to.y);
            if x < 0 || y < 0 || x >= to.w || y >= to.h { 0 } else { letters.cover[(y * to.w + x) as usize] }
        };
        let Some((around, degrees)) = self.turned else {
            let area = to.intersect(self.clip);
            for y in area.y..area.bottom() {
                let start = ((y - to.y) * to.w - to.x) as isize;
                let row = (start + area.x as isize) as usize..(start + area.right() as isize) as usize;
                self.blend(area.x, y, &letters.cover[row], color);
            }
            return;
        };
        let area = turned_area(to, around, degrees).intersect(self.clip);
        let mut cover = Vec::new();
        for y in area.y..area.bottom() {
            cover.clear();
            cover.extend((area.x..area.right()).map(|x| {
                let p = turn((x as f32 + 0.5, y as f32 + 0.5), around, -degrees);
                let (left, top) = ((p.0 - 0.5).floor(), (p.1 - 0.5).floor());
                let (across, down) = (p.0 - 0.5 - left, p.1 - 0.5 - top);
                let at = |dx: i32, dy: i32| f32::from(part(left as i32 + dx, top as i32 + dy));
                let upper = at(0, 0) * (1.0 - across) + at(1, 0) * across;
                let lower = at(0, 1) * (1.0 - across) + at(1, 1) * across;
                (upper * (1.0 - down) + lower * down).round() as u8
            }));
            self.blend(area.x, y, &cover, color);
        }
    }

    /// A picture as large as `to`.
    pub fn picture(&mut self, image: &Image, to: Rect, opacity: f32) {
        if to.is_empty() || image.width < 1 || image.height < 1 {
            return;
        }
        let opacity = (opacity.clamp(0.0, 1.0) * 255.0).round() as u32;
        let put = |under: u32, pixel: u32| over(under, pixel, ((pixel >> 24) * opacity + 127) / 255);
        let same_size = (to.w, to.h) == (image.width, image.height);
        let Some((around, degrees)) = self.turned else {
            self.each_row(to, |left, y, row| {
                if same_size {
                    let from = &image.pixels[((y - to.y) * image.width + left - to.x) as usize..];
                    return row.iter_mut().zip(from).for_each(|(pixel, from)| *pixel = put(*pixel, *from));
                }
                for (x, pixel) in (left..).zip(row) {
                    *pixel = put(*pixel, between(image, to, (x as f32 + 0.5, y as f32 + 0.5)));
                }
            });
            return;
        };

        self.each_row(turned_area(to, around, degrees), |left, y, row| {
            for (x, pixel) in (left..).zip(row) {
                let p = turn((x as f32 + 0.5, y as f32 + 0.5), around, -degrees);
                let inside = |at: f32, start: i32, size: i32| (at - start as f32).min((start + size) as f32 - at) + 0.5;
                let cover = inside(p.0, to.x, to.w).clamp(0.0, 1.0) * inside(p.1, to.y, to.h).clamp(0.0, 1.0);
                if cover > 0.0 {
                    let from = between(image, to, p);
                    *pixel = over(*pixel, from, ((from >> 24) as f32 * cover * opacity as f32 / 255.0).round() as u32);
                }
            }
        });
    }
}

fn turned_area(area: Rect, around: P, degrees: f32) -> Rect {
    let (left, top, right, bottom) = (area.x as f32, area.y as f32, area.right() as f32, area.bottom() as f32);
    let corners = [(left, top), (right, top), (left, bottom), (right, bottom)].map(|corner| crate::path::whole(turn(corner, around, degrees)));
    oddsnap_core::shape::bounds(&corners).unwrap_or(Rect::EMPTY).grow(2)
}

/// The color of a picture between its pixels, for a point of the area it is stretched to.
fn between(image: &Image, area: Rect, p: P) -> u32 {
    let place = |at: f32, start: i32, size: i32, pixels: i32| {
        let at = ((at - start as f32) * pixels as f32 / size as f32 - 0.5).clamp(0.0, (pixels - 1) as f32);
        (at as usize, (at as usize + 1).min(pixels as usize - 1), at.fract())
    };
    let (left, right, across) = place(p.0, area.x, area.w, image.width);
    let (top, bottom, down) = place(p.1, area.y, area.h, image.height);
    let at = |x: usize, y: usize| image.pixels[y * image.width as usize + x];
    let mut sum = [0f32; 4];
    for (pixel, share) in [
        (at(left, top), (1.0 - across) * (1.0 - down)),
        (at(right, top), across * (1.0 - down)),
        (at(left, bottom), (1.0 - across) * down),
        (at(right, bottom), across * down),
    ] {
        add(&mut sum, pixel, share);
    }
    average(&sum)
}

/// Colors count as much as they can be seen.
fn add(sum: &mut [f32; 4], pixel: u32, share: f32) {
    let alpha = (pixel >> 24) as f32 * share;
    for (i, sum) in sum[..3].iter_mut().enumerate() {
        *sum += channel(pixel, i as u32 * 8) as f32 * alpha;
    }
    sum[3] += alpha;
}

fn average(sum: &[f32; 4]) -> u32 {
    if sum[3] < 0.5 {
        return 0;
    }
    let part = |i: usize| (sum[i] / sum[3]).round().clamp(0.0, 255.0) as u32;
    (sum[3].round().min(255.0) as u32) << 24 | part(2) << 16 | part(1) << 8 | part(0)
}

/// Another size, smooth in both directions.
pub fn scaled(image: &Image, width: i32, height: i32) -> Image {
    if (width, height) == (image.width, image.height) {
        return image.clone();
    }
    let (across, down) = (shares(image.width, width), shares(image.height, height));
    let stride = image.width as usize;
    let mut rows: Vec<[f32; 4]> = Vec::with_capacity(width as usize * image.height as usize);
    for row in image.pixels.chunks_exact(stride) {
        rows.extend(across.iter().map(|(from, shares)| {
            let mut sum = [0.0; 4];
            for (pixel, share) in row[*from..].iter().zip(shares) {
                add(&mut sum, *pixel, *share);
            }
            sum
        }));
    }
    let mut pixels = Vec::with_capacity(width as usize * height as usize);
    let mut line = vec![[0f32; 4]; width as usize];
    for (from, shares) in &down {
        line.fill([0.0; 4]);
        for (row, share) in rows[from * width as usize..].chunks_exact(width as usize).zip(shares) {
            for (sum, part) in line.iter_mut().zip(row) {
                for (sum, part) in sum.iter_mut().zip(part) {
                    *sum += part * share;
                }
            }
        }
        pixels.extend(line.iter().map(average));
    }
    Image { pixels, width, height }
}

/// For each new pixel the first old one it is made of, and how much of each from there on.
fn shares(from: i32, to: i32) -> Vec<(usize, Vec<f32>)> {
    let step = from as f32 / to as f32;
    let wide = step.max(1.0);
    let cubic = |x: f32| match x.abs() {
        x if x < 1.0 => (1.5 * x - 2.5) * x * x + 1.0,
        x if x < 2.0 => ((-0.5 * x + 2.5) * x - 4.0) * x + 2.0,
        _ => 0.0,
    };
    (0..to)
        .map(|i| {
            let middle = (i as f32 + 0.5) * step - 0.5;
            let (first, last) = ((middle - 2.0 * wide).ceil() as i32, (middle + 2.0 * wide).floor() as i32);
            let start = first.clamp(0, from - 1);
            let mut shares = vec![0f32; (last.clamp(0, from - 1) - start + 1) as usize];
            for at in first..=last {
                // Beyond the edge it goes on like the edge.
                shares[(at.clamp(0, from - 1) - start) as usize] += cubic((at as f32 - middle) / wide);
            }
            let all: f32 = shares.iter().sum();
            shares.iter_mut().for_each(|share| *share /= all);
            (start as usize, shares)
        })
        .collect()
}

type Row<'a> = &'a mut dyn FnMut(i32, i32, &[u8]);

/// The pixels around a straight line.
fn around(a: P, b: P, reach: f32) -> Rect {
    Rect::edges((a.0.min(b.0) - reach).floor() as i32, (a.1.min(b.1) - reach).floor() as i32, (a.0.max(b.0) + reach).ceil() as i32, (a.1.max(b.1) + reach).ceil() as i32)
}

/// How much of the pixels from `x` on a line covers that starts at `a` and goes on by `d`. More than is there stays.
fn cover_line(cover: &mut [u8], x: i32, py: f32, a: P, d: P, size: f32, reach: f32) {
    const MANY: usize = 8;
    let part = |x: i32| {
        let px = x as f32 + 0.5 - a.0;
        let along = if size > 0.0 { ((px * d.0 + py * d.1) / size).clamp(0.0, 1.0) } else { 0.0 };
        let (ax, ay) = (px - along * d.0, py - along * d.1);
        (reach - (ax * ax + ay * ay).sqrt()).clamp(0.0, 1.0) * 255.0 + 0.5
    };
    let mut blocks = cover.chunks_exact_mut(MANY);
    let mut x = x;
    for block in blocks.by_ref() {
        // In steps that the processor does for all of them at once.
        let mut parts = [0i32; MANY];
        parts.iter_mut().zip(x..).for_each(|(to, x)| *to = part(x) as i32);
        block.iter_mut().zip(parts).for_each(|(cover, part)| *cover = (*cover).max(part as u8));
        x += MANY as i32;
    }
    blocks.into_remainder().iter_mut().zip(x..).for_each(|(cover, x)| *cover = (*cover).max(part(x) as u8));
}

/// Hands out the pixels a line covers, row by row, only where there are any.
fn stroke_rows(figures: &[Figure], width: f32, clip: Rect, rows: Option<&Rows>, row: Row) {
    if clip.is_empty() {
        return;
    }
    // GDI+ makes everything up to 1.5 pixels just one pixel wide, across or down: a slanted line gets thinner.
    let thin = width <= 1.5;
    let reach = if thin { 1.0 } else { width / 2.0 + 0.5 };
    let (left, right) = (clip.x as f32 - reach, clip.right() as f32 + reach);
    let mut pieces: Vec<(i32, i32, P, P)> = Vec::new();
    let mut add = |a: P, b: P| {
        let top = ((a.1.min(b.1) - reach - 0.5).floor() as i32).max(clip.y);
        let bottom = ((a.1.max(b.1) + reach - 0.5).ceil() as i32).min(clip.bottom() - 1);
        if top <= bottom && a.0.max(b.0) >= left && a.0.min(b.0) <= right && rows.is_none_or(|rows| rows.meets(around(a, b, reach + 2.0))) {
            pieces.push((top, bottom, a, b));
        }
    };
    for figure in figures {
        match figure.points[..] {
            [] => {}
            [dot] => add(dot, dot),
            [first, .., last] => {
                figure.points.windows(2).for_each(|pair| add(pair[0], pair[1]));
                if figure.closed {
                    add(last, first);
                }
            }
        }
    }
    pieces.sort_unstable_by_key(|piece| piece.0);

    let mut cover = vec![0u8; clip.w as usize];
    let mut touched: Vec<(i32, i32)> = Vec::new();
    let mut here: Vec<(i32, i32, P, P)> = Vec::new();
    let mut coming = pieces.into_iter().peekable();
    let mut y = clip.y;
    loop {
        here.retain(|piece| piece.1 >= y);
        if here.is_empty() {
            let Some(next) = coming.peek() else { return };
            y = y.max(next.0);
        }
        while let Some(piece) = coming.next_if(|piece| piece.0 <= y) {
            here.push(piece);
        }
        let middle = y as f32 + 0.5;
        for (_, _, a, b) in &here {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let size = dx * dx + dy * dy;
            let (mut from, mut to) = (a.0.min(b.0) - reach, a.0.max(b.0) + reach);
            if dy.abs() > 0.01 {
                // Only close to where the line is in this row.
                let (at, beside) = (a.0 + (middle - a.1) * dx / dy, reach * size.sqrt() / dy.abs());
                (from, to) = (from.max(at - beside), to.min(at + beside));
            }
            let (from, to) = ((from.floor() as i32 - 1).max(clip.x), (to.ceil() as i32 + 1).min(clip.right()));
            if from >= to {
                continue;
            }
            touched.push((from, to));
            let reach = if thin && size > 0.0 { dx.abs().max(dy.abs()) / size.sqrt() / 2.0 + 0.5 } else { reach };
            cover_line(&mut cover[(from - clip.x) as usize..(to - clip.x) as usize], from, middle - a.1, *a, (dx, dy), size, reach);
        }
        touched.sort_unstable();
        let mut done = clip.x;
        for (from, to) in touched.drain(..) {
            let from = from.max(done);
            if from < to {
                let part = &mut cover[(from - clip.x) as usize..(to - clip.x) as usize];
                row(from, y, part);
                part.fill(0);
                done = to;
            }
        }
        y += 1;
        if y >= clip.bottom() {
            return;
        }
    }
}

/// Rows that a pixel is divided in. Across it is exact to 1/256.
const FINE: i32 = 16;

/// Hands out the pixels a shape covers, row by row. In whole numbers, so that adding up cannot depend on where it starts.
fn fill_rows(figures: &[Figure], clip: Rect, rows: Option<&Rows>, row: Row) {
    if clip.is_empty() {
        return;
    }
    let (first, last) = (clip.y * FINE, clip.bottom() * FINE);
    let (left, right) = (clip.x * 256, clip.right() * 256);
    let mut crossings: Vec<(i32, i32, i32)> = Vec::new();
    for figure in figures {
        for (i, &a) in figure.points.iter().enumerate() {
            let b = figure.points[(i + 1) % figure.points.len()];
            let (low, high) = (a.1.min(b.1), a.1.max(b.1));
            let start = ((low * FINE as f32 - 0.5).ceil() as i32).max(first);
            let end = ((high * FINE as f32 - 0.5).ceil() as i32).min(last);
            let way = if a.1 < b.1 { 1 } else { -1 };
            for line in start..end {
                let y = (line as f32 + 0.5) / FINE as f32;
                let x = a.0 + (y - a.1) * (b.0 - a.0) / (b.1 - a.1);
                crossings.push((line, ((x * 256.0).round() as i32).clamp(left, right), way));
            }
        }
    }
    crossings.sort_unstable();

    // How much a pixel is covered itself, and how much all from here on are.
    let mut own = vec![0i32; clip.w as usize + 1];
    let mut onwards = vec![0i32; clip.w as usize + 2];
    let mut cover = vec![0u8; clip.w as usize];
    // The pixels that are not simply like the one before them.
    let mut ends: Vec<usize> = Vec::new();
    for lines in crossings.chunk_by(|a, b| a.0.div_euclid(FINE) == b.0.div_euclid(FINE)) {
        let y = lines[0].0.div_euclid(FINE);
        if rows.is_some_and(|rows| !rows.meets(Rect::new(clip.x, y, clip.w, 1))) {
            continue;
        }
        ends.clear();
        for line in lines.chunk_by(|a, b| a.0 == b.0) {
            let mut inside = 0;
            for pair in line.windows(2) {
                inside += pair[0].2;
                let (start, end) = (pair[0].1 - left, pair[1].1 - left);
                if inside == 0 || start >= end {
                    continue;
                }
                let (a, b) = (start >> 8, end >> 8);
                if a == b {
                    own[a as usize] += end - start;
                } else {
                    own[a as usize] += 256 - (start & 255);
                    own[b as usize] += end & 255;
                    onwards[a as usize + 1] += 256;
                    onwards[b as usize] -= 256;
                }
                ends.extend([a as usize, b as usize]);
            }
        }
        ends.sort_unstable();
        ends.dedup();
        let (Some(from), Some(last)) = (ends.first().copied(), ends.last().copied()) else { continue };
        let to = (last + 1).min(clip.w as usize);
        let part = |all: i32| ((all * 255 + 128 * FINE) / (256 * FINE)) as u8;
        let mut sum = 0;
        for (i, x) in ends.iter().enumerate() {
            // What is added for all pixels from one on begins at an end or right after it.
            sum += std::mem::take(&mut onwards[*x]);
            let own = std::mem::take(&mut own[*x]);
            if *x < to {
                cover[*x] = part(own + sum);
            }
            let next = ends.get(i + 1).copied().unwrap_or(to);
            if x + 1 < next {
                sum += std::mem::take(&mut onwards[x + 1]);
                cover[x + 1..next].fill(part(sum));
            }
        }
        // After the last one nothing goes on.
        onwards[last + 1] = 0;
        if from < to {
            row(clip.x + from as i32, y, &cover[from..to]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path::{curve, ellipse, round_rect};

    fn blank(width: i32, height: i32) -> Image {
        Image { pixels: vec![0xFFFF_FFFF; (width * height) as usize], width, height }
    }

    #[test]
    fn a_part_is_the_same_as_cut_from_the_whole() {
        let points: Vec<P> = (0..60).map(|i| (30.0 + i as f32 * 4.0, if i % 2 == 0 { 20.3 } else { 170.7 })).collect();
        let shapes = [Figure::open(curve(&points, 0.35)), round_rect((-20.0, 15.5, 200.0, 90.0), 12.0), ellipse((33.3, 44.4, 150.5, 99.0))];
        let draw = |clip: Rect| {
            let mut image = blank(300, 200);
            let mut to = Surface::new(&mut image, clip);
            to.stroke(&shapes, 3.7, Color::argb(120, 200, 20, 20));
            to.fill(&shapes[1..], Color::argb(90, 20, 200, 20));
            to.turn((150.0, 80.0), 33.0);
            to.fill(&shapes[1..], Color::argb(90, 20, 20, 200));
            image
        };
        let whole = draw(Rect::new(0, 0, 300, 200));
        for clip in [Rect::new(0, 0, 40, 200), Rect::new(77, 31, 61, 43), Rect::new(150, 10, 1, 180), Rect::new(290, 190, 50, 50)] {
            let part = draw(clip);
            for y in 0..200 {
                for x in 0..300 {
                    let at = (y * 300 + x) as usize;
                    let inside = clip.contains(oddsnap_core::geometry::Point { x, y });
                    assert_eq!(part.pixels[at], if inside { whole.pixels[at] } else { 0xFFFF_FFFF }, "{x} {y} {clip:?}");
                }
            }
        }
    }

    #[test]
    fn covers_exactly_its_size() {
        let mut image = blank(100, 100);
        Surface::new(&mut image, Rect::new(0, 0, 100, 100)).fill(&[ellipse((10.0, 10.0, 60.0, 60.0))], Color::rgb(0, 0, 0));
        let covered: f32 = image.pixels.iter().map(|p| 1.0 - (p & 255) as f32 / 255.0).sum();
        assert!((covered - std::f32::consts::PI * 900.0).abs() < 6.0, "{covered}");

        let mut image = blank(40, 40);
        let mut to = Surface::new(&mut image, Rect::new(0, 0, 40, 40));
        to.sharp(true);
        to.fill(&[round_rect((5.0, 5.0, 20.0, 20.0), 0.0)], Color::rgb(0, 0, 0));
        assert_eq!(image.pixels.iter().filter(|p| **p == 0xFF00_0000).count(), 400);
        assert_eq!(image.pixels.iter().filter(|p| **p == 0xFFFF_FFFF).count(), 1200);
    }

    #[test]
    fn a_color_over_nothing_stays_itself() {
        assert_eq!(over(0, 0x64FF_0000, 100), 0x64FF_0000);
        assert_eq!(over(0x0012_3456, 0xFFFF_0000, 255), 0xFFFF_0000);
        assert_eq!(over(0xFF00_0000, 0xFFFF_FFFF, 128), 0xFF80_8080);
    }

    #[test]
    fn another_size_keeps_plain_colors_and_the_average() {
        let plain = Image { pixels: vec![0x80C0_4020; 35], width: 7, height: 5 };
        for (w, h) in [(3, 9), (20, 2), (7, 5), (1, 1)] {
            assert!(scaled(&plain, w, h).pixels.iter().all(|p| *p == 0x80C0_4020), "{w} {h}");
        }
        let dots = Image { pixels: (0..4096).map(|i| if (i % 64 + i / 64) % 2 == 0 { 0xFFFF_FFFF } else { 0xFF00_0000 }).collect(), width: 64, height: 64 };
        let gray = scaled(&dots, 16, 16).pixels[8 * 16 + 8] & 255;
        assert!((120..136).contains(&gray), "{gray}");
    }
}
