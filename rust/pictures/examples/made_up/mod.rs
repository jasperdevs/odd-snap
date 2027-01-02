//! Screenshots that nobody took: windows with text, code, photos and gradients. For measuring, always the same.

use oddsnap_core::canvas::Canvas;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::Color;

pub struct Dice(pub u32);

impl Dice {
    pub fn roll(&mut self, most: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 % most.max(1) as u32) as i32
    }
}

/// How much each of some made-up letters covers, a row of bytes after another.
pub struct Letters {
    masks: Vec<Vec<u8>>,
    width: i32,
    height: i32,
}

impl Letters {
    pub fn new(width: i32, height: i32) -> Self {
        let mut dice = Dice(77);
        let point = |dice: &mut Dice| Point { x: 1 + dice.roll(width - 2), y: 2 + dice.roll(height - 4) };
        let masks = (0..70)
            .map(|_| {
                let mut all = vec![0u8; (width * height) as usize];
                for _ in 0..2 + dice.roll(2) {
                    let (a, b) = (point(&mut dice), point(&mut dice));
                    let b = if dice.roll(2) == 0 { Point { x: a.x, ..b } } else { b };
                    let line = oddsnap_core::shape::line_mask(&[a, b], false, width as f32 / 7.0, Rect::new(0, 0, width, height));
                    all.iter_mut().zip(line).for_each(|(all, new)| *all = (*all).max(new));
                }
                all
            })
            .collect();
        Self { masks, width, height }
    }

    pub fn write(&self, to: &mut Canvas, dice: &mut Dice, area: Rect, color: impl Fn(&mut Dice) -> Color) {
        let mut y = area.y;
        while y + self.height < area.bottom() {
            let end = area.right() - dice.roll(area.w / 2);
            let mut x = area.x;
            while x < end && dice.roll(14) != 0 {
                let ink = color(dice);
                for _ in 0..2 + dice.roll(9) {
                    if x + self.width >= area.right() {
                        break;
                    }
                    // Some letters are far more common than others.
                    let which = dice.roll(70) * dice.roll(70) / 70;
                    to.fill_mask(&self.masks[which as usize], Rect::new(x, y, self.width, self.height), ink);
                    x += self.width;
                }
                x += self.width;
            }
            y += self.height * 3 / 2;
        }
    }
}

/// Soft shapes with the noise of a camera.
pub fn photo(image: &mut Image, area: Rect, dice: &mut Dice) {
    let waves: Vec<[f32; 4]> = (0..9).map(|i| [dice.roll(100) as f32 / 400.0 / (1 + i) as f32 + 0.002, dice.roll(100) as f32 / 400.0 / (1 + i) as f32, dice.roll(628) as f32 / 100.0, 14.0 + dice.roll(20) as f32]).collect();
    for y in area.y..area.bottom() {
        for x in area.x..area.right() {
            let mut sum = [110.0f32, 120.0, 130.0];
            for (i, [across, down, start, strong]) in waves.iter().enumerate() {
                sum[i % 3] += ((x as f32 * across + y as f32 * down) * 0.3 + start).sin() * strong;
                sum[(i + 1) % 3] += ((x as f32 * down - y as f32 * across) * 0.2 + start).sin() * strong * 0.6;
            }
            let noise = dice.roll(7) - 3;
            let [b, g, r] = sum.map(|v| (v as i32 + noise).clamp(0, 255) as u32);
            image.pixels[(y * image.width + x) as usize] = 0xFF00_0000 | r << 16 | g << 8 | b;
        }
    }
}

fn gradient(image: &mut Image, from: [f32; 3], to: [f32; 3]) {
    let (w, h) = (image.width, image.height);
    for y in 0..h {
        for x in 0..w {
            let t = (x as f32 / w as f32 + y as f32 / h as f32) / 2.0;
            let [b, g, r] = std::array::from_fn(|i| (from[i] + (to[i] - from[i]) * t) as u32);
            image.pixels[(y * w + x) as usize] = 0xFF00_0000 | r << 16 | g << 8 | b;
        }
    }
}

const fn gray(v: u8) -> Color {
    Color::rgb(v, v, v)
}

