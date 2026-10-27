//! The sim's only source of randomness: SplitMix64, seeded, with its whole state in one integer.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A uniform integer in `0..n` (Lemire's multiply-shift; the bias is below 2^-32 for any `n` we use).
    pub fn below(&mut self, n: u32) -> u32 {
        assert!(n > 0, "below(0)");
        (((self.next_u64() >> 32) * n as u64) >> 32) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_numbers() {
        let a: Vec<u64> = std::iter::repeat_with({
            let mut r = Rng::new(1483);
            move || r.next_u64()
        })
        .take(100)
        .collect();
        let mut r = Rng::new(1483);
        assert!(a.iter().all(|&x| x == r.next_u64()));
        assert_ne!(Rng::new(1).next_u64(), Rng::new(2).next_u64());
    }

    #[test]
    fn below_stays_in_range_and_reaches_both_ends() {
        let mut r = Rng::new(7);
        let rolls: Vec<u32> = (0..10_000).map(|_| r.below(10)).collect();
        assert!(rolls.iter().all(|&x| x < 10));
        assert!(rolls.contains(&0) && rolls.contains(&9));
    }
}
