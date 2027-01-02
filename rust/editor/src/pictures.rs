//! What the editor does to the pixels of a whole picture: cut a part out of it, turn it, make it larger or smaller, and
//! put another one next to it.

use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;
use oddsnap_drawing::surface_scaled;

type P = (f32, f32);
/// Windows cannot use larger pictures everywhere.
pub const LARGEST: i32 = 16_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Right,
    Left,
    /// Left becomes right.
    Sideways,
    UpsideDown,
}

impl Turn {
    /// Where a point of a picture of this size goes.
    pub fn point(self, p: P, (w, h): (f32, f32)) -> P {
        match self {
            Self::Right => (h - p.1, p.0),
            Self::Left => (p.1, w - p.0),
            Self::Sideways => (w - p.0, p.1),
            Self::UpsideDown => (p.0, h - p.1),
        }
    }

    pub fn picture(self, image: &Image) -> Image {
        let (w, h) = (image.width, image.height);
        let is_quarter = matches!(self, Self::Right | Self::Left);
        let (width, height) = if is_quarter { (h, w) } else { (w, h) };
        let from = |x: i32, y: i32| match self {
            Self::Right => (y, h - 1 - x),
            Self::Left => (w - 1 - y, x),
            Self::Sideways => (w - 1 - x, y),
            Self::UpsideDown => (x, h - 1 - y),
        };
        make(width, height, |x, y| {
            let (x, y) = from(x, y);
            image.pixels[(y * w + x) as usize]
        })
    }
}

fn make(width: i32, height: i32, pixel: impl Fn(i32, i32) -> u32) -> Image {
    let mut pixels = Vec::with_capacity(width as usize * height as usize);
    for y in 0..height {
        pixels.extend((0..width).map(|x| pixel(x, y)));
    }
    Image { pixels, width, height }
}

pub fn part(image: &Image, area: Rect) -> Image {
    let area = area.intersect(Rect::new(0, 0, image.width, image.height));
    make(area.w, area.h, |x, y| image.pixels[((y + area.y) * image.width + x + area.x) as usize])
}

/// Without a band all the way across, level or upright.
pub fn without_band(image: &Image, band: Rect, level: bool) -> Image {
    let (width, height) = if level { (image.width, image.height - band.h) } else { (image.width - band.w, image.height) };
    make(width, height, |x, y| {
        let (x, y) = match level {
            true => (x, if y >= band.y { y + band.h } else { y }),
            false => (if x >= band.x { x + band.w } else { x }, y),
        };
        image.pixels[(y * image.width + x) as usize]
    })
}

pub fn resized(image: &Image, width: i32, height: i32) -> Image {
    surface_scaled(image, width.clamp(1, LARGEST), height.clamp(1, LARGEST))
}

/// As large as it can be in some room, but never larger than it is.
pub fn fit((w, h): (i32, i32), room: (i32, i32)) -> (i32, i32) {
    let (w, h) = (f64::from(w.max(1)), f64::from(h.max(1)));
    let scale = (f64::from(room.0) / w).min(f64::from(room.1) / h).min(1.0);
    (((w * scale).round_ties_even() as i32).max(1), ((h * scale).round_ties_even() as i32).max(1))
}

/// Another picture on the right of this one, as high as it, with some white in between.
pub fn beside(image: &Image, other: &Image) -> Image {
    let wide = (f64::from(other.width) * f64::from(image.height) / f64::from(other.height.max(1))).round_ties_even() as i32;
    let (wide, gap) = (wide.clamp(1, LARGEST), (image.width / 60).max(8));
    let other = resized(other, wide, image.height);
    let width = (image.width + gap + wide).min(LARGEST.max(image.width));
    make(width, image.height, |x, y| {
        let at = |image: &Image, x: i32| over_white(image.pixels[(y * image.width + x) as usize]);
        if x < image.width {
            at(image, x)
        } else if x < image.width + gap {
            0xFFFF_FFFF
        } else {
            at(&other, x - image.width - gap)
        }
    })
}

fn over_white(pixel: u32) -> u32 {
    let alpha = pixel >> 24;
    let part = |shift: u32| (((pixel >> shift & 255) * alpha + 255 * (255 - alpha) + 127) / 255) << shift;
    0xFF00_0000 | part(16) | part(8) | part(0)
}

/// An area of a picture that is shown smaller, on the picture itself.
pub fn scaled_area(area: Rect, small: &Image, real: &Image) -> Rect {
    let (x, y) = (f64::from(real.width) / f64::from(small.width.max(1)), f64::from(real.height) / f64::from(small.height.max(1)));
    let on = |v: i32, scale: f64| (f64::from(v) * scale).round_ties_even() as i32;
    Rect::edges(on(area.x, x), on(area.y, y), on(area.right(), x), on(area.bottom(), y)).intersect(Rect::new(0, 0, real.width, real.height))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbered(width: i32, height: i32) -> Image {
        make(width, height, |x, y| 0xFF00_0000 | (y * width + x) as u32)
    }

    #[test]
    fn pixels_and_points_turn_the_same_way() {
        let image = numbered(5, 3);
        for turn in [Turn::Right, Turn::Left, Turn::Sideways, Turn::UpsideDown] {
            let turned = turn.picture(&image);
            for y in 0..3 {
                for x in 0..5 {
                    let to = turn.point((x as f32 + 0.5, y as f32 + 0.5), (5.0, 3.0));
                    assert_eq!(turned.pixels[to.1 as usize * turned.width as usize + to.0 as usize], image.pixels[(y * 5 + x) as usize], "{turn:?}");
                }
            }
        }
        assert_eq!(Turn::Left.picture(&Turn::Right.picture(&image)), image);
    }

    #[test]
    fn bands_and_parts() {
        let image = numbered(5, 4);
        let low = |image: &Image| image.pixels.iter().map(|pixel| pixel & 0xFF).collect::<Vec<_>>();
        assert_eq!(low(&part(&image, Rect::new(3, 2, 9, 9))), [13, 14, 18, 19]);
        assert_eq!(low(&without_band(&image, Rect::new(0, 1, 5, 2), true)), [0, 1, 2, 3, 4, 15, 16, 17, 18, 19]);
        assert_eq!(low(&without_band(&image, Rect::new(1, 0, 3, 4), false)), [0, 4, 5, 9, 10, 14, 15, 19]);
    }

    #[test]
    fn two_pictures_beside_each_other_are_as_high() {
        let both = beside(&numbered(60, 40), &numbered(10, 10));
        assert_eq!((both.width, both.height), (60 + 8 + 40, 40));
        assert_eq!(both.pixels[62], 0xFFFF_FFFF);
        assert_eq!(over_white(0x8000_0000), 0xFF7F_7F7F);
    }

    #[test]
    fn a_picture_is_never_shown_larger_than_it_is() {
        assert_eq!((fit((800, 600), (400, 400)), fit((80, 60), (400, 400))), ((400, 300), (80, 60)));
        assert_eq!(scaled_area(Rect::new(10, 10, 20, 20), &numbered(50, 50), &numbered(100, 150)), Rect::new(20, 30, 40, 60));
    }
}
