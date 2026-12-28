//! The same numbers as `new Random(seed)` in .NET. A saved seed stands for a certain wobble.

pub struct Random {
    seeds: [i32; 56],
    next: usize,
    other: usize,
}

impl Random {
    pub fn new(seed: i32) -> Self {
        let mut seeds = [0i32; 56];
        let mut last = 161_803_398i32.wrapping_sub(seed.checked_abs().unwrap_or(i32::MAX));
        seeds[55] = last;
        let (mut value, mut at) = (1i32, 0);
        for _ in 1..55 {
            at = (at + 21) % 55;
            seeds[at] = value;
            value = last.wrapping_sub(value);
            if value < 0 {
                value += i32::MAX;
            }
            last = seeds[at];
        }
        for _ in 1..5 {
            for i in 1..56 {
                let n = (i + 30) % 55;
                seeds[i] = seeds[i].wrapping_sub(seeds[1 + n]);
                if seeds[i] < 0 {
                    seeds[i] = seeds[i].wrapping_add(i32::MAX);
                }
            }
        }
        Self { seeds, next: 0, other: 21 }
    }

    /// From 0 to the largest number, without that one.
    pub fn next(&mut self) -> i32 {
        self.next = if self.next >= 55 { 1 } else { self.next + 1 };
        self.other = if self.other >= 55 { 1 } else { self.other + 1 };
        let mut value = self.seeds[self.next].wrapping_sub(self.seeds[self.other]);
        if value == i32::MAX {
            value -= 1;
        }
        if value < 0 {
            value += i32::MAX;
        }
        self.seeds[self.next] = value;
        value
    }

    /// From 0 up to 1.
    pub fn part(&mut self) -> f64 {
        f64::from(self.next()) * (1.0 / f64::from(i32::MAX))
    }

    /// Up to `most` to either side of 0.
    pub fn around(&mut self, most: f32) -> f32 {
        (self.part() as f32 * 2.0 - 1.0) * most
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_the_numbers_of_dotnet() {
        let first = |seed: i32, count: usize| {
            let mut random = Random::new(seed);
            (0..count).map(|_| random.part()).collect::<Vec<_>>()
        };
        // Printed by .NET 10.
        assert_eq!(first(7, 5), [0.38322046929189024, 0.8712556827213874, 0.6609386227377405, 0.052261705534654534, 0.36643333237917786]);
        assert_eq!(first(-12345, 4), [0.06674693481379511, 0.07015950887937075, 0.7747651351498278, 0.5111392687592372]);
        assert_eq!(first(i32::MIN, 3), [0.7262432699679598, 0.8173253595909687, 0.7680226921886312]);
        assert_eq!(first(7, 201)[200], 0.32338156473049035);
    }
}
