//! Puts the pictures of a scrolling capture together. Each picture is compared with the one before it, row by row, with
//! some tolerance, so a playing video, an animation or a blinking caret does not break the match. Parts that stay in
//! place, like a fixed header or footer, are left out of the comparison and appear once. A picture is only added when it
//! is clear where it fits: nothing is guessed.

use crate::paint::channel;
use oddsnap_core::image::Image;

/// Taller than this, pictures get too big to save and open.
pub const LONGEST_PAGE: i32 = 50_000;

/// How many pixels a page may have. A 32-bit program has far less room for them.
const MOST_PIXELS: i32 = if cfg!(target_pointer_width = "64") { 100_000_000 } else { 24_000_000 };

const BUCKETS: usize = 48;
const SAMPLE_ROWS: usize = 160;
const FEWEST_USEFUL_ROWS: usize = 6;
/// Rows with detail an overlap needs. The edges of a picture can be all there is.
const FEWEST_TELLING_ROWS: usize = 2;
const CANDIDATES: usize = 24;
/// Rows that may still look different where the pictures match, from what changed in between.
const MOST_DIFFERING: f64 = 0.2;
/// How much better than anywhere else the best place has to be.
const SMALLEST_LEAD: f64 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Added {
    Yes,
    NoChange,
    NoMatch,
    Full,
}

pub struct Stitcher {
    /// All rows that are finished, without what stays at the bottom.
    page: Vec<u32>,
    last: Image,
    last_prints: Prints,
    /// Where the part that is added ended in the last picture. Below it is what stays at the bottom.
    bottom: i32,
    last_shift: i32,
    count: usize,
    most_height: i32,
}

/// How tall a page this wide may get: a wide one reaches the memory it may use sooner.
fn most_height(width: i32, view: i32) -> i32 {
    (MOST_PIXELS / width.max(1)).max(view).min(LONGEST_PAGE.max(view))
}

impl Stitcher {
    pub fn new(first: Image) -> Self {
        Self {
            page: Vec::new(),
            last_prints: Prints::new(&first),
            bottom: first.height,
            last_shift: 0,
            count: 0,
            most_height: most_height(first.width, first.height),
            last: first,
        }
    }

    /// How tall the result is so far.
    pub fn height(&self) -> i32 {
        if self.count == 0 {
            return self.last.height;
        }
        let all = (self.page.len() / self.last.width as usize) as i32 + self.last.height - self.bottom;
        all.min(self.most_height)
    }

    /// Pictures added after the first one.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Compares with the last picture and adds what is new.
    pub fn add(&mut self, frame: Image) -> Added {
        if (frame.width, frame.height) != (self.last.width, self.last.height) {
            return Added::NoMatch;
        }
        let prints = Prints::new(&frame);
        let view = Pair { before: &self.last, after: &frame, old: &self.last_prints, new: &prints };
        // Without the bottom of the last one, which can have been drawn too late, when it is not clear with it.
        let found = view.shift(self.last_shift, 0).or_else(|| view.shift(self.last_shift, frame.height / 4));
        let Some(found) = found else { return Added::NoMatch };
        if found.shift == 0 {
            return Added::NoChange;
        }
        if self.height() >= self.most_height {
            return Added::Full;
        }

        let bottom = frame.height - found.footer;
        if self.count == 0 {
            self.page.extend_from_slice(rows(&self.last, 0, bottom));
            self.bottom = bottom;
        }
        self.repair(view.late_from(self.bottom, &found), &frame, found.shift);
        // The page continues right after what was added last, wherever the fixed part at the bottom ends now.
        let start = found.header.max(self.bottom - found.shift);
        let count = (bottom - start).min(self.most_height - self.height());
        self.bottom = start;
        if count > 0 {
            self.page.extend_from_slice(rows(&frame, start, start + count));
            self.bottom = start + count;
        }
        self.last = frame;
        self.last_prints = prints;
        self.last_shift = found.shift;
        self.count += 1;
        if self.height() >= self.most_height { Added::Full } else { Added::Yes }
    }

