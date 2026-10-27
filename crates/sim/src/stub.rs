//! Step 1's stand-in for a world: who holds each county, the day, and a war that hands counties over in batches.
//!
//! Holders are numbered as the map's table numbers them plus one; 0 is no one (stateless land).

use crate::calendar;
use crate::rng::Rng;

/// Counties that change hands on the first of each month.
pub const MONTHLY_CONQUESTS: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Conquest {
    /// The county's number on the map, from 1.
    pub county: u16,
    pub holder: u16,
}

#[derive(Clone, Debug)]
pub struct World {
    /// Per county, from county 1 at index 0.
    holders: Vec<u16>,
    holder_count: u16,
    day: u32,
    rng: Rng,
}

impl World {
    pub fn new(holders: Vec<u16>, holder_count: u16, seed: u64) -> Self {
        assert!(holder_count > 0, "a world needs a holder to hand counties to");
        Self { holders, holder_count, day: 0, rng: Rng::new(seed) }
    }

    pub fn day(&self) -> u32 {
        self.day
    }

    pub fn holders(&self) -> &[u16] {
        &self.holders
    }

    /// Advances one day. On the first of each month `MONTHLY_CONQUESTS` counties change hands; their conquests are
    /// appended to `out`.
    pub fn tick(&mut self, out: &mut Vec<Conquest>) {
        self.day += 1;
        if calendar::is_first_of_month(self.day) {
            self.conquer(MONTHLY_CONQUESTS, out);
        }
    }

    /// Hands `count` counties (or all of them, if fewer) to random holders, each county at most once.
    pub fn conquer(&mut self, count: usize, out: &mut Vec<Conquest>) {
        let n = self.holders.len();
        // A partial Fisher-Yates shuffle picks distinct counties.
        let mut order: Vec<u16> = (1..=n as u16).collect();
        for i in 0..count.min(n) {
            let j = i + self.rng.below((n - i) as u32) as usize;
            order.swap(i, j);
            let county = order[i];
            let holder = 1 + self.rng.below(self.holder_count as u32) as u16;
            self.holders[county as usize - 1] = holder;
            out.push(Conquest { county, holder });
        }
    }

    /// FNV-1a over the state, for golden tests.
    pub fn hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |byte: u8| h = (h ^ byte as u64).wrapping_mul(0x0100_0000_01b3);
        self.day.to_le_bytes().into_iter().for_each(&mut eat);
        self.holders.iter().flat_map(|x| x.to_le_bytes()).for_each(&mut eat);
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn year(seed: u64) -> (World, Vec<Conquest>) {
        let mut world = World::new(vec![0; 4534], 249, seed);
        let mut changes = Vec::new();
        for _ in 0..calendar::DAYS_PER_YEAR {
            world.tick(&mut changes);
        }
        (world, changes)
    }

    #[test]
    fn a_year_brings_twelve_batches_on_the_firsts_of_the_month() {
        let (world, changes) = year(1);
        assert_eq!(world.day(), 365);
        // Days 31 (1 Feb) to 334 (1 Dec), then 1 Jan 1484.
        assert_eq!(changes.len(), 12 * MONTHLY_CONQUESTS);
    }

    #[test]
    fn a_batch_takes_each_county_once_and_hands_it_to_a_real_holder() {
        let mut world = World::new(vec![0; 1000], 5, 3);
        let mut out = Vec::new();
        world.conquer(MONTHLY_CONQUESTS, &mut out);
        let mut counties: Vec<u16> = out.iter().map(|c| c.county).collect();
        counties.sort();
        counties.dedup();
        assert_eq!(counties.len(), MONTHLY_CONQUESTS);
        assert!(out.iter().all(|c| (1..=1000).contains(&c.county) && (1..=5).contains(&c.holder)));
        assert!(out.iter().all(|c| world.holders()[c.county as usize - 1] == c.holder));
    }

    #[test]
    fn the_same_seed_gives_the_same_year() {
        let (a, changes_a) = year(1483);
        let (b, changes_b) = year(1483);
        assert_eq!(changes_a, changes_b);
        assert_eq!(a.hash(), b.hash());
        assert_ne!(a.hash(), year(1484).0.hash());
    }

    #[test]
    fn golden_hash() {
        // Changes only when the stub's rules or the generator change; update it deliberately then.
        assert_eq!(year(1483).0.hash(), GOLDEN);
    }

    const GOLDEN: u64 = 18_303_339_812_072_297_444;
}
