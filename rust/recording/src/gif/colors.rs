//! The colors of one picture of a GIF: the 255 that are nearest to what it has, all together.
//!
//! As Xiaolin Wu does it: colors are cut into boxes, each time where that takes away most of the error. Sums over all
//! colors up to each one make a box cheap to look at, however many pixels it has.

/// One is left for "as before".
pub const MOST: usize = 255;
const SIDE: usize = 33;
/// Up to this many bits of a channel are looked up. Colors that share them get the same place.
const LOOK_BITS: u32 = 6;
const UNKNOWN: u16 = u16::MAX;

/// Pixels, red, green, blue, and the squares of all three.
type Sums = [i64; 5];

#[derive(Clone, Copy)]
struct Group {
    /// Not in it, but the next one is.
    from: [usize; 3],
    to: [usize; 3],
    /// How much better it gets by a cut, and where that is.
    gain: f64,
    cut: (usize, usize),
}

/// Kept from picture to picture, because filling it is faster than asking for new memory.
pub struct Colors {
    sums: Vec<Sums>,
    near: Vec<u16>,
    /// As long as there are few, each gets its own place. The number zero is free: it has no color.
    few: Vec<u32>,
    pub palette: Vec<u32>,
    red: [f32; 256],
    green: [f32; 256],
    blue: [f32; 256],
}

const FEW_PLACES: usize = 1024;

fn channels(pixel: u32) -> [u32; 3] {
    [pixel >> 16 & 255, pixel >> 8 & 255, pixel & 255]
}

fn place([r, g, b]: [usize; 3]) -> usize {
    (r * SIDE + g) * SIDE + b
}

fn look(pixel: u32) -> usize {
    let [r, g, b] = channels(pixel).map(|channel| channel >> (8 - LOOK_BITS));
    (r << (LOOK_BITS * 2) | g << LOOK_BITS | b) as usize
}

impl Default for Colors {
    fn default() -> Self {
        Self {
            sums: vec![[0; 5]; SIDE * SIDE * SIDE],
            near: vec![UNKNOWN; 1 << (LOOK_BITS * 3)],
            few: vec![0; FEW_PLACES],
            palette: Vec::new(),
            red: [0.0; 256],
            green: [0.0; 256],
            blue: [0.0; 256],
        }
    }
}

impl Colors {
    /// Starts a new picture.
    pub fn clear(&mut self) {
        self.sums.fill([0; 5]);
        self.few.fill(0);
        self.palette.clear();
    }

    /// Pixels that follow each other and look the same are counted at once.
    pub fn count(&mut self, pixel: u32, times: i64) {
        let all = channels(pixel);
        let sums = &mut self.sums[place(all.map(|channel| (channel >> 3) as usize + 1))];
        let [r, g, b] = all.map(i64::from);
        sums[0] += times;
        sums[1] += r * times;
        sums[2] += g * times;
        sums[3] += b * times;
        sums[4] += (r * r + g * g + b * b) * times;
        if self.palette.len() <= MOST {
            self.note(pixel | 0xFF00_0000);
        }
    }

    fn note(&mut self, pixel: u32) {
        let mut at = pixel.wrapping_mul(0x9E37_79B1) as usize >> 22;
        while self.few[at] != 0 {
            if self.few[at] == pixel {
                return;
            }
            at = (at + 1) % FEW_PLACES;
        }
        self.few[at] = pixel;
        self.palette.push(pixel);
    }

    /// Chooses them. True when every color has its own.
    pub fn choose(&mut self) -> bool {
        let is_exact = self.palette.len() <= MOST;
        if !is_exact {
            self.add_up();
            self.cut();
        }
        for (i, color) in self.palette.iter().enumerate() {
            let [r, g, b] = channels(*color).map(|channel| channel as f32);
            (self.red[i], self.green[i], self.blue[i]) = (r, g, b);
        }
        self.near.fill(UNKNOWN);
        for i in 0..self.palette.len() {
            self.near[look(self.palette[i])] = i as u16;
        }
        is_exact
    }

    /// Where a color is, when there are few.
    pub fn exact(&mut self, pixel: u32) -> u8 {
        let index = self.near[look(pixel)];
        if index != UNKNOWN && self.palette[usize::from(index)] == pixel {
            return index as u8;
        }
        self.palette.iter().position(|color| *color == pixel).unwrap_or(0) as u8
    }

    #[inline]
    pub fn nearest(&mut self, pixel: u32) -> u8 {
        let at = look(pixel);
        match self.near[at] {
            UNKNOWN => self.search(pixel, at),
            known => known as u8,
        }
    }

    #[cold]
    fn search(&mut self, pixel: u32, at: usize) -> u8 {
        let middle = |channel: u32| ((channel >> (8 - LOOK_BITS) << (8 - LOOK_BITS)) + (1 << (7 - LOOK_BITS))) as f32;
        let [r, g, b] = channels(pixel).map(middle);
        let mut far = [f32::MAX; 256];
        let count = self.palette.len();
        for (((far, red), green), blue) in far[..count].iter_mut().zip(&self.red).zip(&self.green).zip(&self.blue) {
            *far = (red - r) * (red - r) + (green - g) * (green - g) + (blue - b) * (blue - b);
        }
        let mut best = 0;
        for i in 1..count {
            if far[i] < far[best] {
                best = i;
            }
        }
        self.near[at] = best as u16;
        best as u8
    }

