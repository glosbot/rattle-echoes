// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The compression inside zip and gzip files (RFC 1951).

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// How far back a repeated piece may lie, and how long it may be.
const WINDOW: usize = 32768;
const LONGEST: usize = 258;
const SHORTEST: usize = 3;
/// How many earlier places with the same beginning are tried for the longest repeat.
const TRIES: usize = 256;
const BLOCK: usize = 32768;
/// The code that ends a block.
const END: usize = 256;

/// For each code of a length: the first length and how many more bits follow.
const LENGTHS: [(u16, u8); 29] = [
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
    (11, 1),
    (13, 1),
    (15, 1),
    (17, 1),
    (19, 2),
    (23, 2),
    (27, 2),
    (31, 2),
    (35, 3),
    (43, 3),
    (51, 3),
    (59, 3),
    (67, 4),
    (83, 4),
    (99, 4),
    (115, 4),
    (131, 5),
    (163, 5),
    (195, 5),
    (227, 5),
    (258, 0),
];
/// The same for distances.
const DISTANCES: [(u16, u8); 30] = [
    (1, 0),
    (2, 0),
    (3, 0),
    (4, 0),
    (5, 1),
    (7, 1),
    (9, 2),
    (13, 2),
    (17, 3),
    (25, 3),
    (33, 4),
    (49, 4),
    (65, 5),
    (97, 5),
    (129, 6),
    (193, 6),
    (257, 7),
    (385, 7),
    (513, 8),
    (769, 8),
    (1025, 9),
    (1537, 9),
    (2049, 10),
    (3073, 10),
    (4097, 11),
    (6145, 11),
    (8193, 12),
    (12289, 12),
    (16385, 13),
    (24577, 13),
];
/// The order in which the lengths of the codes for lengths are written.
const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

/// Codes by symbol: how many bits each one has. 0 is a symbol that does not occur.
struct Codes {
    /// How many codes have each length, and the symbols in order of their codes.
    count: [u16; 16],
    symbols: Vec<u16>,
}

impl Codes {
    fn new(lengths: &[u8]) -> Result<Codes, &'static str> {
        let mut count = [0u16; 16];
        for &length in lengths {
            count[usize::from(length)] += 1;
        }
        count[0] = 0;
        let mut free = 1i32;
        for &n in &count[1..] {
            free = free * 2 - i32::from(n);
            if free < 0 {
                return Err("more codes than there can be");
            }
        }
        let mut symbols: Vec<u16> = (0..lengths.len()).filter(|&s| lengths[s] > 0).map(|s| s as u16).collect();
        symbols.sort_by_key(|&s| lengths[usize::from(s)]);
        // Only a single code may leave others unused
        if free > 0 && symbols.len() > 1 { Err("codes that lead nowhere") } else { Ok(Codes { count, symbols }) }
    }
}

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    held: u32,
    count: u32,
}

impl Bits<'_> {
    fn take(&mut self, count: u32) -> Result<u32, &'static str> {
        while self.count < count {
            let byte = self.data.get(self.at).ok_or("the data end too early")?;
            self.held |= u32::from(*byte) << self.count;
            self.at += 1;
            self.count += 8;
        }
        let result = self.held & ((1 << count) - 1);
        self.held >>= count;
        self.count -= count;
        Ok(result)
    }

    fn symbol(&mut self, codes: &Codes) -> Result<usize, &'static str> {
        let (mut code, mut first, mut index) = (0u32, 0u32, 0u32);
        for length in 1..16 {
            code |= self.take(1)?;
            let count = u32::from(codes.count[length]);
            if code < first + count {
                return Ok(usize::from(codes.symbols[(index + code - first) as usize]));
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("a code that does not exist")
    }
}

/// Unpacks data that must have exactly `size` bytes then. More of them end it at once, so nothing grows without end.
pub fn unpack(data: &[u8], size: usize) -> Result<Vec<u8>, &'static str> {
    const TOO_MANY: &str = "more data than the file says";
    let mut bits = Bits { data, at: 0, held: 0, count: 0 };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = bits.take(1)? == 1;
        let (codes, distances) = match bits.take(2)? {
            0 => {
                // As it is, from the next whole byte on
                (bits.held, bits.count) = (0, 0);
                let head = data.get(bits.at..bits.at + 4).ok_or("the data end too early")?;
                let length = usize::from(u16::from_le_bytes([head[0], head[1]]));
                if length != usize::from(!u16::from_le_bytes([head[2], head[3]])) {
                    return Err("a block with a wrong length");
                }
                let from = bits.at + 4;
                out.extend_from_slice(data.get(from..from + length).ok_or("the data end too early")?);
                if out.len() > size {
                    return Err(TOO_MANY);
                }
                bits.at = from + length;
                if last {
                    break;
                }
                continue;
            }
            1 => (Codes::new(&fixed())?, Codes::new(&[5; 32])?),
            2 => tables(&mut bits)?,
            _ => return Err("a block of an unknown kind"),
        };
        loop {
            let symbol = bits.symbol(&codes)?;
            if symbol == END {
                break;
            }
            if symbol < END {
                out.push(symbol as u8);
            } else {
                let &(base, more) = LENGTHS.get(symbol - END - 1).ok_or("a length that does not exist")?;
                let length = usize::from(base) + bits.take(u32::from(more))? as usize;
                let &(base, more) = DISTANCES.get(bits.symbol(&distances)?).ok_or("a distance that does not exist")?;
                let distance = usize::from(base) + bits.take(u32::from(more))? as usize;
                let from = out.len().checked_sub(distance).ok_or("a repeat from before the beginning")?;
                // The piece can reach into itself: the bytes come one after the other
                for i in from..from + length {
                    out.push(out[i]);
                }
            }
            if out.len() > size {
                return Err(TOO_MANY);
            }
        }
        if last {
            break;
        }
    }
    if out.len() == size { Ok(out) } else { Err("less data than the file says") }
}