    /// Puts what `frame` shows over the last rows of the page, from the row `top` of the picture before it.
    fn repair(&mut self, top: Option<i32>, frame: &Image, shift: i32) {
        let Some(top) = top else { return };
        let end = self.page.len();
        let better = rows(frame, top - shift, self.bottom - shift);
        self.page[end - better.len()..].copy_from_slice(better);
    }

    /// The whole page.
    pub fn finish(mut self) -> Image {
        if self.count == 0 {
            return self.last;
        }
        let height = self.height();
        self.page.extend_from_slice(rows(&self.last, self.bottom, self.last.height));
        self.page.truncate(height as usize * self.last.width as usize);
        Image { pixels: self.page, width: self.last.width, height }
    }
}

fn rows(image: &Image, from: i32, to: i32) -> &[u32] {
    &image.pixels[from as usize * image.width as usize..to as usize * image.width as usize]
}

/// How far the content moved up between two pictures, and how much at the top and bottom stayed in place.
struct Shift {
    shift: i32,
    header: i32,
    footer: i32,
}

/// Two pictures of one size.
struct Pair<'a> {
    before: &'a Image,
    after: &'a Image,
    old: &'a Prints,
    new: &'a Prints,
}

type Steady = [bool; BUCKETS];

impl Pair<'_> {
    /// None when it can't be told. So many rows above what stays at the bottom are left out.
    fn shift(&self, expected: i32, left_out: i32) -> Option<Shift> {
        let height = self.before.height;
        if self.difference(&self.sample(0, height), 0, height, None, false).is_some_and(|d| d <= MOST_DIFFERING) {
            return Some(Shift { shift: 0, header: 0, footer: 0 }); // at most a caret or a video changed
        }
        // Parts that stayed in place, like a fixed header or footer, or plain space of the page itself. They are left
        // out of the comparison; `add` makes sure nothing of the page is lost either way.
        let most = height / 3;
        let header = (0..most).take_while(|y| self.same(*y)).count() as i32;
        let footer = (0..most).take_while(|y| self.same(height - 1 - y)).count() as i32;
        let (top, bottom) = (header, height - footer - left_out);
        let content = bottom - top;
        let largest = content - (content / 5).max(8);
        let rows = self.sample(top, bottom);
        if rows.len() < FEWEST_USEFUL_ROWS {
            return None;
        }

        // Where most columns agree makes a short list. Columns that keep changing, like a video, disagree everywhere.
        let mut scores: Vec<(i32, f64, usize)> = Vec::new();
        for shift in 1..=largest {
            // Row "row" of the new picture showed at "row + shift" in the one before.
            let compared = rows.iter().filter(|row| *row + shift < bottom);
            let (count, agreed) = compared.fold((0, 0), |(count, agreed), row| {
                (count + 1, agreed + (0..BUCKETS).filter(|b| self.agrees(row + shift, *row, *b)).count())
            });
            if count >= FEWEST_USEFUL_ROWS {
                scores.push((shift, agreed as f64 / count as f64 - f64::from((shift - expected).abs()) * 1e-6, agreed));
            }
        }
        // Then the actual pixels decide, and settle what the tolerance left a row off. The best place has to be clearly
        // better than any other: plain or repeating content could fit in several.
        // The best agreeing, and the most agreeing in all: a sliver of overlap agrees easily, a big one is surer.
        // Scrolling usually keeps its pace, so the last distance is always tried too.
        let mut candidates: Vec<i32> = Vec::new();
        let mut consider = |shift: i32| {
            for shift in shift - 1..=shift + 1 {
                if (1..=largest).contains(&shift) && !candidates.contains(&shift) {
                    candidates.push(shift);
                }
            }
        };
        scores.sort_by(|a, b| b.1.total_cmp(&a.1));
        scores.iter().take(CANDIDATES / 2).for_each(|score| consider(score.0));
        scores.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
        scores.iter().take(CANDIDATES / 2).for_each(|score| consider(score.0));
        consider(expected);

        // Each with its own columns finds the likely place. Then all are judged on that place's columns, or one that set
        // more aside would look better than it is.
        let likely = candidates.iter().filter_map(|shift| Some((*shift, self.difference(&rows, *shift, bottom, None, false)?)));
        let likely = likely.reduce(|best, one| if one.1 < best.1 { one } else { best })?.0;
        let steady = self.steady(&rows, likely, bottom)?;
        let judged = |shift: i32, fine: bool| self.difference(&rows, shift, bottom, Some(&steady), fine);
        let mut tried: Vec<(i32, f64)> = candidates.iter().filter_map(|shift| Some((*shift, judged(*shift, false)?))).collect();
        // Only places nearly as good as the best need the closer look.
        let close = tried.iter().map(|t| t.1).reduce(f64::min)? + 0.02;
        for (shift, difference) in tried.iter_mut().filter(|t| t.1 <= close) {
            *difference = judged(*shift, true)?;
        }
        let best = tried.iter().copied().reduce(|best, one| if one.1 < best.1 { one } else { best })?;
        let others = tried.iter().filter(|other| (other.0 - best.0).abs() > 2).map(|other| other.1);
        let clear = others.reduce(f64::min).unwrap_or(1.0) - best.1 >= SMALLEST_LEAD.max(best.1 * 2.0);
        (best.1 <= MOST_DIFFERING && clear).then_some(Shift { shift: best.0, header, footer })
    }

    /// Some programs move their page first and draw what is new at the bottom a moment later. A picture from in between
    /// still has old rows there, and the next one shows what they should be. Gives the first of them, in the picture
    /// before. A row where only a part is different, like a button that stays in place, is left as it is.
    fn late_from(&self, bottom: i32, found: &Shift) -> Option<i32> {
        let highest = (bottom - self.before.height / 4).max(found.header + found.shift);
        let (mut first, mut late, mut fine) = (None, 0, 0);
        for row in (highest..bottom).rev() {
            let (mut all, mut other) = (0, 0);
            for b in 0..BUCKETS {
                let differs = !self.agrees(row, row - found.shift, b);
                all += usize::from(differs || self.old.tells(row, b) || self.new.tells(row - found.shift, b));
                other += usize::from(differs);
            }
            if all == 0 {
                continue;
            }
            if other * 4 >= all * 3 {
                late += 1;
                // One or two can be a caret or a line that lights up.
                if late > 2 && late > fine {
                    first = Some(row);
                }
            } else {
                fine += 1;
            }
            if fine > late + 2 {
                break;
            }
        }
        first
    }

    /// Up to [`SAMPLE_ROWS`] rows of the new picture: every row with detail first, since a picture's edge may be a single
    /// row, then others evenly spread.
    fn sample(&self, top: i32, bottom: i32) -> Vec<i32> {
        let (detailed, plain): (Vec<i32>, Vec<i32>) = (top..bottom).partition(|row| self.new.has_detail(*row, None));
        let spread = |rows: &[i32], count: usize| (0..count).map(|i| rows[i * rows.len() / count]).collect::<Vec<_>>();
        if detailed.len() >= SAMPLE_ROWS {
            return spread(&detailed, SAMPLE_ROWS);
        }
        let mut rows = spread(&plain, plain.len().min(SAMPLE_ROWS - detailed.len()));
        rows.extend(detailed);
        rows.sort_unstable();
        rows
    }

    /// The share of rows that look different at this shift, leaving out columns that keep changing. Most columns have to
    /// stay: a part that keeps changing is fine, a different place on the page is not. None when that is not the case.
    fn difference(&self, rows: &[i32], shift: i32, bottom: i32, steady: Option<&Steady>, fine: bool) -> Option<f64> {
        let own = if steady.is_none() { self.steady(rows, shift, bottom) } else { None };
        let steady = steady.or(own.as_ref())?;
        let compared: Vec<i32> = rows.iter().copied().filter(|row| row + shift < bottom).collect();
        if compared.len() < FEWEST_USEFUL_ROWS {
            return None;
        }
        let count = compared.len() as f64;
        let steady_count = steady.iter().filter(|s| **s).count();

        // The overlap has to show something in the columns that are used: empty space fits anywhere, and empty columns
        // agree whether the page moved or not. A place shown by a few rows is less certain than by many.
        let tells = |row: &&i32| self.new.has_detail(**row, Some(steady)) && self.old.has_detail(*row + shift, Some(steady));
        let telling = compared.iter().filter(tells).count();
        if telling < FEWEST_TELLING_ROWS {
            return None;
        }
        let uncertainty = 0.5 / telling as f64;

        // A row differs when more than a few of its pixels clearly changed: a caret or smoothing doesn't count.
        let width = self.new.bucket;
        let allowed = (steady_count * width / 200).max(2); // every other pixel is looked at
        let changed = |row: &&i32| self.differences(*row + shift, **row, steady).filter(|d| *d > 60).take(allowed + 1).count() > allowed;
        let differing = compared.iter().filter(changed).count();
        // Setting columns aside costs a little, so a wrong place can't win by ignoring half the picture.
        let aside = (BUCKETS - steady_count) as f64 / BUCKETS as f64 * 0.1;
        let result = differing as f64 / count + uncertainty + aside;
        if !fine {
            return Some(result);
        }
        // How much the pixels differ in all decides between neighbors that both pass: on smooth content they can be
        // equally few rows apart.
        let total: u64 = compared.iter().flat_map(|row| self.differences(row + shift, *row, steady)).map(u64::from).sum();
        Some(result + total as f64 / (compared.len() * steady_count * width * 3) as f64 * 1e-6)
    }

    /// The columns that agree at this shift: most of them have to. A part that keeps changing, like a video, is set
    /// aside, with a column on each side that may hold some of it. None when too little agrees.
    fn steady(&self, rows: &[i32], shift: i32, bottom: i32) -> Option<Steady> {
        let compared = || rows.iter().filter(|row| *row + shift < bottom);
        let count = compared().count();
        if count < FEWEST_USEFUL_ROWS {
            return None;
        }
        let agrees: Steady =
            std::array::from_fn(|b| compared().filter(|row| self.agrees(*row + shift, **row, b)).count() as f64 >= count as f64 * 0.9);
        let steady: Steady = std::array::from_fn(|b| agrees[b.saturating_sub(1)] && agrees[b] && agrees[(b + 1).min(BUCKETS - 1)]);
        (steady.iter().filter(|s| **s).count() >= BUCKETS / 2).then_some(steady)
    }

    /// Whether one column of two rows looks the same.
    fn agrees(&self, old: i32, new: i32, bucket: usize) -> bool {
        let (old, new) = (self.old.rows[old as usize][bucket], self.new.rows[new as usize][bucket]);
        let width = self.new.bucket as u32;
        old.light.abs_diff(new.light) <= width * 6 && old.detail.abs_diff(new.detail) <= width * 8
    }

    fn inner(&self, image: &'_ Image, y: i32) -> std::ops::Range<usize> {
        let start = y as usize * image.width as usize + self.new.left;
        start..start + self.new.width
    }

    /// Exactly the same row in both.
    fn same(&self, y: i32) -> bool {
        self.before.pixels[self.inner(self.before, y)] == self.after.pixels[self.inner(self.after, y)]
    }

    /// How much every other pixel of two rows differs, in the steady columns.
    fn differences<'b>(&'b self, old: i32, new: i32, steady: &'b Steady) -> impl Iterator<Item = u32> + 'b {
        let old = &self.before.pixels[self.inner(self.before, old)];
        let new = &self.after.pixels[self.inner(self.after, new)];
        let bucket = self.new.bucket;
        old.iter()
            .zip(new)
            .enumerate()
            .step_by(2)
            .filter(move |(x, _)| steady[(x / bucket).min(BUCKETS - 1)])
            .map(|(_, (a, b))| [0, 8, 16].iter().map(|shift| channel(*a, *shift).abs_diff(channel(*b, *shift))).sum())
    }
}

