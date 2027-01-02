//! Writes and reads PNG with all of the processor. The picture is packed in strips that need nothing of each other, one
//! after another in the same file. Every program can read that. A small part of our own says how high the strips are, so
//! OddSnap can also read them at the same time.

use crate::at_once;
use crate::image::Image;
use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};

/// Bytes in a strip before it is packed. Smaller ones find less that repeats.
const STRIP: usize = 1 << 20;
/// How high a strip is. Programs that do not know it skip it, and do not keep it when they change the pixels.
const STRIPS: png::chunk::ChunkType = png::chunk::ChunkType(*b"osSP");
const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Effort {
    Fast,
    /// Takes longer for a smaller file.
    Tight,
}

/// `writer` has written everything that goes before the pixels. They are red, green and blue, and alpha unless the
/// picture `is_whole`.
pub fn write_pixels<W: std::io::Write>(writer: &mut png::Writer<W>, image: &Image, is_whole: bool, effort: Effort) -> Option<()> {
    let (width, size) = (image.width as usize, if is_whole { 3 } else { 4 });
    let rows = rows_in_strip(width, size);
    let strips: Vec<&[u32]> = image.pixels.chunks(rows * width).collect();
    let threads = at_once::threads_for(image.pixels.len());
    let packed = at_once::each(strips.len(), threads, |i| pack(strips[i], width, size, effort, i + 1 == strips.len()));
    writer.write_chunk(STRIPS, &(rows as u32).to_be_bytes()).ok()?;
    let mut check = 1;
    for (i, strip) in packed.into_iter().enumerate() {
        let (mut data, own, length) = strip?;
        check = join_checks(check, own, length);
        if i == 0 {
            data.splice(..0, [0x78, 0x01]);
        }
        if i + 1 == strips.len() {
            data.extend(u32::to_be_bytes(check));
        }
        writer.write_chunk(png::chunk::IDAT, &data).ok()?;
    }
    Some(())
}

fn rows_in_strip(width: usize, size: usize) -> usize {
    (STRIP / (width * size)).max(1)
}

/// The packed strip, its checksum, and how long it was.
fn pack(pixels: &[u32], width: usize, size: usize, effort: Effort, is_last: bool) -> Option<(Vec<u8>, u32, usize)> {
    let stride = width * size;
    let mut raw = Vec::with_capacity(pixels.len() / width * (stride + 1));
    let (mut row, mut above) = (vec![0u8; stride], vec![0u8; stride]);
    let mut filtered: [Vec<u8>; 5] = std::array::from_fn(|_| vec![0u8; stride]);
    for (y, line) in pixels.chunks_exact(width).enumerate() {
        take_apart(line, size, &mut row);
        // The first row of a strip must not need the one above.
        let kinds: &[u8] = match effort {
            _ if y == 0 => &[1, 0],
            Effort::Fast => &[2, 1],
            Effort::Tight => &[2, 1, 3, 4, 0],
        };
        let mut best = (u64::MAX, kinds[0]);
        for kind in kinds {
            let to = &mut filtered[*kind as usize];
            filter(*kind, size, &row, &above, to);
            let mut score = distance(to);
            // These have to be clearly better: what they make of letters and windows repeats less often.
            if ![1, 2].contains(kind) {
                score += score / 8;
            }
            if score < best.0 {
                best = (score, *kind);
            }
            // Nothing can be better than a row like the one above.
            if score == 0 {
                break;
            }
        }
        raw.push(best.1);
        raw.extend_from_slice(&filtered[best.1 as usize]);
        std::mem::swap(&mut row, &mut above);
    }

    let level = Compression::new(if effort == Effort::Fast { 2 } else { 6 });
    let mut packer = Compress::new(level, false);
    let mut packed = Vec::with_capacity(raw.len() / 4 + 1024);
    let (flush, end) = if is_last { (FlushCompress::Finish, Status::StreamEnd) } else { (FlushCompress::Full, Status::Ok) };
    loop {
        let before = packer.total_in() as usize;
        let status = packer.compress_vec(&raw[before..], &mut packed, flush).ok()?;
        // With room left there is nothing more to come.
        if packer.total_in() as usize == raw.len() && status == end && packed.len() < packed.capacity() {
            break;
        }
        packed.reserve(packed.capacity().max(1024));
    }
    Some((packed, checksum(&raw), raw.len()))
}

fn take_apart(line: &[u32], size: usize, to: &mut [u8]) {
    if size == 3 {
        for (to, p) in to.chunks_exact_mut(3).zip(line) {
            to.copy_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8]);
        }
    } else {
        for (to, p) in to.chunks_exact_mut(4).zip(line) {
            to.copy_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8, (p >> 24) as u8]);
        }
    }
}