pub const KINDS: [&str; 4] = ["desktop", "document", "code", "photo"];

pub fn screenshot(kind: &str, width: i32, height: i32) -> Image {
    let mut image = Image { pixels: vec![0xFFFF_FFFF; width as usize * height as usize], width, height };
    let mut dice = Dice(4711);
    let all = Rect::new(0, 0, width, height);
    let size = (height / 1440).max(1);
    let letters = Letters::new(8 * size, 15 * size);
    let dark = |dice: &mut Dice| [Color::rgb(220, 220, 220), Color::rgb(86, 156, 214), Color::rgb(206, 145, 120), Color::rgb(106, 153, 85), Color::rgb(78, 201, 176)][dice.roll(5) as usize];
    let code = |image: &mut Image, area: Rect, dice: &mut Dice| {
        let mut to = Canvas::new(&mut image.pixels, width, height, all);
        to.fill(area, gray(30));
        to.fill(Rect::new(area.x, area.y, area.w, 36 * size), gray(50));
        to.fill(Rect::new(area.x, area.y, area.w / 6, area.h), gray(37));
        letters.write(&mut to, dice, Rect::new(area.x + 20, area.y + 50 * size, area.w / 6 - 30, area.h - 70), |_| gray(190));
        letters.write(&mut to, dice, Rect::new(area.x + area.w / 6 + 60, area.y + 50 * size, area.w * 5 / 6 - 80, area.h - 70), dark);
    };
    let document = |image: &mut Image, area: Rect, dice: &mut Dice| {
        let mut to = Canvas::new(&mut image.pixels, width, height, all);
        to.fill(area, Color::rgb(255, 255, 255));
        to.fill(Rect::new(area.x, area.y, area.w, 80 * size), Color::rgb(238, 240, 244));
        to.fill(Rect::new(area.x, area.y + 80 * size, area.w, size), gray(210));
        letters.write(&mut to, dice, Rect::new(area.x + 30, area.y + 20 * size, area.w - 60, 50 * size), |_| gray(60));
        letters.write(&mut to, dice, Rect::new(area.x + area.w / 8, area.y + 110 * size, area.w * 3 / 4, area.h - 130 * size), |_| gray(25));
        let picture = Rect::new(area.x + area.w / 8, area.y + area.h / 2, area.w / 3, area.h / 4);
        photo(image, picture, dice);
    };
    match kind {
        "photo" => photo(&mut image, all, &mut dice),
        "document" => document(&mut image, all, &mut dice),
        "code" => code(&mut image, all, &mut dice),
        _ => {
            gradient(&mut image, [190.0, 90.0, 30.0], [90.0, 40.0, 160.0]);
            code(&mut image, Rect::new(width / 20, height / 20, width / 2, height * 2 / 3), &mut dice);
            document(&mut image, Rect::new(width * 2 / 5, height / 6, width / 2, height * 3 / 4), &mut dice);
            let mut to = Canvas::new(&mut image.pixels, width, height, all);
            to.fill(Rect::new(0, height - 48 * size, width, 48 * size), Color::argb(220, 32, 32, 40));
            for i in 0..12 {
                to.fill_round(Rect::new(width / 2 - 300 * size + i * 48 * size, height - 40 * size, 32 * size, 32 * size), 7.0, Color::rgb((i * 20) as u8, 120, 255 - (i * 15) as u8));
            }
        }
    }
    image
}

/// The same number for the same pixels or bytes.
pub fn print_of(data: impl IntoIterator<Item = u32>) -> u64 {
    data.into_iter().fold(0xCBF2_9CE4_8422_2325, |hash, v| (hash ^ u64::from(v)).wrapping_mul(0x0100_0000_01B3))
}

/// Runs something a few times and says how long it took, at least and in the middle, in milliseconds.
pub fn time<T>(name: &str, runs: usize, mut run: impl FnMut() -> T) -> T {
    let mut last = None;
    let mut times: Vec<f64> = (0..runs.max(1))
        .map(|_| {
            let began = std::time::Instant::now();
            last = Some(std::hint::black_box(run()));
            began.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    print!("{name:<44} {:>9.3} {:>9.3}", times[0], times[times.len() / 2]);
    last.unwrap()
}
