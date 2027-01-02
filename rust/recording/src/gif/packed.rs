//! The LZW of GIF.

const PLACES: usize = 1 << 13;
const LONGEST: u32 = 12;
const LAST: u32 = 1 << LONGEST;
const FREE: u32 = u32::MAX;

/// The pairs that have a code already, each with the code in its last 12 bits.
pub struct Packer {
    known: Vec<u32>,
}

impl Default for Packer {
    fn default() -> Self {
        Self { known: vec![FREE; PLACES] }
    }
}

struct Codes<'a> {
    output: &'a mut Vec<u8>,
    held: u64,
    bits: u32,
    /// Where the length of the block goes that is being written.
    block: usize,
}

impl Codes<'_> {
    #[inline]
    fn put(&mut self, code: u32, size: u32) {
        self.held |= u64::from(code) << self.bits;
        self.bits += size;
        while self.bits >= 8 {
            self.byte();
        }
    }

    #[inline]
    fn byte(&mut self) {
        if self.output.len() - self.block == 256 {
            self.output[self.block] = 255;
            self.block = self.output.len();
            self.output.push(0);
        }
        self.output.push(self.held as u8);
        self.held >>= 8;
        self.bits = self.bits.saturating_sub(8);
    }
}

impl Packer {
    /// Adds the picture with the lengths of its blocks. Every index is less than 2 to the power of `bits`, from 2 to 8.
    pub fn pack(&mut self, indexes: &[u8], bits: u32, output: &mut Vec<u8>) {
        let clear = 1 << bits;
        output.push(bits as u8);
        let block = output.len();
        output.push(0);
        let mut codes = Codes { output, held: 0, bits: 0, block };
        let (mut size, mut next) = (bits + 1, clear + 2);
        self.known.fill(FREE);
        codes.put(clear, size);
        if let Some((first, rest)) = indexes.split_first() {
            let mut current = u32::from(*first);
            'next: for index in rest {
                let pair = current << 8 | u32::from(*index);
                let mut at = (pair.wrapping_mul(0x9E37_79B1) >> 19) as usize;
                loop {
                    let known = self.known[at % PLACES];
                    // First, because the last pair of all looks like a free place.
                    if known == FREE {
                        break;
                    }
                    if known >> LONGEST == pair {
                        current = known & (LAST - 1);
                        continue 'next;
                    }
                    at += 1;
                }
                codes.put(current, size);
                if next < LAST {
                    self.known[at % PLACES] = pair << LONGEST | next;
                    next += 1;
                    if next > 1 << size && size < LONGEST {
                        size += 1;
                    }
                } else {
                    codes.put(clear, size);
                    self.known.fill(FREE);
                    (size, next) = (bits + 1, clear + 2);
                }
                current = u32::from(*index);
            }
            codes.put(current, size);
            // The reader has one more entry by now, which can make its codes longer.
            if next < LAST && next + 1 > 1 << size && size < LONGEST {
                size += 1;
            }
        }
        codes.put(clear + 1, size);
        if codes.bits > 0 {
            codes.byte();
        }
        let (block, end) = (codes.block, codes.output.len());
        output[block] = (end - block - 1) as u8;
        if end - block > 1 {
            output.push(0);
        }
    }
}

/// Undoes `pack`. `data` is that without the lengths of its blocks. None when it is broken. What is missing at the end
/// stays zero, as programs that show GIFs do it.
pub fn unpack(data: &[u8], bits: u32, count: usize) -> Option<Vec<u8>> {
    if !(1..=11).contains(&bits) {
        return None;
    }
    let (clear, mut held, mut have) = (1usize << bits, 0u32, 0);
    // Each entry is an older one and one more index.
    let (mut before, mut last, mut first, mut long) = (vec![0u16; 4096], vec![0u8; 4096], vec![0u8; 4096], vec![1usize; 4096]);
    for i in 0..clear.min(256) {
        (last[i], first[i]) = (i as u8, i as u8);
    }
    let mut all = vec![0u8; count];
    let (mut done, mut size, mut next, mut old) = (0, bits + 1, clear + 2, None::<usize>);
    for byte in data {
        held |= u32::from(*byte) << have;
        have += 8;
        while have >= size {
            let code = (held & ((1 << size) - 1)) as usize;
            held >>= size;
            have -= size;
            if code == clear {
                (size, next, old) = (bits + 1, clear + 2, None);
                continue;
            }
            if code == clear + 1 || done >= count {
                return Some(all);
            }
            if code > next || code == next && old.is_none() {
                return None;
            }
            if let Some(old) = old.filter(|_| next < 4096) {
                before[next] = old as u16;
                first[next] = first[old];
                last[next] = if code == next { first[old] } else { first[code] };
                long[next] = long[old] + 1;
                next += 1;
                if next == 1 << size && size < LONGEST {
                    size += 1;
                }
            }
            if code >= next {
                return None;
            }
            let mut at = code;
            for i in (0..long[code]).rev() {
                if let Some(to) = all.get_mut(done + i) {
                    *to = last[at];
                }
                at = usize::from(before[at]);
            }
            done += long[code];
            old = Some(code);
        }
    }
    Some(all)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Without the lengths of the blocks, and how many bits an index has.
    pub fn joined(packed: &[u8]) -> (Vec<u8>, u32) {
        let (mut data, mut at) = (Vec::new(), 1);
        while packed[at] > 0 {
            let length = usize::from(packed[at]);
            data.extend(&packed[at + 1..][..length]);
            at += length + 1;
        }
        assert_eq!(at + 1, packed.len());
        (data, u32::from(packed[0]))
    }

    #[test]
    fn what_is_packed_can_be_read_again() {
        let mut random = 7u32;
        let mut packer = Packer::default();
        for bits in 2..=8 {
            let mut noise = |_| {
                random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (random >> (32 - bits)) as u8
            };
            for length in (0..600).chain([4094, 4095, 4096, 60_000]) {
                let data: Vec<u8> = (0..length).map(&mut noise).collect();
                let mut packed = Vec::new();
                packer.pack(&data, bits, &mut packed);
                let (codes, read) = joined(&packed);
                assert!(read == bits && unpack(&codes, bits, length).unwrap() == data, "{bits} {length}");
            }
        }
        for index in [3, 255] {
            let flat = vec![index; 9_000_000];
            let mut packed = Vec::new();
            packer.pack(&flat, 8, &mut packed);
            assert!(packed.len() < 10_000 && unpack(&joined(&packed).0, 8, flat.len()).unwrap() == flat);
        }
    }

    #[test]
    fn nonsense_is_not_read() {
        for data in [&[0xFF, 0xFF][..], &[0b0111_0100, 0xFF]] {
            assert_eq!(unpack(data, 2, 10), None);
        }
        assert_eq!(unpack(&[], 8, 2), Some(vec![0, 0]));
        assert_eq!(unpack(&[1], 12, 2), None);
    }
}