fn filter(kind: u8, size: usize, row: &[u8], above: &[u8], to: &mut [u8]) {
    let count = row.len();
    let left = &row[..count - size];
    match kind {
        0 => to.copy_from_slice(row),
        1 => {
            to[..size].copy_from_slice(&row[..size]);
            to[size..].iter_mut().zip(&row[size..]).zip(left).for_each(|((to, v), left)| *to = v.wrapping_sub(*left));
        }
        2 => to.iter_mut().zip(row).zip(above).for_each(|((to, v), above)| *to = v.wrapping_sub(*above)),
        3 => {
            to.iter_mut().zip(row).zip(above).take(size).for_each(|((to, v), above)| *to = v.wrapping_sub(above / 2));
            let beside = left.iter().zip(&above[size..]);
            to[size..].iter_mut().zip(&row[size..]).zip(beside).for_each(|((to, v), (left, above))| *to = v.wrapping_sub(middle(*left, *above)));
        }
        _ => {
            to.iter_mut().zip(row).zip(above).take(size).for_each(|((to, v), above)| *to = v.wrapping_sub(*above));
            let beside = left.iter().zip(above[size..].iter().zip(above));
            to[size..].iter_mut().zip(&row[size..]).zip(beside).for_each(|((to, v), (left, (above, corner)))| *to = v.wrapping_sub(closest(*left, *above, *corner)));
        }
    }
}

fn middle(a: u8, b: u8) -> u8 {
    ((u16::from(a) + u16::from(b)) / 2) as u8
}

/// The one of the three that the filter "Paeth" takes.
fn closest(left: u8, above: u8, corner: u8) -> u8 {
    let (a, b, c) = (i16::from(left), i16::from(above), i16::from(corner));
    let (to_left, to_above, to_corner) = ((b - c).abs(), (a - c).abs(), (a + b - 2 * c).abs());
    if to_left <= to_above && to_left <= to_corner {
        left
    } else if to_above <= to_corner {
        above
    } else {
        corner
    }
}

/// How far from zero everything is. Less is easier to pack.
fn distance(row: &[u8]) -> u64 {
    row.chunks(128).map(|part| u64::from(part.iter().map(|v| u16::from((*v as i8).unsigned_abs())).sum::<u16>())).sum()
}

const ADLER: u32 = 65_521;

/// Adler-32, from the beginning.
fn checksum(bytes: &[u8]) -> u32 {
    const WIDE: usize = 16;
    let (mut a, mut b) = (1u32, 0u32);
    // After so many the sums have to be made smaller again.
    for part in bytes.chunks(WIDE * 340) {
        let blocks = part.chunks_exact(WIDE);
        let rest = blocks.remainder();
        let count = (part.len() - rest.len()) as u32;
        // Each column for itself, which the processor can do at once.
        let (mut sums, mut all) = ([0u32; WIDE], [0u32; WIDE]);
        for block in blocks {
            for i in 0..WIDE {
                all[i] += sums[i];
                sums[i] += u32::from(block[i]);
            }
        }
        b += a * count;
        b += WIDE as u32 * (all.iter().sum::<u32>() % ADLER);
        b += (0..WIDE).map(|i| sums[i] * (WIDE - i) as u32).sum::<u32>() % ADLER;
        a += sums.iter().sum::<u32>();
        for byte in rest {
            a += u32::from(*byte);
            b += a;
        }
        (a, b) = (a % ADLER, b % ADLER);
    }
    b << 16 | a
}

/// The checksum of one part followed by another that is so long.
fn join_checks(first: u32, second: u32, length: usize) -> u32 {
    let (a1, b1, a2, b2) = (first & 0xFFFF, first >> 16, second & 0xFFFF, second >> 16);
    let length = (length % ADLER as usize) as u64;
    let a = (a1 + a2 + ADLER - 1) % ADLER;
    let b = (u64::from(b1) + u64::from(b2) + length * u64::from(a1 + ADLER - 1)) % u64::from(ADLER);
    (b as u32) << 16 | a
}

