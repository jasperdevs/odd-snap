//! The random numbers of .NET for a given start: the noise in the sounds stays the same as in the C# app.

const TOP: i32 = i32::MAX;

pub struct Random {
    seeds: [i32; 56],
    at: usize,
    other: usize,
}

impl Random {
    pub fn new(start: i32) -> Self {
        let mut seeds = [0i32; 56];
        let mut last = 161_803_398 - start.saturating_abs();
        seeds[55] = last;
        let mut next = 1;
        for i in 1..55 {
            let place = 21 * i % 55;
            seeds[place] = next;
            next = last - next;
            if next < 0 {
                next += TOP;
            }
            last = seeds[place];
        }
        for _ in 1..5 {
            for i in 1..56 {
                let mut n = i + 30;
                if n >= 55 {
                    n -= 55;
                }
                seeds[i] = seeds[i].wrapping_sub(seeds[1 + n]);
                if seeds[i] < 0 {
                    seeds[i] += TOP;
                }
            }
        }
        Self { seeds, at: 0, other: 21 }
    }

    /// From 0 to just under 1.
    pub fn next(&mut self) -> f64 {
        let step = |i: usize| if i >= 55 { 1 } else { i + 1 };
        self.at = step(self.at);
        self.other = step(self.other);
        let mut number = self.seeds[self.at].wrapping_sub(self.seeds[self.other]);
        if number == TOP {
            number -= 1;
        }
        if number < 0 {
            number += TOP;
        }
        self.seeds[self.at] = number;
        f64::from(number) * (1.0 / f64::from(TOP))
    }

    /// From -1 to just under 1.
    pub fn either_side(&mut self) -> f64 {
        self.next() * 2.0 - 1.0
    }
}
