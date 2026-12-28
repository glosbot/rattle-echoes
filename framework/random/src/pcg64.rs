// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The generator of `numpy.random.default_rng`: PCG64, with the seed spread out as numpy's `SeedSequence` does it.

/// The factor of every step of PCG64.
const STEP: u128 = 0x2360_ED05_1FC6_5DA4_4385_DF64_9FCC_F645;

/// The first keys and the factors of the two hash functions of the seed, and the two factors that mix words.
const FIRST_IN: u32 = 0x43b0_d7e5;
const NEXT_IN: u32 = 0x931e_8875;
const FIRST_OUT: u32 = 0x8b51_f9dd;
const NEXT_OUT: u32 = 0x58f3_8ded;
const MIX_LEFT: u32 = 0xca01_f9dd;
const MIX_RIGHT: u32 = 0x4973_f715;

/// A row of random numbers, the one that `numpy.random.default_rng(seed)` gives in numpy 2.4.
///
/// ```
/// let mut random = random::Pcg64::new(42);
/// assert_eq!(random.random(), 0.7739560485559633);
/// assert_eq!(random.uniform(-15.0, 15.0), -1.8336468074384307);
/// ```
#[derive(Clone, Debug)]
pub struct Pcg64 {
    state: u128,
    /// Odd; it tells this row from the others of the same generator.
    increment: u128,
}

impl Pcg64 {
    /// `default_rng(seed)`.
    pub fn new(seed: u64) -> Pcg64 {
        Pcg64::from_pieces(&[seed as u32, (seed >> 32) as u32])
    }

    /// The same for a seed of any size, in pieces of 32 bits, the lowest first.
    pub fn from_pieces(seed: &[u32]) -> Pcg64 {
        let words = spread(seed);
        let wide = |high: usize| (u128::from(words[high]) << 64) | u128::from(words[high + 1]);
        let mut row = Pcg64 { state: 0, increment: (wide(2) << 1) | 1 };
        row.step();
        row.state = row.state.wrapping_add(wide(0));
        row.step();
        row
    }

    /// `random()`: at least 0 and below 1, a multiple of 2^-53.
    pub fn random(&mut self) -> f64 {
        (self.word() >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
    }

    /// `uniform(low, high)`: from `low` up to `high`. Rounding can give `high` itself.
    pub fn uniform(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.random()
    }

    /// The next 64 bits.
    fn word(&mut self) -> u64 {
        self.step();
        let folded = (self.state >> 64) as u64 ^ self.state as u64;
        folded.rotate_right((self.state >> 122) as u32)
    }

    fn step(&mut self) {
        self.state = self.state.wrapping_mul(STEP).wrapping_add(self.increment);
    }
}

/// Turns a number into another one with a key that changes from call to call.
struct Hash {
    key: u32,
    factor: u32,
}

impl Hash {
    fn of(&mut self, word: u32) -> u32 {
        let word = word ^ self.key;
        self.key = self.key.wrapping_mul(self.factor);
        let word = word.wrapping_mul(self.key);
        word ^ (word >> 16)
    }
}

/// `SeedSequence(seed).generate_state(4, uint64)`: four words in which every bit of the seed counts.
fn spread(seed: &[u32]) -> [u64; 4] {
    let length = seed.iter().rposition(|piece| *piece != 0).map_or(0, |last| last + 1);
    let seed = &seed[..length];
    let mix = |a: u32, b: u32| {
        let word = MIX_LEFT.wrapping_mul(a).wrapping_sub(MIX_RIGHT.wrapping_mul(b));
        word ^ (word >> 16)
    };
    let mut hash = Hash { key: FIRST_IN, factor: NEXT_IN };
    let mut pool = [0; 4];
    for (i, word) in pool.iter_mut().enumerate() {
        *word = hash.of(seed.get(i).copied().unwrap_or(0));
    }
    for from in 0..4 {
        for to in (0..4).filter(|to| *to != from) {
            pool[to] = mix(pool[to], hash.of(pool[from]));
        }
    }
    for piece in seed.iter().skip(4) {
        for word in &mut pool {
            *word = mix(*word, hash.of(*piece));
        }
    }
    let mut hash = Hash { key: FIRST_OUT, factor: NEXT_OUT };
    let mut words = [0; 4];
    for (i, word) in words.iter_mut().enumerate() {
        let (low, high) = (hash.of(pool[2 * i % 4]), hash.of(pool[(2 * i + 1) % 4]));
        *word = (u64::from(high) << 32) | u64::from(low);
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The four words and the state are those that numpy 2.4.6 shows for this seed.
    #[test]
    fn the_seed_is_spread_out() {
        let words = [0xe9c8_64bf_5421_2fd2, 0xde2e_50db_8bce_d620, 0x1bef_baf8_b5ed_83be, 0xa153_6746_6b4d_77d3];
        assert_eq!(spread(&[291_008]), words);
        assert_eq!(spread(&[291_008, 0, 0, 0, 0, 0]), words);
        let row = Pcg64::new(291_008);
        assert_eq!(row.state, 220_201_101_568_576_377_837_000_672_367_754_508_362);
        assert_eq!(row.increment, 74_267_814_136_914_118_926_607_319_470_278_635_431);
    }
}
