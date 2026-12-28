// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! SHA-256 (FIPS 180-4), by which a file is named after its content.

/// How many bytes go through the hash at a time.
const BLOCK: usize = 64;

/// The first 32 bits behind the point of the cube roots of the first 64 primes.
#[rustfmt::skip]
const ROUNDS: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// The SHA-256 of some bytes, as 64 hexadecimal digits in small letters.
pub fn sha256(bytes: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(bytes);
    hash.hex()
}

/// The SHA-256 of bytes that come piece by piece. Where one piece ends and the next begins makes no difference.
#[derive(Clone, Debug)]
pub struct Sha256 {
    state: [u32; 8],
    /// The last bytes, which do not fill a block yet.
    waiting: Vec<u8>,
    /// How many bytes there were until now.
    length: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    /// The hash of nothing yet.
    pub fn new() -> Self {
        // The first 32 bits behind the point of the square roots of the first 8 primes.
        let state = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
        Sha256 { state, waiting: Vec::new(), length: 0 }
    }

    /// Adds bytes behind those of the calls before.
    pub fn update(&mut self, bytes: &[u8]) {
        self.length += bytes.len() as u64;
        let room = BLOCK - self.waiting.len();
        if bytes.len() < room {
            self.waiting.extend_from_slice(bytes);
            return;
        }
        // The first bytes fill the block that waits; the whole blocks behind it need no copy.
        let (first, bytes) = bytes.split_at(room);
        self.waiting.extend_from_slice(first);
        let (blocks, rest) = bytes.as_chunks();
        for block in self.waiting.as_chunks().0.iter().chain(blocks) {
            mix(&mut self.state, block);
        }
        self.waiting = rest.to_vec();
    }

    /// The hash of all bytes until now. More may follow.
    pub fn digest(&self) -> [u8; 32] {
        // Behind the bytes come a 1 bit, zeros up to the end of a block, and in its last 8 bytes the number of bits.
        let zeros = (2 * BLOCK - 1 - 8 - self.waiting.len()) % BLOCK;
        let mut last = self.clone();
        last.update(&[0x80]);
        last.update(&vec![0; zeros]);
        last.update(&(8 * self.length).to_be_bytes());

        let mut digest = [0; 32];
        for (bytes, word) in digest.as_chunks_mut().0.iter_mut().zip(last.state) {
            *bytes = word.to_be_bytes();
        }
        digest
    }

    /// `digest` as 64 hexadecimal digits in small letters.
    pub fn hex(&self) -> String {
        self.digest().iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

/// Works one block into the state. The names of the numbers are those of the standard, section 6.2.2.
fn mix(state: &mut [u32; 8], block: &[u8; BLOCK]) {
    let mut words = [0u32; 64];
    for (word, bytes) in words.iter_mut().zip(block.as_chunks().0) {
        *word = u32::from_be_bytes(*bytes);
    }
    for t in 16..64 {
        let (x, y) = (words[t - 15], words[t - 2]);
        let small_0 = x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3);
        let small_1 = y.rotate_right(17) ^ y.rotate_right(19) ^ (y >> 10);
        words[t] = words[t - 16].wrapping_add(small_0).wrapping_add(words[t - 7]).wrapping_add(small_1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for (round, word) in ROUNDS.iter().zip(words) {
        let large_1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let choice = (e & f) ^ (!e & g);
        let t1 = h.wrapping_add(large_1).wrapping_add(choice).wrapping_add(*round).wrapping_add(word);
        let large_0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let majority = (a & b) ^ (a & c) ^ (b & c);
        let t2 = large_0.wrapping_add(majority);
        (h, g, f, e, d, c, b, a) = (g, f, e, d.wrapping_add(t1), c, b, a, t1.wrapping_add(t2));
    }
    for (old, new) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *old = old.wrapping_add(new);
    }
}