    fn add_up(&mut self) {
        for r in 1..SIDE {
            let mut area = [[0i64; 5]; SIDE];
            for g in 1..SIDE {
                let mut line = [0i64; 5];
                for (b, area) in area.iter_mut().enumerate().skip(1) {
                    let at = place([r, g, b]);
                    for i in 0..5 {
                        line[i] += self.sums[at][i];
                        area[i] += line[i];
                        self.sums[at][i] = self.sums[at - SIDE * SIDE][i] + area[i];
                    }
                }
            }
        }
    }

    fn inside(&self, from: [usize; 3], to: [usize; 3]) -> Sums {
        let mut sums = [0; 5];
        for corner in 0..8 {
            let at = place([0, 1, 2].map(|axis| if corner >> axis & 1 == 0 { to[axis] } else { from[axis] }));
            let is_added = [0, 1, 2].iter().filter(|axis| corner >> **axis & 1 == 1).count() % 2 == 0;
            for (sum, more) in sums.iter_mut().zip(self.sums[at]) {
                *sum += if is_added { more } else { -more };
            }
        }
        sums
    }

    fn group(&self, from: [usize; 3], to: [usize; 3]) -> Group {
        // The larger this is for both sides together, the smaller is the error that is left.
        let score = |sums: &Sums| sums[1..4].iter().map(|sum| (*sum as f64).powi(2)).sum::<f64>() / sums[0] as f64;
        let all = self.inside(from, to);
        let whole = score(&all);
        let mut group = Group { from, to, gain: 0.0, cut: (0, 0) };
        for axis in 0..3 {
            for at in from[axis] + 1..to[axis] {
                let mut until = to;
                until[axis] = at;
                let first = self.inside(from, until);
                let mut rest = all;
                (0..5).for_each(|i| rest[i] -= first[i]);
                if first[0] == 0 || rest[0] == 0 {
                    continue;
                }
                let gain = score(&first) + score(&rest) - whole;
                if gain > group.gain {
                    (group.gain, group.cut) = (gain, (axis, at));
                }
            }
        }
        group
    }

    fn cut(&mut self) {
        let mut groups = vec![self.group([0; 3], [SIDE - 1; 3])];
        while groups.len() < MOST {
            let Some(next) = (0..groups.len()).max_by(|a, b| groups[*a].gain.total_cmp(&groups[*b].gain)) else { break };
            let Group { from, to, gain, cut: (axis, at) } = groups[next];
            if gain <= 0.0 {
                break;
            }
            let (mut until, mut since) = (to, from);
            (until[axis], since[axis]) = (at, at);
            groups[next] = self.group(from, until);
            groups.push(self.group(since, to));
        }
        self.palette = groups
            .iter()
            .map(|group| {
                let sums = self.inside(group.from, group.to);
                let mean = |i: usize| ((sums[i] + sums[0] / 2) / sums[0].max(1)) as u32;
                0xFF00_0000 | mean(1) << 16 | mean(2) << 8 | mean(3)
            })
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn few_colors_stay_as_they_are() {
        let pixels = [0xFFFF_0000, 0xFF00_FF00, 0xFF00_00FF, 0xFFFF_FFFF, 0xFF00_0000, 0xFF01_0000];
        let mut colors = Colors::default();
        for _ in 0..2 {
            colors.clear();
            pixels.iter().for_each(|pixel| colors.count(*pixel, 3));
            assert!(colors.choose());
            for pixel in pixels {
                let index = colors.exact(pixel);
                assert_eq!(colors.palette[usize::from(index)], pixel);
            }
        }
    }

    #[test]
    fn many_colors_are_near_to_what_they_were() {
        let mut colors = Colors::default();
        colors.clear();
        let all: Vec<u32> = (0..100_000u32).map(|i| 0xFF00_0000 | ((i % 256) << 16) | ((i / 256 % 256) << 8) | ((i % 256) / 2)).collect();
        all.iter().for_each(|pixel| colors.count(*pixel, 1));
        // What fills most of a picture keeps exactly its color.
        colors.count(0xFFF8_F9FA, 1_000_000);
        assert!(!colors.choose());
        assert_eq!(colors.palette.len(), MOST);
        for pixel in all {
            let index = colors.nearest(pixel);
            let near = colors.palette[usize::from(index)];
            let far = channels(pixel).into_iter().zip(channels(near)).map(|(a, b)| a.abs_diff(b)).max().unwrap();
            assert!(far < 24, "{pixel:x} {near:x}");
        }
        let index = colors.nearest(0xFFF8_F9FA);
        assert_eq!(colors.palette[usize::from(index)], 0xFFF8_F9FA);
    }
}
