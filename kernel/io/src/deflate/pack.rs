// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Packing: finds repeated pieces and writes them with Huffman codes.

use super::{DISTANCES, END, LENGTHS, ORDER};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// How far back a repeated piece may lie, and how long it may be.
const WINDOW: usize = 32768;
const LONGEST: usize = 258;
const SHORTEST: usize = 3;
/// How many earlier places with the same beginning are tried for the longest repeat.
const TRIES: u32 = 24;
/// Data up to this many bytes are searched more deeply: they are packed in a moment all the same, and get smaller by it.
const SMALL: usize = 1 << 20;
const TRIES_SMALL: u32 = 128;
/// A repeat this long ends the search: a longer one saves next to nothing.
const NICE: usize = 130;
/// From this length on the search one byte later is shorter, and from the second one on there is none.
const GOOD: usize = 16;
const LAZY: usize = 32;
/// Farther back than this, three single bytes are shorter than the repeat of three.
const FAR_FOR_THREE: usize = 4096;
/// The number of places in the two tables of beginnings, as powers of 2.
const THREE_BITS: u32 = 13;
const FOUR_BITS: u32 = 16;
const BLOCK: usize = 32768;
/// Packs data. The same data give the same bytes on every computer.
pub fn pack(data: &[u8]) -> Vec<u8> {
    let mut out = Writer { out: Vec::new(), held: 0, count: 0 };
    let mut finder = Finder::new(data);
    let tries = if data.len() <= SMALL { TRIES_SMALL } else { TRIES };
    let mut block: Vec<(u16, u16)> = Vec::with_capacity(BLOCK);
    let mut start = 0;
    let mut at = 0;
    let mut found = finder.longest(0, 0, tries);
    loop {
        if block.len() >= BLOCK || at >= data.len() {
            out.block(&block, &data[start..at], at >= data.len());
            block.clear();
            start = at;
            if at >= data.len() {
                break;
            }
        }
        finder.remember(at);
        // A longer repeat that begins one byte later is worth more. Behind a long one that is rare, so nobody looks, and
        // behind a fair one with less effort
        let next = match found.0 {
            LAZY.. => None,
            GOOD.. => Some(finder.longest(at + 1, found.0 - 1, tries / 4)),
            _ => Some(finder.longest(at + 1, found.0.saturating_sub(1), tries)),
        };
        match next {
            Some(next) if worth(next, found) => {
                block.push((u16::from(data[at]), 0));
                at += 1;
                found = next;
            }
            _ if found.0 >= SHORTEST => {
                block.push((found.0 as u16, found.1 as u16));
                for i in at + 1..at + found.0 {
                    finder.remember(i);
                }
                at += found.0;
                found = finder.longest(at, 0, tries);
            }
            _ => {
                block.push((u16::from(data[at]), 0));
                at += 1;
                found = finder.longest(at, 0, tries);
            }
        }
    }
    out.finish()
}

/// Whether the repeat one byte later is better than the one here: each byte longer counts four bits, and each halving of
/// the distance one.
fn worth(later: (usize, usize), here: (usize, usize)) -> bool {
    let value = |(length, distance): (usize, usize)| 4 * length as i64 - i64::from(distance.max(1).ilog2());
    later.0 >= SHORTEST && (here.0 < SHORTEST || value(later) > value(here))
}

/// Finds earlier places with the same bytes.
///
/// Places are kept as 32 bits. One that is wrong for that reason, after 4 GB, does no harm: every repeat is compared
/// byte by byte before it is used.
struct Finder<'a> {
    data: &'a [u8],
    /// The last place for each beginning of three bytes.
    three: Vec<u32>,
    /// The last place for each beginning of four bytes, and for each place the one before it with the same beginning.
    newest: Vec<u32>,
    before: Vec<u32>,
}

