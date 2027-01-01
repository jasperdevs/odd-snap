//! Cuts the ends off a GIF without making its pictures again: they are copied as they are. Only the first one becomes a
//! whole picture, of all that was drawn until then.

use super::packed::unpack;
use super::picture::{Painter, DELAY_AT};
use super::END;
use crate::{Result, Size};
use oddsnap_core::geometry::Rect;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Duration;

/// Everything of one picture. Places are those in the file.
struct Part {
    from: usize,
    to: usize,
    /// Hundredths of a second, and where they are written.
    delay: u32,
    delay_at: Option<usize>,
    disposal: u8,
    transparent: Option<u8>,
    place: Rect,
    /// From where to where, three bytes each.
    colors: (usize, usize),
    is_mixed: bool,
    data: usize,
}

impl Part {
    /// Nothing of an older one can be seen.
    fn covers(&self, size: Size) -> bool {
        self.transparent.is_none() && (self.place.x, self.place.y, self.place.w, self.place.h) == (0, 0, size.w, size.h)
    }
}

/// Steps over blocks. None when the file ends in the middle of them.
fn after_blocks(file: &[u8], mut at: usize) -> Option<usize> {
    loop {
        let length = usize::from(*file.get(at)?);
        at += length + 1;
        if length == 0 {
            return Some(at);
        }
    }
}

fn number(file: &[u8], at: usize) -> Option<i32> {
    Some(i32::from(u16::from_le_bytes([*file.get(at)?, *file.get(at + 1)?])))
}

/// None for what is not a complete GIF.
fn parts(file: &[u8]) -> Option<(Size, Vec<Part>)> {
    let size = Size::new(number(file, 6)?, number(file, 8)?);
    if !file.starts_with(b"GIF8") || size.is_empty() {
        return None;
    }
    let table = |flags: u8, at: usize| if flags & 0x80 == 0 { (at, at) } else { (at, at + (6 << (flags & 7))) };
    let all = table(*file.get(10)?, 13);
    let (mut at, mut parts) = (all.1, Vec::<Part>::new());
    let mut from = None;
    let (mut delay, mut delay_at, mut flags, mut index) = (0, None, 0, 0);
    loop {
        match *file.get(at)? {
            END => return Some((size, parts)),
            0x21 => {
                if *file.get(at + 1)? == 0xF9 {
                    from = Some(at);
                    flags = *file.get(at + 3)?;
                    (delay, delay_at) = (number(file, at + 4)? as u32, Some(at + DELAY_AT));
                    index = *file.get(at + 6)?;
                }
                at = after_blocks(file, at + 2)?;
            }
            0x2C => {
                let [x, y, w, h] = [1, 3, 5, 7].map(|i| number(file, at + i));
                let look = *file.get(at + 9)?;
                let own = table(look, at + 10);
                let to = after_blocks(file, own.1 + 1)?;
                parts.push(Part {
                    from: from.take().unwrap_or(at),
                    to,
                    // As FFmpeg and browsers read it.
                    delay: if delay < 2 { 10 } else { delay },
                    delay_at: delay_at.take(),
                    disposal: flags >> 2 & 7,
                    transparent: (flags & 1 == 1).then_some(index),
                    place: Rect::new(x?, y?, w?, h?),
                    colors: if own.0 == own.1 { all } else { own },
                    is_mixed: look & 0x40 != 0,
                    data: own.1,
                });
                (delay, flags, at) = (0, 0, to);
            }
            _ => return None,
        }
    }
}

fn draw(file: &[u8], part: &Part, size: Size, canvas: &mut [u32]) -> Option<()> {
    let place = part.place;
    if part.is_mixed || part.disposal > 1 || place.intersect(Rect::new(0, 0, size.w, size.h)) != place {
        return None;
    }
    let (mut data, mut at) = (Vec::with_capacity(part.to - part.data), part.data + 1);
    while file[at] > 0 {
        let length = usize::from(file[at]);
        data.extend(&file[at + 1..][..length]);
        at += length + 1;
    }
    let indexes = unpack(&data, u32::from(file[part.data]), place.w as usize * place.h as usize)?;
    let colors: Vec<u32> = file.get(part.colors.0..part.colors.1)?.chunks_exact(3).map(|c| u32::from_be_bytes([255, c[0], c[1], c[2]])).collect();
    for (y, row) in (place.y..).zip(indexes.chunks_exact(place.w as usize)) {
        let to = &mut canvas[y as usize * size.w as usize + place.x as usize..];
        for (to, index) in to.iter_mut().zip(row) {
            if part.transparent != Some(*index) {
                *to = *colors.get(usize::from(*index))?;
            }
        }
    }
    Some(())
}

