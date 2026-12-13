//! Deterministic pseudo-random numbers.
//!
//! `sim-core` is deliberately free of `rand` so a seed always reproduces the
//! exact same world and match results on every platform. SplitMix64 is tiny,
//! fast, and good enough for game-shaped randomness.

/// Small deterministic PRNG (SplitMix64).
#[derive(Debug, Clone)]
pub(crate) struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub(crate) fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Inclusive range. `max` must be greater than or equal to `min`.
    fn span(&mut self, min: u64, max: u64) -> u64 {
        debug_assert!(min <= max);
        let width = max - min + 1;
        min + (self.next_u64() % width)
    }

    /// Inclusive range. `max` must be greater than or equal to `min`.
    pub(crate) fn range_inclusive(&mut self, min: u32, max: u32) -> u32 {
        self.span(u64::from(min), u64::from(max)) as u32
    }

    pub(crate) fn range_u32(&mut self, min: u32, max: u32) -> u32 {
        self.range_inclusive(min, max)
    }

    pub(crate) fn range_u16(&mut self, min: u16, max: u16) -> u16 {
        self.span(u64::from(min), u64::from(max)) as u16
    }

    pub(crate) fn range_u8(&mut self, min: u8, max: u8) -> u8 {
        self.span(u64::from(min), u64::from(max)) as u8
    }

    pub(crate) fn range_usize(&mut self, min: usize, max: usize) -> usize {
        self.span(min as u64, max as u64) as usize
    }

    pub(crate) fn range_i32(&mut self, min: i32, max: i32) -> i32 {
        debug_assert!(min <= max);
        let width = (i64::from(max) - i64::from(min) + 1) as u64;
        (i64::from(min) + (self.next_u64() % width) as i64) as i32
    }

    /// True roughly `percent` times out of 100.
    pub(crate) fn chance(&mut self, percent: u32) -> bool {
        self.range_inclusive(0, 99) < percent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_is_repeatable() {
        let mut first = SplitMix64::new(42);
        let mut second = SplitMix64::new(42);
        for _ in 0..100 {
            assert_eq!(first.next_u64(), second.next_u64());
        }
    }

    #[test]
    fn ranges_stay_in_bounds() {
        let mut rng = SplitMix64::new(7);
        for _ in 0..1_000 {
            assert!((1..=20).contains(&rng.range_u8(1, 20)));
            assert!((0..=5).contains(&rng.range_i32(0, 5)));
            assert!(rng.range_usize(4, 8) <= 8);
        }
    }
}