impl Finder<'_> {
    fn new(data: &[u8]) -> Finder<'_> {
        // A place that is too far back from the beginning on
        let none = 0u32.wrapping_sub(WINDOW as u32 + 1);
        let table = |size: usize| vec![none; size];
        Finder { data, three: table(1 << THREE_BITS), newest: table(1 << FOUR_BITS), before: table(WINDOW) }
    }

    fn hash(number: u32, bits: u32) -> usize {
        (number.wrapping_mul(0x9e37_79b1) >> (32 - bits)) as usize
    }

    fn remember(&mut self, at: usize) {
        if let Some(&four) = self.data.get(at..).and_then(<[u8]>::first_chunk::<4>) {
            let four = u32::from_le_bytes(four);
            self.three[Self::hash(four << 8, THREE_BITS)] = at as u32;
            let key = Self::hash(four, FOUR_BITS);
            self.before[at % WINDOW] = self.newest[key];
            self.newest[key] = at as u32;
        }
    }

    /// The length and the distance of the longest repeat that is longer than `beat`, after at most `tries` places with the
    /// same beginning; a length of 0 when there is none.
    fn longest(&self, at: usize, beat: usize, tries: u32) -> (usize, usize) {
        // The last three bytes go as they are
        let Some(&four) = self.data.get(at..).and_then(<[u8]>::first_chunk::<4>) else {
            return (0, 0);
        };
        let four = u32::from_le_bytes(four);
        let most = (self.data.len() - at).min(LONGEST);
        let here = &self.data[at..at + most];
        let mut length = beat.max(SHORTEST - 1);
        if length >= most {
            return (0, 0);
        }
        let mut distance = 0;
        // How far back a place lies; 0 and more than the window are no places
        let back = |place: u32| (at as u32).wrapping_sub(place) as usize;
        let usable = |back: usize| (1..=WINDOW.min(at)).contains(&back);
        // A repeat of three bytes saves bits only when it is near
        if length < SHORTEST {
            let near = back(self.three[Self::hash(four << 8, THREE_BITS)]);
            if usable(near) && near <= FAR_FOR_THREE && self.data[at - near..at - near + 3] == here[..3] {
                (length, distance) = (same(&self.data[at - near..at - near + most], here), near);
                if length >= NICE.min(most) {
                    return (length, distance);
                }
            }
        }
        let mut far = back(self.newest[Self::hash(four, FOUR_BITS)]);
        for _ in 0..tries {
            if !usable(far) {
                break;
            }
            let place = at - far;
            // Only a place that agrees where the best one ends can be longer
            if self.data[place + length] == here[length] {
                let found = same(&self.data[place..place + most], here);
                if found > length && found > SHORTEST {
                    (length, distance) = (found, far);
                    if found >= NICE.min(most) {
                        break;
                    }
                }
            }
            let older = back(self.before[place % WINDOW]);
            if older <= far {
                break;
            }
            far = older;
        }
        if distance == 0 { (0, 0) } else { (length, distance) }
    }
}

/// How many bytes at the beginning of two pieces of the same length agree.
fn same(one: &[u8], other: &[u8]) -> usize {
    let (one_eights, one_rest) = one.as_chunks::<8>();
    let (other_eights, other_rest) = other.as_chunks::<8>();
    for (i, (a, b)) in one_eights.iter().zip(other_eights).enumerate() {
        let differ = u64::from_le_bytes(*a) ^ u64::from_le_bytes(*b);
        if differ != 0 {
            return 8 * i + differ.trailing_zeros() as usize / 8;
        }
    }
    8 * one_eights.len() + one_rest.iter().zip(other_rest).take_while(|(a, b)| a == b).count()
}

/// Bits on their way into bytes, the first one lowest.
struct Writer {
    out: Vec<u8>,
    held: u64,
    count: u32,
}

impl Writer {
    /// Takes at most 32 bits.
    #[inline]
    fn put(&mut self, bits: u32, count: u32) {
        self.held |= u64::from(bits) << self.count;
        self.count += count;
        if self.count >= 32 {
            self.out.extend_from_slice(&(self.held as u32).to_le_bytes());
            self.held >>= 32;
            self.count -= 32;
        }
    }

    /// Fills the last byte up with zeros and writes all that is held.
    fn align(&mut self) {
        let bytes = self.count.div_ceil(8) as usize;
        self.out.extend_from_slice(&self.held.to_le_bytes()[..bytes]);
        (self.held, self.count) = (0, 0);
    }

    fn finish(mut self) -> Vec<u8> {
        self.align();
        self.out
    }