/// The new file, or none for a GIF that has to be made again.
fn cut_file(file: &[u8], start: Duration, length: Duration) -> Option<Vec<u8>> {
    let (size, parts) = parts(file)?;
    let hundredths = |time: Duration| (time.as_secs_f64() * 100.0).round() as u32;
    let (start, end) = (hundredths(start), hundredths(start + length));
    let mut times = Vec::with_capacity(parts.len());
    let mut time = 0;
    for part in &parts {
        times.push((time, time + part.delay));
        time += part.delay;
    }
    let from = times.iter().position(|(_, until)| *until > start)?;
    let to = times.iter().rposition(|(since, _)| *since < end)?.max(from);
    // How long the ones at the ends are still shown.
    let left = |i: usize| (times[i].1.min(end.max(times[i].0 + 2)) - times[i].0.max(start).min(times[i].1 - 2)).clamp(2, 65535) as u16;

    let mut made = file[..parts[0].from].to_vec();
    if from == 0 {
        made.extend(&file[parts[0].from..parts[0].to]);
        set_delay(&mut made, 0, &parts[0], left(0))?;
    } else {
        let mut canvas = vec![0; size.pixels()];
        let whole = parts[..=from].iter().rposition(|part| part.covers(size)).unwrap_or(0);
        for part in &parts[whole..=from] {
            draw(file, part, size, &mut canvas)?;
        }
        // What can be seen through stays like that, which a whole picture can't say.
        if canvas.contains(&0) {
            return None;
        }
        made.extend(Painter::default().paint(&canvas, None, size, left(from)));
    }
    if to > from {
        let begin = made.len();
        made.extend(&file[parts[from].to..parts[to].to]);
        set_delay(&mut made, parts[from].to as i64 - begin as i64, &parts[to], left(to))?;
    }
    made.push(END);
    Some(made)
}

/// `moved` is how much nearer to the start it is now.
fn set_delay(made: &mut [u8], moved: i64, part: &Part, delay: u16) -> Option<()> {
    if u32::from(delay) != part.delay {
        let at = (part.delay_at? as i64 - moved) as usize;
        made.get_mut(at..at + 2)?.copy_from_slice(&delay.to_le_bytes());
    }
    Some(())
}

/// False when this GIF has something that can only be made again, and then there is no file.
pub fn cut(path: &Path, output: &Path, start: Duration, length: Duration) -> Result<bool> {
    let Some(made) = cut_file(&oddsnap_core::patient::read(path)?, start, length) else { return Ok(false) };
    let mut file = BufWriter::new(std::fs::File::create(output)?);
    file.write_all(&made)?;
    file.flush()?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::super::many::Many;
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Memory(Arc<Mutex<Vec<u8>>>);

    impl Write for Memory {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().write(bytes)
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    const SIZE: Size = Size::new(40, 30);

    /// A box that moves over stripes.
    fn scene(number: usize) -> Vec<u32> {
        let w = SIZE.w as usize;
        let color = |i: usize| match (i % w, i / w) {
            (x, y) if x.abs_diff(number * 3) < 4 && y.abs_diff(10) < 5 => 0xFF20_4060 + number as u32,
            (x, _) => 0xFF00_0000 | ((x as u32 / 4) * 0x0A_0B_0C),
        };
        (0..SIZE.pixels()).map(color).collect()
    }

    fn film(count: usize) -> Vec<u8> {
        let memory = Memory::default();
        let mut many = Many::new(SIZE, false, Box::new(memory.clone())).unwrap();
        for i in 0..count {
            let mut pixels = many.buffer(Duration::from_secs(20)).unwrap();
            pixels.copy_from_slice(&scene(i));
            assert!(many.add(pixels, 10, false));
        }
        let places = many.finish();
        assert!(places.failure.is_none() && places.all.len() == count + 1);
        let mut file = memory.0.lock().unwrap().clone();
        assert_eq!(file.len() as u64, places.all[count]);
        file.push(END);
        file
    }

    /// What is seen, and for how long.
    fn play(file: &[u8]) -> Vec<(Vec<u32>, u32)> {
        let (size, parts) = parts(file).unwrap();
        let mut canvas = vec![0; size.pixels()];
        let mut show = |part: &Part| {
            draw(file, part, size, &mut canvas).unwrap();
            (canvas.clone(), part.delay)
        };
        parts.iter().map(&mut show).collect()
    }

    #[test]
    fn every_picture_comes_back_in_its_order() {
        let shown = play(&film(12));
        assert!(shown.iter().enumerate().all(|(i, shown)| *shown == (scene(i), 10)));
    }

    #[test]
    fn a_cut_gif_has_the_same_pictures() {
        let (s, file) = (Duration::from_secs_f64, film(12));
        for (start, length, first, count, delays) in [(0.3, 0.5, 3, 5, (10, 10)), (0.35, 0.5, 3, 6, (5, 5)), (0.0, 0.42, 0, 5, (10, 2)), (1.1, 9.0, 11, 1, (10, 10))] {
            let shown = play(&cut_file(&file, s(start), s(length)).unwrap());
            assert_eq!((shown.len(), shown[0].1, shown[count - 1].1), (count, delays.0, delays.1), "{start}");
            assert!(shown.iter().enumerate().all(|(i, (pixels, _))| *pixels == scene(first + i)));
        }
        assert!(cut_file(&file[..file.len() - 40], s(0.0), s(1.0)).is_none());
        assert!(cut_file(&file, s(5.0), s(1.0)).is_none());
    }
}