/// A PNG of OddSnap, with its strips at once. None for any other, and for one that is damaged: what can be read of
/// those is up to others.
pub fn read(file: &[u8]) -> Option<Image> {
    let mut rest = file.strip_prefix(SIGNATURE)?;
    let mut next = || -> Option<([u8; 4], &[u8])> {
        let (head, after) = rest.split_at_checked(8)?;
        let length = u32::from_be_bytes(head[..4].try_into().ok()?) as usize;
        let data = after.get(..length)?;
        rest = after.get(length.checked_add(4)?..)?;
        Some((head[4..].try_into().ok()?, data))
    };
    let (kind, head) = next()?;
    let number = |at: usize| head.get(at..at + 4).map(|n| u32::from_be_bytes([n[0], n[1], n[2], n[3]]));
    let (width, height) = (number(0)? as usize, number(4)? as usize);
    let size = match head.get(8..)? {
        [8, 2, 0, 0, 0] => 3,
        [8, 6, 0, 0, 0] => 4,
        _ => return None,
    };
    // As much as others read at most.
    if &kind != b"IHDR" || width == 0 || height == 0 || width.checked_mul(height)? > (2 << 30) / 4 {
        return None;
    }
    let (mut rows, mut strips) = (0, Vec::new());
    loop {
        match next()? {
            (kind, data) if kind == STRIPS.0 && strips.is_empty() => rows = u32::from_be_bytes(data.try_into().ok()?) as usize,
            (kind, data) if kind == *b"IDAT" && rows > 0 => strips.push(data),
            (kind, _) if kind == *b"IEND" => break,
            // What we write does not have any other colors.
            (kind, _) if [*b"IDAT", *b"PLTE", *b"tRNS", *b"acTL"].contains(&kind) => return None,
            _ => {}
        }
    }
    // A damaged file can say any number, which would need more memory than there is.
    if rows != rows_in_strip(width, size) || strips.len() != height.div_ceil(rows) {
        return None;
    }
    let last = strips.len() - 1;
    strips[0] = strips[0].get(2..)?;
    let (data, check) = strips[last].split_at_checked(strips[last].len().checked_sub(4)?)?;
    strips[last] = data;

    let mut pixels = Vec::new();
    pixels.try_reserve_exact(width * height).ok()?;
    pixels.resize(width * height, 0);
    let parts: Vec<_> = pixels.chunks_mut(rows * width).map(std::sync::Mutex::new).collect();
    let checks = at_once::each(strips.len(), at_once::threads_for(width * height), |i| {
        let mut to = parts[i].lock().ok()?;
        unpack(strips[i], width, size, i == last, &mut to)
    });
    let mut all = 1;
    for one in checks {
        let (own, length) = one?;
        all = join_checks(all, own, length);
    }
    drop(parts);
    (all.to_be_bytes() == check).then_some(Image { pixels, width: width as i32, height: height as i32 })
}

fn unpack(data: &[u8], width: usize, size: usize, is_last: bool, to: &mut [u32]) -> Option<(u32, usize)> {
    let stride = width * size + 1;
    let length = to.len() / width * stride;
    // A little more room, to see when there is too much.
    let mut raw = Vec::new();
    raw.try_reserve_exact(length + 16).ok()?;
    let mut unpacker = Decompress::new(false);
    let status = unpacker.decompress_vec(data, &mut raw, if is_last { FlushDecompress::Finish } else { FlushDecompress::Sync }).ok()?;
    let is_over = if is_last { status == Status::StreamEnd } else { status == Status::Ok };
    if !is_over || raw.len() != length || unpacker.total_in() != data.len() as u64 {
        return None;
    }
    let check = checksum(&raw);
    let none = vec![0u8; stride];
    let mut above: &[u8] = &none[1..];
    for (y, (line, pixels)) in raw.chunks_exact_mut(stride).zip(to.chunks_exact_mut(width)).enumerate() {
        let (kind, row) = line.split_first_mut()?;
        if y == 0 && *kind > 1 {
            return None;
        }
        unfilter(*kind, size, row, above)?;
        if size == 3 {
            pixels.iter_mut().zip(row.chunks_exact(3)).for_each(|(to, p)| *to = 0xFF00_0000 | u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2]));
        } else {
            pixels.iter_mut().zip(row.chunks_exact(4)).for_each(|(to, p)| *to = u32::from_be_bytes([p[3], p[0], p[1], p[2]]));
        }
        above = row;
    }
    Some((check, length))
}

fn unfilter(kind: u8, size: usize, row: &mut [u8], above: &[u8]) -> Option<()> {
    match kind {
        0 => {}
        2 => row.iter_mut().zip(above).for_each(|(v, above)| *v = v.wrapping_add(*above)),
        1 if size == 3 => add_left::<3>(row),
        1 => add_left::<4>(row),
        3 | 4 => {
            for i in 0..row.len() {
                let (left, corner) = if i < size { (0, 0) } else { (row[i - size], above[i - size]) };
                let guess = if kind == 3 { middle(left, above[i]) } else { closest(left, above[i], corner) };
                row[i] = row[i].wrapping_add(guess);
            }
        }
        _ => return None,
    }
    Some(())
}