#[derive(Clone, Copy, Default)]
struct Print {
    light: u32,
    detail: u32,
}

/// A short summary of every row: how bright each of a few columns is, and how much detail it has. Leaves out the edges,
/// where scroll bars are.
struct Prints {
    rows: Vec<[Print; BUCKETS]>,
    left: usize,
    width: usize,
    /// How wide one column is. The last one also has what is left over.
    bucket: usize,
}

fn light(pixel: u32) -> u32 {
    (channel(pixel, 0) * 29 + channel(pixel, 8) * 150 + channel(pixel, 16) * 77) >> 8
}

impl Prints {
    fn new(image: &Image) -> Self {
        let whole = image.width as usize;
        let left = (whole / 5).min((whole / 40).max(2)); // scroll bars
        let width = whole - left * 2;
        let bucket = (width / BUCKETS).max(1);
        let read = |row: &[u32]| {
            let mut prints = [Print::default(); BUCKETS];
            let row = &row[left..left + width];
            let mut previous = row.first().map_or(0, |p| light(*p));
            for (x, pixel) in row.iter().enumerate() {
                let light = light(*pixel);
                let print = &mut prints[(x / bucket).min(BUCKETS - 1)];
                print.light += light;
                print.detail += light.abs_diff(previous);
                previous = light;
            }
            prints
        };
        Self { rows: image.pixels.chunks_exact(whole).map(read).collect(), left, width, bucket }
    }