    /// Writes one block: with its own codes, or as it is where these save nothing.
    fn block(&mut self, items: &[(u16, u16)], data: &[u8], last: bool) {
        let mut often = (vec![0u32; 286], vec![0u32; 30]);
        often.0[END] = 1;
        for &(value, distance) in items {
            if distance == 0 {
                often.0[usize::from(value)] += 1;
            } else {
                often.0[END + 1 + place(&LENGTHS, value)] += 1;
                often.1[place(&DISTANCES, distance)] += 1;
            }
        }
        let (lengths, distances) = (code_lengths(&often.0, 15), code_lengths(&often.1, 15));
        let symbols = lengths.iter().rposition(|&l| l > 0).map_or(257, |i| i + 1);
        let places = distances.iter().rposition(|&l| l > 0).map_or(1, |i| i + 1);
        let all = [&lengths[..symbols], &distances[..places]].concat();
        let runs = runs(&all);
        let mut often_runs = vec![0u32; 19];
        runs.iter().for_each(|&(symbol, _, _)| often_runs[symbol] += 1);
        let run_lengths = code_lengths(&often_runs, 7);
        let orders = ORDER.iter().rposition(|&i| run_lengths[i] > 0).map_or(4, |i| (i + 1).max(4));

        let more = |table: &[(u16, u8)], first: usize, often: &[u32]| -> usize {
            table.iter().enumerate().map(|(i, &(_, more))| often[first + i] as usize * usize::from(more)).sum()
        };
        let size = |often: &[u32], lengths: &[u8]| {
            often.iter().zip(lengths).map(|(&n, &l)| n as usize * usize::from(l)).sum::<usize>()
        };
        let packed = 17
            + 3 * orders
            + size(&often_runs, &run_lengths)
            + runs.iter().map(|r| r.2 as usize).sum::<usize>()
            + size(&often.0, &lengths)
            + size(&often.1, &distances)
            + more(&LENGTHS, END + 1, &often.0)
            + more(&DISTANCES, 0, &often.1);
        let pieces = data.len().div_ceil(65535).max(1);
        if packed >= (data.len() + 5 * pieces) * 8 {
            for i in 0..pieces {
                let piece = &data[i * 65535..data.len().min((i + 1) * 65535)];
                self.put(u32::from(last && i + 1 == pieces), 3);
                self.align();
                let length = piece.len() as u16;
                self.out.extend_from_slice(&length.to_le_bytes());
                self.out.extend_from_slice(&(!length).to_le_bytes());
                self.out.extend_from_slice(piece);
            }
            return;
        }
        self.put(u32::from(last) | 2 << 1, 3);
        self.put((symbols - 257) as u32, 5);
        self.put((places - 1) as u32, 5);
        self.put((orders - 4) as u32, 4);
        ORDER[..orders].iter().for_each(|&i| self.put(u32::from(run_lengths[i]), 3));
        let run_codes = codes(&run_lengths);
        for (symbol, value, bits) in runs {
            self.put(run_codes[symbol], u32::from(run_lengths[symbol]));
            self.put(value, bits);
        }
        let (code, distance_code) = (codes(&lengths), codes(&distances));
        for &(value, distance) in items {
            if distance == 0 {
                self.put(code[usize::from(value)], u32::from(lengths[usize::from(value)]));
                continue;
            }
            let i = place(&LENGTHS, value);
            self.put(code[END + 1 + i], u32::from(lengths[END + 1 + i]));
            self.put(u32::from(value - LENGTHS[i].0), u32::from(LENGTHS[i].1));
            let i = place(&DISTANCES, distance);
            self.put(distance_code[i], u32::from(distances[i]));
            self.put(u32::from(distance - DISTANCES[i].0), u32::from(DISTANCES[i].1));
        }
        self.put(code[END], u32::from(lengths[END]));
    }
}

/// The code for a length or a distance.
fn place(table: &[(u16, u8)], value: u16) -> usize {
    table.partition_point(|&(first, _)| first <= value) - 1
}

/// Lengths written shorter: a symbol, and what follows it with how many bits.
fn runs(lengths: &[u8]) -> Vec<(usize, u32, u32)> {
    let mut result = Vec::new();
    for run in lengths.chunk_by(|a, b| a == b) {
        let (length, mut left) = (usize::from(run[0]), run.len());
        if length > 0 {
            result.push((length, 0, 0));
            left -= 1;
        }
        while left >= 3 {
            let (symbol, first, most, bits) = match (length, left) {
                (0, 11..) => (18, 11, 138, 7),
                (0, _) => (17, 3, 10, 3),
                _ => (16, 3, 6, 2),
            };
            let times = left.min(most);
            result.push((symbol, (times - first) as u32, bits));
            left -= times;
        }
        result.extend((0..left).map(|_| (length, 0, 0)));
    }
    result
}

/// How long the code of each symbol should be, by how often it occurs, with no code longer than `most`.
fn code_lengths(often: &[u32], most: u8) -> Vec<u8> {
    let mut often = often.to_vec();
    let mut lengths = vec![0u8; often.len()];
    let used: Vec<usize> = (0..often.len()).filter(|&i| often[i] > 0).collect();
    if used.len() < 2 {
        // One code needs a bit too
        used.iter().for_each(|&i| lengths[i] = 1);
        return lengths;
    }
    loop {
        // Joins the two rarest until one is left
        let mut parent = vec![0usize; 2 * used.len() - 1];
        let mut heap: BinaryHeap<Reverse<(u64, usize)>> = BinaryHeap::new();
        used.iter().enumerate().for_each(|(k, &i)| heap.push(Reverse((u64::from(often[i]), k))));
        for joined in used.len()..parent.len() {
            let mut sum = 0;
            for _ in 0..2 {
                if let Some(Reverse((count, k))) = heap.pop() {
                    sum += count;
                    parent[k] = joined;
                }
            }
            heap.push(Reverse((sum, joined)));
        }
        let mut depth = vec![0u8; parent.len()];
        for k in (0..parent.len() - 1).rev() {
            depth[k] = depth[parent[k]].saturating_add(1);
        }
        if depth.iter().all(|&d| d <= most) {
            used.iter().enumerate().for_each(|(k, &i)| lengths[i] = depth[k]);
            return lengths;
        }
        // Less difference between rare and frequent makes the longest codes shorter
        used.iter().for_each(|&i| often[i] = often[i].div_ceil(2).max(1));
    }
}

/// The codes for these lengths, first bit lowest.
fn codes(lengths: &[u8]) -> Vec<u32> {
    let mut result = vec![0; lengths.len()];
    let mut code = 0u32;
    for length in 1..16u8 {
        for (i, _) in lengths.iter().enumerate().filter(|(_, l)| **l == length) {
            result[i] = code.reverse_bits() >> (32 - u32::from(length));
            code += 1;
        }
        code <<= 1;
    }
    result
}
