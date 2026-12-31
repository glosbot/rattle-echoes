// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Unpacks a zlib stream (RFC 1950 and 1951), so that the tests read a PDF without the code that wrote it.

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, count: usize) -> u32 {
        (0..count).fold(0, |value, i| {
            let bit = (self.data[self.at / 8] >> (self.at % 8)) & 1;
            self.at += 1;
            value | u32::from(bit) << i
        })
    }

    /// The next symbol of a code that is given by the length of each symbol's code.
    fn symbol(&mut self, lengths: &[u8]) -> usize {
        let (mut code, mut first) = (0u32, 0u32);
        for length in 1..16 {
            code |= self.take(1);
            let symbols: Vec<usize> = (0..lengths.len()).filter(|&s| lengths[s] == length).collect();
            let count = symbols.len() as u32;
            if code < first + count {
                return symbols[(code - first) as usize];
            }
            first = (first + count) << 1;
            code <<= 1;
        }
        panic!("no such code");
    }
}

pub fn unpack(data: &[u8]) -> Vec<u8> {
    assert_eq!(u16::from_be_bytes([data[0], data[1]]) % 31, 0, "not a zlib stream");
    let mut bits = Bits { data: &data[2..], at: 0 };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = bits.take(1) == 1;
        let kind = bits.take(2);
        if kind == 0 {
            bits.at = bits.at.div_ceil(8) * 8;
            let length = bits.take(16);
            bits.take(16);
            for _ in 0..length {
                out.push(bits.take(8) as u8);
            }
        } else {
            let (codes, distances) = if kind == 1 {
                ([[8u8; 144].as_slice(), &[9; 112], &[7; 24], &[8; 8]].concat(), vec![5u8; 32])
            } else {
                tables(&mut bits)
            };
            loop {
                let symbol = bits.symbol(&codes);
                if symbol == 256 {
                    break;
                }
                if symbol < 256 {
                    out.push(symbol as u8);
                    continue;
                }
                let i = symbol - 257;
                let (mut length, more) = if i == 28 { (258, 0) } else { (3, if i < 8 { 0 } else { i / 4 - 1 }) };
                if i < 28 {
                    length += (0..i).map(|k| 1 << if k < 8 { 0 } else { k / 4 - 1 }).sum::<usize>();
                }
                let length = length + bits.take(more) as usize;
                let d = bits.symbol(&distances);
                let extra = |k: usize| if k < 4 { 0 } else { k / 2 - 1 };
                let distance = 1 + (0..d).map(|k| 1 << extra(k)).sum::<usize>() + bits.take(extra(d)) as usize;
                for _ in 0..length {
                    out.push(out[out.len() - distance]);
                }
            }
        }
        if last {
            break;
        }
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &out {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    assert_eq!(data[data.len() - 4..], (b << 16 | a).to_be_bytes(), "wrong checksum");
    out
}

fn tables(bits: &mut Bits) -> (Vec<u8>, Vec<u8>) {
    let (symbols, distances) = (bits.take(5) as usize + 257, bits.take(5) as usize + 1);
    let count = bits.take(4) as usize + 4;
    let mut lengths = [0u8; 19];
    for &place in &[16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15][..count] {
        lengths[place] = bits.take(3) as u8;
    }
    let codes = lengths;
    let mut all: Vec<u8> = Vec::new();
    while all.len() < symbols + distances {
        let (length, times) = match bits.symbol(&codes) {
            16 => (all[all.len() - 1], 3 + bits.take(2)),
            17 => (0, 3 + bits.take(3)),
            18 => (0, 11 + bits.take(7)),
            length => (length as u8, 1),
        };
        all.extend((0..times).map(|_| length));
    }
    let rest = all.split_off(symbols);
    (all, rest)
}