fn add_left<const N: usize>(row: &mut [u8]) {
    let mut left = [0u8; N];
    for pixel in row.chunks_exact_mut(N) {
        for (left, v) in left.iter_mut().zip(&*pixel) {
            *left = left.wrapping_add(*v);
        }
        pixel.copy_from_slice(&left);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: i32, height: i32, alpha: bool) -> Image {
        let pixel = |i: i32| {
            let (x, y) = (i % width, i / width);
            let color = if y / 40 % 3 == 0 { i.wrapping_mul(7919) } else { x / 9 * 77 + (y / 5) * 65_539 };
            color as u32 & 0xFF_FFFF | if alpha && x % 50 < 20 { (y as u32 % 256) << 24 } else { 0xFF00_0000 }
        };
        Image { pixels: (0..width * height).map(pixel).collect(), width, height }
    }

    fn others(file: &[u8]) -> Vec<u8> {
        let mut reader = png::Decoder::new(std::io::Cursor::new(file)).read_info().unwrap();
        let mut bytes = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut bytes).unwrap();
        reader.finish().unwrap();
        bytes
    }

    #[test]
    fn everyone_reads_the_same() {
        for (width, height) in [(1, 1), (3, 900), (1200, 700), (40_000, 30), (400_000, 2)] {
            for alpha in [false, true] {
                let image = picture(width, height, alpha);
                for file in [image.png().unwrap(), image.tight_png().unwrap()] {
                    assert!(read(&file).unwrap() == image, "{width} {height} {alpha}");
                    let whole = image.pixels.iter().all(|p| p >> 24 == 255);
                    let bytes: Vec<u8> = image.pixels.iter().flat_map(|p| { let [b, g, r, a] = p.to_le_bytes(); [r, g, b, a].into_iter().take(if whole { 3 } else { 4 }) }).collect();
                    assert!(others(&file) == bytes, "{width} {height} {alpha}");
                }
            }
        }
    }

    #[test]
    fn every_filter_can_be_undone() {
        let mut number = 5u32;
        let mut noise = |count: usize| -> Vec<u8> { (0..count).map(|_| { number = number.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (number >> 24) as u8 }).collect() };
        for size in [3, 4] {
            let (row, above) = (noise(size * 50), noise(size * 50));
            for kind in 0..5 {
                let mut to = vec![0; row.len()];
                filter(kind, size, &row, &above, &mut to);
                unfilter(kind, size, &mut to, &above).unwrap();
                assert_eq!(to, row, "{kind} {size}");
            }
        }
        assert!(unfilter(5, 3, &mut [0; 6], &[0; 6]).is_none());
    }

    #[test]
    fn the_checksum_is_right_in_parts_too() {
        let plain = |bytes: &[u8]| {
            let (a, b) = bytes.iter().fold((1u32, 0u32), |(a, b), v| { let a = (a + u32::from(*v)) % ADLER; (a, (a + b) % ADLER) });
            b << 16 | a
        };
        for bytes in [vec![255; 100_003], (0..70_000u32).map(|i| (i.wrapping_mul(i) >> 3) as u8).collect(), vec![7], vec![]] {
            assert_eq!(checksum(&bytes), plain(&bytes));
            for at in [0, bytes.len() / 3, bytes.len()] {
                let (one, two) = bytes.split_at(at);
                assert_eq!(join_checks(checksum(one), checksum(two), two.len()), plain(&bytes));
            }
        }
    }

    #[test]
    fn strips_of_another_height_are_left_to_others() {
        let mut file = Vec::new();
        let picture = picture(90, 60, true);
        let mut encoder = png::Encoder::new(&mut file, 90, 60);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        write_pixels(&mut writer, &picture, false, Effort::Fast).unwrap();
        writer.finish().unwrap();
        assert!(read(&file).is_some());
        let at = file.windows(4).position(|name| name == STRIPS.0).unwrap() + 4;
        for rows in [0, 59, 61, 0x0100_0000, 0x8000_0000, u32::MAX] {
            file[at..at + 4].copy_from_slice(&rows.to_be_bytes());
            assert!(read(&file).is_none(), "{rows}");
        }
    }

    #[test]
    fn a_damaged_or_foreign_file_is_left_to_others() {
        let file = picture(700, 1100, false).png().unwrap();
        for at in (0..file.len()).step_by(file.len() / 300) {
            let mut broken = file.clone();
            broken[at] ^= 0x41;
            // What is beside the pixels can be wrong without changing them.
            if let Some(read) = read(&broken) {
                assert!((read.width, read.height) != (700, 1100) || read == picture(700, 1100, false), "{at}");
            }
            assert!(read(&file[..at]).is_none());
        }
        let mut foreign = Vec::new();
        let mut encoder = png::Encoder::new(&mut foreign, 2, 1);
        encoder.set_color(png::ColorType::Rgb);
        encoder.write_header().unwrap().write_image_data(&[1; 6]).unwrap();
        assert!(read(&foreign).is_none());
    }
}
