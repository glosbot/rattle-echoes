// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The generator: MT19937 by Matsumoto and Nishimura (1998), with the seeds of their `init_by_array` of 2002.

/// Words of the state.
const SIZE: usize = 624;
/// How far ahead the word is that is mixed into a word.
const AHEAD: usize = 397;

/// A generator of 32 random bits at a time.
#[derive(Clone, Debug)]
pub(crate) struct Twister {
    state: Vec<u32>,
    /// The next word of the state to be given out; `SIZE` when all were.
    next: usize,
}

impl Twister {
    /// The generator of a seed: the size of a whole number in pieces of 32 bits, the lowest first. Nothing means 0.
    pub(crate) fn new(seed: &[u32]) -> Twister {
        let key = if seed.is_empty() { &[0u32][..] } else { seed };
        let mut state = Vec::with_capacity(SIZE);
        let mut word = 19_650_218u32;
        for i in 0..SIZE as u32 {
            if i > 0 {
                word = 1_812_433_253u32.wrapping_mul(word ^ (word >> 30)).wrapping_add(i);
            }
            state.push(word);
        }
        let mut at = 1;
        // Goes around the state; the first word is a copy of the last one
        let step = |state: &mut Vec<u32>, at: &mut usize, factor: u32| {
            let before = state[*at - 1];
            state[*at] ^= (before ^ (before >> 30)).wrapping_mul(factor);
        };
        let onward = |state: &mut Vec<u32>, at: &mut usize| {
            *at += 1;
            if *at == SIZE {
                state[0] = state[SIZE - 1];
                *at = 1;
            }
        };
        for round in 0..SIZE.max(key.len()) {
            let place = round % key.len();
            step(&mut state, &mut at, 1_664_525);
            state[at] = state[at].wrapping_add(key[place]).wrapping_add(place as u32);
            onward(&mut state, &mut at);
        }
        for _ in 1..SIZE {
            step(&mut state, &mut at, 1_566_083_941);
            state[at] = state[at].wrapping_sub(at as u32);
            onward(&mut state, &mut at);
        }
        state[0] = 0x8000_0000;
        Twister { state, next: SIZE }
    }

    fn renew(&mut self) {
        for i in 0..SIZE {
            let joined = (self.state[i] & 0x8000_0000) | (self.state[(i + 1) % SIZE] & 0x7fff_ffff);
            let twist = if joined & 1 == 1 { 0x9908_b0dfu32 } else { 0u32 };
            self.state[i] = self.state[(i + AHEAD) % SIZE] ^ (joined >> 1) ^ twist;
        }
        self.next = 0;
    }

    /// The next 32 bits.
    pub(crate) fn word(&mut self) -> u32 {
        if self.next >= SIZE {
            self.renew();
        }
        let mut word = self.state[self.next];
        self.next += 1;
        word ^= word >> 11;
        word ^= (word << 7) & 0x9d2c_5680;
        word ^= (word << 15) & 0xefc6_0000;
        word ^ (word >> 18)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `init_by_array` with these four numbers begins like this in the authors' own output, mt19937ar.out.
    #[test]
    fn begins_like_the_authors_list() {
        let mut twister = Twister::new(&[0x123, 0x234, 0x345, 0x456]);
        let words: Vec<u32> = (0..5).map(|_| twister.word()).collect();
        assert_eq!(words, [1_067_595_299, 955_945_823, 477_289_528, 4_107_218_783, 4_228_976_476]);
    }
}