fn fixed() -> Vec<u8> {
    [[8; 144].as_slice(), &[9; 112], &[7; 24], &[8; 8]].concat()
}

/// The codes that a block brings along.
fn tables(bits: &mut Bits) -> Result<(Codes, Codes), &'static str> {
    let (symbols, distances) = (bits.take(5)? as usize + 257, bits.take(5)? as usize + 1);
    let count = bits.take(4)? as usize + 4;
    if symbols > 286 || distances > 30 {
        return Err("too many codes");
    }
    let mut lengths = [0u8; 19];
    for &place in &ORDER[..count] {
        lengths[place] = bits.take(3)? as u8;
    }
    let codes = Codes::new(&lengths)?;
    let mut lengths: Vec<u8> = Vec::new();
    while lengths.len() < symbols + distances {
        let (length, times) = match bits.symbol(&codes)? {
            16 => (*lengths.last().ok_or("a repeat without a beginning")?, 3 + bits.take(2)?),
            17 => (0, 3 + bits.take(3)?),
            18 => (0, 11 + bits.take(7)?),
            length => (length as u8, 1),
        };
        lengths.extend((0..times).map(|_| length));
    }
    if lengths.len() > symbols + distances || lengths[END] == 0 {
        return Err("wrong lengths of codes");
    }
    Ok((Codes::new(&lengths[..symbols])?, Codes::new(&lengths[symbols..])?))
}

/// Packs data. The same data give the same bytes on every computer.
pub fn pack(data: &[u8]) -> Vec<u8> {
    let mut out = Writer { out: Vec::new(), held: 0, count: 0 };
    let mut finder = Finder { data, newest: vec![usize::MAX; 1 << 15], before: vec![usize::MAX; WINDOW] };
    let mut block: Vec<(u16, u16)> = Vec::new();
    let mut start = 0;
    let mut at = 0;
    let mut found = finder.longest(0);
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
        let next = finder.longest(at + 1);
        // A longer repeat that begins one byte later is worth more
        if found.0 >= SHORTEST && next.0 <= found.0 {
            block.push((found.0 as u16, found.1 as u16));
            for i in at + 1..at + found.0 {
                finder.remember(i);
            }
            at += found.0;
            found = finder.longest(at);
        } else {
            block.push((u16::from(data[at]), 0));
            at += 1;
            found = next;
        }
    }
    if out.count > 0 {
        out.put(0, 8 - out.count);
    }
    out.out
}

/// Finds earlier places with the same bytes.
struct Finder<'a> {
    data: &'a [u8],
    /// The last place for each beginning of three bytes, and for each place the one before it with the same beginning.
    newest: Vec<usize>,
    before: Vec<usize>,
}

impl Finder<'_> {
    fn key(&self, at: usize) -> Option<usize> {
        let three = self.data.get(at..at + SHORTEST)?;
        let number = u32::from(three[0]) | u32::from(three[1]) << 8 | u32::from(three[2]) << 16;
        Some((number.wrapping_mul(0x9e37_79b1) >> 17) as usize)
    }

    fn remember(&mut self, at: usize) {
        if let Some(key) = self.key(at) {
            self.before[at % WINDOW] = self.newest[key];
            self.newest[key] = at;
        }
    }

    /// The length and the distance of the longest repeat; a length of 0 when there is none.
    fn longest(&self, at: usize) -> (usize, usize) {
        let Some(key) = self.key(at) else {
            return (0, 0);
        };
        let most = (self.data.len() - at).min(LONGEST);
        let mut best = (SHORTEST - 1, 0);
        let mut place = self.newest[key];
        for _ in 0..TRIES {
            if place == usize::MAX || place >= at || at - place > WINDOW {
                break;
            }
            if self.data[place + best.0] == self.data[at + best.0] {
                let length = (0..most).take_while(|&i| self.data[place + i] == self.data[at + i]).count();
                if length > best.0 {
                    best = (length, at - place);
                    if length == most {
                        break;
                    }
                }
            }
            let older = self.before[place % WINDOW];
            if older == usize::MAX || older >= place {
                break;
            }
            place = older;
        }
        if best.0 < SHORTEST { (0, 0) } else { best }
    }
}

struct Writer {
    out: Vec<u8>,
    held: u64,
    count: u32,
}

impl Writer {
    fn put(&mut self, bits: u32, count: u32) {
        self.held |= u64::from(bits) << self.count;
        self.count += count;
        while self.count >= 8 {
            self.out.push(self.held as u8);
            self.held >>= 8;
            self.count -= 8;
        }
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
                if self.count > 0 {
                    self.put(0, 8 - self.count);
                }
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
