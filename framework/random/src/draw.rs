// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What is drawn from the generator: fractions, whole numbers below a limit, orders and samples.

use std::collections::BTreeSet;

use crate::twister::Twister;

/// Up to this many things a sample is drawn from a list of them all, however small the sample is.
const SMALL: u128 = 21;

/// A row of random numbers, the one that `random.Random(seed)` gives in CPython 3.11.
///
/// ```
/// let mut random = random::Random::new(42);
/// assert_eq!(random.random(), 0.6394267984578837);
/// assert_eq!(random.uniform(-15.0, 15.0), -14.249677343319991);
/// assert_eq!(random.sample(36, 3), Some(vec![17, 15, 14]));
/// ```
#[derive(Clone, Debug)]
pub struct Random {
    twister: Twister,
}

impl Random {
    /// `random.Random(seed)`. A number and its negative give the same row, as in Python.
    pub fn new(seed: i64) -> Random {
        Random::from_pieces(&pieces(u128::from(seed.unsigned_abs())))
    }

    /// The same for a seed of any size, without its sign, in pieces of 32 bits, the lowest first.
    pub fn from_pieces(seed: &[u32]) -> Random {
        Random { twister: Twister::new(trimmed(seed)) }
    }

    /// `random()`: at least 0 and below 1, a multiple of 2^-53.
    pub fn random(&mut self) -> f64 {
        let (high, low) = (self.twister.word() >> 5, self.twister.word() >> 6);
        (f64::from(high) * 67_108_864.0 + f64::from(low)) / 9_007_199_254_740_992.0
    }

    /// `uniform(a, b)`: between the two. Rounding can give `b` itself. The first may be the larger one.
    pub fn uniform(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.random()
    }

    /// `getrandbits(count)`: a whole number of this many bits, in pieces of 32 bits, the lowest first.
    pub fn bits(&mut self, count: usize) -> Vec<u32> {
        let mut pieces = Vec::with_capacity(count.div_ceil(32));
        let mut rest = count;
        while rest > 0 {
            let word = self.twister.word();
            pieces.push(if rest < 32 { word >> (32 - rest) } else { word });
            rest = rest.saturating_sub(32);
        }
        pieces
    }

    /// `randrange(limit)`: a whole number from 0 up to the limit, without it. Nothing for the limit 0.
    pub fn below(&mut self, limit: u64) -> Option<u64> {
        self.below_wide(u128::from(limit)).map(|number| number as u64)
    }

    /// The same for a limit of any size, in pieces of 32 bits, the lowest first.
    pub fn below_pieces(&mut self, limit: &[u32]) -> Option<Vec<u32>> {
        let limit = trimmed(limit);
        let highest = limit.last()?;
        let count = 32 * limit.len() - highest.leading_zeros() as usize;
        // As many bits as the limit has, again until they are below it: every number is as likely as the others
        loop {
            let number = self.bits(count);
            if number.iter().rev().lt(limit.iter().rev()) {
                return Some(number);
            }
        }
    }

    fn below_wide(&mut self, limit: u128) -> Option<u128> {
        let number = self.below_pieces(&pieces(limit))?;
        Some(number.iter().rev().fold(0, |sum, piece| (sum << 32) | u128::from(*piece)))
    }

    /// `randint(first, last)`: a whole number from the first to the last, with both. Nothing if the last is the smaller.
    pub fn whole(&mut self, first: i64, last: i64) -> Option<i64> {
        let count = u128::try_from(i128::from(last) - i128::from(first) + 1).ok()?;
        self.below_wide(count).map(|step| (i128::from(first) + step as i128) as i64)
    }

    /// `choice(items)`: one of them. Nothing if there are none.
    pub fn choice<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        let place = self.below(items.len() as u64)?;
        items.get(place as usize)
    }

    /// `shuffle(items)`: puts them in another order.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for last in (1..items.len()).rev() {
            if let Some(place) = self.below(last as u64 + 1) {
                items.swap(last, place as usize);
            }
        }
    }

    /// `sample(range(count), size)`: so many different numbers below `count`, in the order in which they were drawn. They
    /// are also the places that `sample(items, size)` takes from a list of `count` items. Nothing if there are not
    /// enough.
    pub fn sample(&mut self, count: u64, size: usize) -> Option<Vec<u64>> {
        if size as u64 > count {
            return None;
        }
        let mut sample = Vec::with_capacity(size);
        if u128::from(count) <= small_for(size) {
            let mut left: Vec<u64> = (0..count).collect();
            for _ in 0..size {
                let place = self.below(left.len() as u64)?;
                sample.push(left.swap_remove(place as usize));
            }
        } else {
            let mut drawn = BTreeSet::new();
            while sample.len() < size {
                let number = self.below(count)?;
                if drawn.insert(number) {
                    sample.push(number);
                }
            }
        }
        Some(sample)
    }
}

/// How many things there may be at most for a sample of this size to be drawn from a list of them all. The two ways draw
/// differently, so the limit has to be Python's: from a size of 6 on, the next power of 4 from three times the size on
/// is added.
fn small_for(size: usize) -> u128 {
    if size <= 5 {
        return SMALL;
    }
    let mut power = 1u128;
    while power < 3 * size as u128 {
        power *= 4;
    }
    SMALL + power
}

fn pieces(number: u128) -> [u32; 4] {
    [0, 32, 64, 96].map(|shift| (number >> shift) as u32)
}

/// Without the highest pieces that are 0.
fn trimmed(pieces: &[u32]) -> &[u32] {
    let length = pieces.iter().rposition(|piece| *piece != 0).map_or(0, |last| last + 1);
    &pieces[..length]
}
