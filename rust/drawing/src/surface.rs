//! Puts lines, shapes and pictures on pixels, with smooth edges. What a pixel becomes never depends on the clip, so a
//! part that is drawn again looks as it did in the whole.

use crate::path::{Figure, P};
use crate::turn::turn;
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;
use oddsnap_core::look::Color;

pub struct Surface<'a> {
    pixels: &'a mut [u32],
    /// Where on the canvas the pixels are.
    area: Rect,
    clip: Rect,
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
        Self { area, pixels: &mut image.pixels, clip: clip.intersect(area), turned: None, shift: 0.5 }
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

    fn row(&mut self, x: i32, y: i32, count: usize) -> &mut [u32] {
        let start = (y - self.area.y) as usize * self.area.w as usize + (x - self.area.x) as usize;
        &mut self.pixels[start..start + count]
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
        for (pixel, cover) in self.row(x, y, cover.len()).iter_mut().zip(cover) {
            *pixel = over(*pixel, color, (alpha * u32::from(*cover) + 127) / 255);
        }
    }

    /// With round ends and corners. Where a line crosses itself it is not darker.
    pub fn stroke(&mut self, figures: &[Figure], width: f32, color: Color) {
        stroke_rows(&self.placed(figures), width, self.clip, &mut |x, y, cover| self.blend(x, y, cover, color));
    }

    pub fn stroke_within(&mut self, figures: &[Figure], width: f32, color: Color, within: &Mask) {
        let mut part = Vec::new();
        stroke_rows(&self.placed(figures), width, self.clip, &mut |x, y, cover| {
            part.clear();
            part.extend((x..).zip(cover).map(|(x, cover)| (u32::from(*cover) * u32::from(within.at(x, y)) / 255) as u8));
            self.blend(x, y, &part, color);
        });
    }

    pub fn fill(&mut self, figures: &[Figure], color: Color) {
        fill_rows(&self.placed(figures), self.clip, &mut |x, y, cover| self.blend(x, y, cover, color));
    }

    /// Whole pixels, also when everything else is turned.
    pub fn fill_rect(&mut self, area: Rect, color: Color) {
        let area = area.intersect(self.clip);
        let cover = vec![255; area.w as usize];
        for y in area.y..area.bottom() {
            self.blend(area.x, y, &cover, color);
        }
    }

    /// Replaces what is there, also what is see-through.
    pub fn set(&mut self, area: Rect, pixel: impl Fn(i32, i32) -> Option<u32>) {
        self.change(area, |x, y, _| pixel(x, y));
    }

    /// A pixel at a time, made of what is there.
    pub fn change(&mut self, area: Rect, pixel: impl Fn(i32, i32, u32) -> Option<u32>) {
        let area = area.intersect(self.clip);
        for y in area.y..area.bottom() {
            for (x, to) in (area.x..).zip(self.row(area.x, y, area.w as usize)) {
                if let Some(pixel) = pixel(x, y, *to) {
                    *to = pixel;
                }
            }
        }
    }

    /// Adds a filled shape to what is covered already.
    pub fn cover(&self, figures: &[Figure], mask: &mut Mask) {
        fill_rows(&self.placed(figures), self.clip.intersect(mask.area), &mut |x, y, cover| {
            for (all, new) in mask.row(x, y).iter_mut().zip(cover) {
                *all = (*all).max(*new);
            }
        });
    }

    pub fn fill_mask(&mut self, mask: &Mask, color: Color, inverted: bool) {
        let area = mask.area.intersect(self.clip);
        for y in area.y..area.bottom() {
            let cover: Vec<u8> = (area.x..area.right()).map(|x| if inverted { 255 - mask.at(x, y) } else { mask.at(x, y) }).collect();
            self.blend(area.x, y, &cover, color);
        }
    }

    /// Pixels that are looked up one by one, inside of a mask.
    pub fn fill_with(&mut self, mask: &Mask, pixel: impl Fn(i32, i32) -> Option<u32>) {
        let area = mask.area.intersect(self.clip);
        for y in area.y..area.bottom() {
            for (x, to) in (area.x..).zip(self.row(area.x, y, area.w as usize)) {
                if let (cover @ 1.., Some(pixel)) = (mask.at(x, y), pixel(x, y)) {
                    *to = over(*to, pixel, ((pixel >> 24) * u32::from(cover) + 127) / 255);
                }
            }
        }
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
            let area = to.intersect(self.clip);
            for y in area.y..area.bottom() {
                for (x, pixel) in (area.x..).zip(self.row(area.x, y, area.w as usize)) {
                    let from = if same_size {
                        image.pixels[((y - to.y) * image.width + x - to.x) as usize]
                    } else {
                        between(image, to, (x as f32 + 0.5, y as f32 + 0.5))
                    };
                    *pixel = put(*pixel, from);
                }
            }
            return;
        };

        let area = turned_area(to, around, degrees).intersect(self.clip);
        for y in area.y..area.bottom() {
            for (x, pixel) in (area.x..).zip(self.row(area.x, y, area.w as usize)) {
                let p = turn((x as f32 + 0.5, y as f32 + 0.5), around, -degrees);
                let inside = |at: f32, start: i32, size: i32| (at - start as f32).min((start + size) as f32 - at) + 0.5;
                let cover = inside(p.0, to.x, to.w).clamp(0.0, 1.0) * inside(p.1, to.y, to.h).clamp(0.0, 1.0);
                if cover > 0.0 {
                    let from = between(image, to, p);
                    *pixel = over(*pixel, from, ((from >> 24) as f32 * cover * opacity as f32 / 255.0).round() as u32);
                }
            }
        }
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

/// Hands out the pixels a line covers, row by row, only where there are any.
fn stroke_rows(figures: &[Figure], width: f32, clip: Rect, row: Row) {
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
        if top <= bottom && a.0.max(b.0) >= left && a.0.min(b.0) <= right {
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
            let py = middle - a.1;
            for (x, cover) in (from..to).zip(&mut cover[(from - clip.x) as usize..]) {
                let px = x as f32 + 0.5 - a.0;
                let along = if size > 0.0 { ((px * dx + py * dy) / size).clamp(0.0, 1.0) } else { 0.0 };
                let (ax, ay) = (px - along * dx, py - along * dy);
                let part = ((reach - (ax * ax + ay * ay).sqrt()).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                *cover = (*cover).max(part);
            }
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
fn fill_rows(figures: &[Figure], clip: Rect, row: Row) {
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
    for lines in crossings.chunk_by(|a, b| a.0.div_euclid(FINE) == b.0.div_euclid(FINE)) {
        let (mut from, mut to) = (clip.w, 0);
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
                (from, to) = (from.min(a), to.max(b + 1));
            }
        }
        let to = to.min(clip.w);
        if from < to {
            let mut sum = 0;
            for x in from as usize..to as usize {
                sum += onwards[x];
                cover[x] = (((own[x] + sum) * 255 + 128 * FINE) / (256 * FINE)) as u8;
            }
            row(clip.x + from, lines[0].0.div_euclid(FINE), &cover[from as usize..to as usize]);
            own.fill(0);
            onwards.fill(0);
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