    /// Text, lines or pictures, not just a plain color, in the columns that are steady. A row that differs a lot from the
    /// one above counts too: the top or bottom edge of a picture tells where it is as well as text does.
    /// Whether this column of the row shows something.
    fn tells(&self, y: i32, bucket: usize) -> bool {
        let y = y as usize;
        let own = self.rows[y][bucket];
        let above = self.rows[y.saturating_sub(1)][bucket];
        own.detail > self.bucket as u32 / 2 || own.light.abs_diff(above.light) > self.bucket as u32 * 2
    }

    fn has_detail(&self, y: i32, steady: Option<&Steady>) -> bool {
        let y = y as usize;
        let (mut across, mut down, mut width) = (0, 0, 0);
        for b in (0..BUCKETS).filter(|b| steady.is_none_or(|steady| steady[*b])) {
            across += self.rows[y][b].detail;
            if y > 0 {
                down += self.rows[y][b].light.abs_diff(self.rows[y - 1][b].light);
            }
            width += self.bucket as u32;
        }
        width > 0 && (across > width / 2 || down > width * 2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::{blank, copy, fill, rectangle, Inside};
    use oddsnap_core::geometry::Rect;

    const WIDTH: i32 = 700;
    const VIEW: i32 = 420;
    const HEADER: i32 = 50;
    const FOOTER: i32 = 30;
    const CONTENT: i32 = VIEW - HEADER - FOOTER;
    /// Stays on the screen while the page moves.
    const VIDEO: Rect = Rect::new(420, 140, 160, 120);

    struct Random(u32);

    impl Random {
        fn below(&mut self, most: i32) -> i32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            (self.0 % most as u32) as i32
        }
    }

    fn paint(to: &mut Image, area: Rect, color: u32) {
        fill(to, &[rectangle((area.x as f32, area.y as f32, area.w as f32, area.h as f32))], Inside::Odd, color);
    }

    /// Lines of made-up letters, pictures and empty space.
    fn page(height: i32, paper: u32, ink: u32) -> Image {
        let mut page = blank(WIDTH, height, paper).unwrap();
        let mut random = Random(3);
        let mut y = 10;
        while y < height - 200 {
            match random.below(10) {
                0 => {
                    for row in 0..160 {
                        for x in 0..300 {
                            page.pixels[((y + row) * WIDTH + 20 + x) as usize] = 0xFF00_0000 | ((255 - x / 2) << 16 | (80 + row) << 8 | (x / 3)) as u32;
                        }
                    }
                    y += 180;
                }
                1 => y += 90,
                _ => {
                    let mut x = 20 + random.below(30);
                    while x < 600 {
                        let (w, h) = (1 + random.below(3), 4 + random.below(9));
                        paint(&mut page, Rect::new(x, y + 14 - h, w, h), ink);
                        paint(&mut page, Rect::new(x, y + random.below(12), 5, 2), ink);
                        x += if random.below(6) == 0 { 14 } else { 7 };
                    }
                    y += 22;
                }
            }
        }
        page
    }

    struct Browser {
        page: Image,
        noise: Random,
    }

    impl Browser {
        fn new() -> Self {
            Self { page: page(5000, 0xFFFF_FFFF, 0xFF00_0000), noise: Random(7) }
        }

        /// What the screen shows when the page is scrolled down.
        fn frame(&mut self, scroll: i32, caret: bool) -> Image {
            let mut frame = blank(WIDTH, VIEW, 0xFF46_82B4).unwrap();
            copy(&self.page, Rect::new(0, scroll, WIDTH, CONTENT), &mut frame, 0, HEADER);
            paint(&mut frame, Rect::new(0, VIEW - FOOTER, WIDTH, FOOTER), 0xFF69_6969);
            paint(&mut frame, Rect::new(12, 16, 90, 12), 0xFFFF_FFFF);
            for y in (VIDEO.y..VIDEO.bottom()).step_by(4) {
                for x in (VIDEO.x..VIDEO.right()).step_by(4) {
                    let color = 0xFF00_0000 | self.noise.below(0xFF_FFFF) as u32;
                    paint(&mut frame, Rect::new(x, y, 4, 4), color);
                }
            }
            if caret {
                paint(&mut frame, Rect::new(200, 300, 2, 18), 0xFF00_0000);
            }
            frame
        }

        fn stitch(&mut self, positions: &[i32]) -> (Image, usize) {
            let mut stitcher = Stitcher::new(self.frame(0, false));
            for position in &positions[1..] {
                stitcher.add(self.frame(*position, position % 3 == 0));
            }
            let count = stitcher.count();
            (stitcher.finish(), count)
        }

        /// The header, the page down to where the last picture ended, and the footer, apart from the video.
        fn assert_is_the_page(&self, result: &Image, last: i32) {
            assert_eq!(result.height, HEADER + last + CONTENT + FOOTER);
            let row = |image: &Image, y: i32| {
                // The video and the caret are on the screen, not the page, so they show up wherever a strip was taken.
                let row = &image.pixels[(y * WIDTH) as usize..][..WIDTH as usize];
                [&row[..200], &row[202..VIDEO.x as usize], &row[VIDEO.right() as usize..]].concat()
            };
            let wrong = (0..last + CONTENT).filter(|y| row(result, HEADER + y) != row(&self.page, *y)).count();
            assert_eq!(wrong, 0);
        }
    }

    #[test]
    fn holding_to_scroll_makes_the_page() {
        let mut browser = Browser::new();
        let positions: Vec<i32> = (0..160).map(|i| i * 12).collect();
        let (result, count) = browser.stitch(&positions);
        assert!(count > 130, "{count}");
        browser.assert_is_the_page(&result, 159 * 12);
    }

    #[test]
    fn a_dark_page_is_put_together_too() {
        let mut browser = Browser { page: page(2500, 0xFF18_181B, 0xFFDC_DCDC), noise: Random(7) };
        let positions: Vec<i32> = (0..100).map(|i| i * 14).collect();
        let (result, _) = browser.stitch(&positions);
        browser.assert_is_the_page(&result, 99 * 14);
    }

    #[test]
    fn scrolling_by_hand_in_uneven_steps_makes_the_page() {
        let mut browser = Browser::new();
        let mut positions = vec![0];
        for step in [37, 90, 5, 110, 60, 1, 80, 64, 23].iter().cycle().take(60) {
            positions.push(positions[positions.len() - 1] + step);
        }
        let (result, _) = browser.stitch(&positions);
        browser.assert_is_the_page(&result, positions[60]);
    }

    #[test]
    fn rows_that_are_drawn_late_are_repaired_by_the_next_picture() {
        for (step, late) in [(14, 20), (30, 26), (50, 60)] {
            let mut browser = Browser::new();
            let mut stitcher = Stitcher::new(browser.frame(0, false));
            for n in 1..=60 {
                let mut frame = browser.frame(n * step, false);
                if n % 4 == 2 {
                    // The program moved its page twice since the last picture, and the bottom is still that of in between.
                    copy(&browser.page, Rect::new(0, n * step - step / 2 + CONTENT - late, WIDTH, late), &mut frame, 0, VIEW - FOOTER - late);
                }
                stitcher.add(frame);
            }
            let result = stitcher.finish();
            assert_eq!(result.height, HEADER + 60 * step + CONTENT + FOOTER);
            // A smooth picture that is a few rows off looks the same, and stays.
            let is_seen = |(a, b): (&u32, &u32)| [0, 8, 16].iter().any(|to| channel(*a, *to).abs_diff(channel(*b, *to)) > 16);
            let line = |image: &Image, y: i32| rows(image, y, y + 1)[..VIDEO.x as usize].to_vec();
            let wrong = |y: &i32| line(&result, HEADER + y).iter().zip(&line(&browser.page, *y)).any(is_seen);
            // Without the repair whole lines of letters are there twice. The end of a picture can keep a few rows.
            let left = (0..60 * step + CONTENT).filter(wrong).count();
            assert!(left <= 6, "{step}: {left}");
        }
    }

    #[test]
    fn a_button_that_stays_at_the_bottom_changes_nothing() {
        let mut browser = Browser::new();
        // In the columns of the video, which are not compared.
        let mut stitcher = Stitcher::new(browser.frame(0, false));
        for n in 1..=60 {
            let mut frame = browser.frame(n * 14, false);
            paint(&mut frame, Rect::new(VIDEO.x + 40, VIEW - FOOTER - 60, 60, 44), 0xFF00_80FF);
            stitcher.add(frame);
        }
        browser.assert_is_the_page(&stitcher.finish(), 60 * 14);
    }

    #[test]
    fn pictures_where_nothing_moved_add_nothing() {
        let mut browser = Browser::new();
        let mut stitcher = Stitcher::new(browser.frame(0, true));
        assert_eq!(stitcher.add(browser.frame(0, false)), Added::NoChange);
        assert_eq!(stitcher.add(browser.frame(0, true)), Added::NoChange);
        assert_eq!((stitcher.height(), stitcher.count()), (VIEW, 0));
        assert_eq!(stitcher.finish().height, VIEW);
    }

    #[test]
    fn scrolling_too_far_is_refused_instead_of_guessed() {
        let mut browser = Browser::new();
        let mut stitcher = Stitcher::new(browser.frame(0, false));
        assert_eq!(stitcher.add(browser.frame(100, false)), Added::Yes);
        let height = stitcher.height();
        assert_eq!(stitcher.add(browser.frame(900, false)), Added::NoMatch); // more than a whole screen
        assert_eq!(stitcher.height(), height);
        assert_eq!(stitcher.add(browser.frame(250, false)), Added::Yes); // back within reach
        assert_eq!(stitcher.add(blank(10, 10, 0).unwrap()), Added::NoMatch);
    }

    #[test]
    fn a_page_ends_at_the_limit() {
        let mut browser = Browser::new();
        let mut stitcher = Stitcher::new(browser.frame(0, false));
        stitcher.most_height = 600;
        assert_eq!(stitcher.add(browser.frame(100, false)), Added::Yes);
        assert_eq!(stitcher.add(browser.frame(200, false)), Added::Full);
        assert_eq!(stitcher.add(browser.frame(300, false)), Added::Full);
        assert_eq!((stitcher.height(), stitcher.count()), (600, 2));
        assert_eq!(stitcher.finish().height, 600);
    }

    #[test]
    fn a_wide_page_may_not_get_as_tall_as_a_narrow_one() {
        assert_eq!(most_height(400, 600), LONGEST_PAGE); // also with the smaller limit of 32-bit Windows
        assert!(most_height(7680, 1000) < LONGEST_PAGE);
        // Never less than what is on the screen already.
        assert_eq!(most_height(200_000, 4000), 4000);
    }
}
