//! The sim's only source of randomness: SplitMix64, seeded, with its whole state in one integer.
//!
//! A system draws from its own stream, made from the game's seed, a tag and keys, as in
//! `Rng::stream(seed, "battle", &[battle, day])`. Nothing is stored in the state, and streams are independent: a
//! new roll in one system never shifts another's results.

use crate::hash;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// A generator for one purpose: the game's seed, a tag naming the purpose, and keys telling its uses apart.
    pub fn stream(seed: u64, tag: &str, keys: &[u64]) -> Self {
        let mut state = hash::mix(seed ^ hash::fnv1a(tag.as_bytes()));
        for &key in keys {
            state = hash::mix(state ^ key);
        }
        Self::new(state)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        hash::mix(self.state)
    }

    /// A uniform integer in `0..n` (Lemire's multiply-shift; the bias is below 2^-32 for any `n` we use).
    pub fn below(&mut self, n: u32) -> u32 {
        assert!(n > 0, "below(0)");
        (((self.next_u64() >> 32) * n as u64) >> 32) as u32
    }

    /// A uniform integer in `lo..=hi`.
    pub fn between(&mut self, lo: i64, hi: i64) -> i64 {
        assert!(lo <= hi, "between({lo}, {hi})");
        let span = (hi - lo) as u64 + 1;
        lo + ((self.next_u64() as u128 * span as u128) >> 64) as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_numbers() {
        let mut a = Rng::new(1483);
        let mut b = Rng::new(1483);
        assert!((0..100).all(|_| a.next_u64() == b.next_u64()));
        assert_ne!(Rng::new(1).next_u64(), Rng::new(2).next_u64());
    }

    #[test]
    fn below_and_between_stay_in_range_and_reach_both_ends() {
        let mut r = Rng::new(7);
        let rolls: Vec<u32> = (0..10_000).map(|_| r.below(10)).collect();
        assert!(rolls.iter().all(|&x| x < 10));
        assert!(rolls.contains(&0) && rolls.contains(&9));
        let rolls: Vec<i64> = (0..10_000).map(|_| r.between(-3, 3)).collect();
        assert!(rolls.iter().all(|&x| (-3..=3).contains(&x)));
        assert!(rolls.contains(&-3) && rolls.contains(&3));
    }

    #[test]
    fn streams_differ_by_tag_and_keys_and_repeat_exactly() {
        let first = |tag: &str, keys: &[u64]| Rng::stream(1483, tag, keys).next_u64();
        assert_eq!(first("battle", &[4, 31]), first("battle", &[4, 31]));
        assert_ne!(first("battle", &[4, 31]), first("battle", &[4, 32]));
        assert_ne!(first("battle", &[4, 31]), first("siege", &[4, 31]));
        assert_ne!(first("battle", &[4]), Rng::stream(1484, "battle", &[4]).next_u64());
    }
}
