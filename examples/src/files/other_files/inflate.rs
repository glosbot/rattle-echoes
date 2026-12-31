// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Unpacking the streams of a PDF (RFC 1950 and 1951). The kernel packs them; nothing of it unpacks them here.

use echoes_kernel::{Error, Result};

/// The bytes that a zlib stream holds (RFC 1950 and 1951): a PDF packs its pages so.
pub(super) fn unpack(data: &[u8]) -> Result<Vec<u8>> {
    let mut bits = Bits { data: data.get(2..).unwrap_or_default(), at: 0 };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = bits.take(1)? == 1;
        let kind = bits.take(2)?;
        if kind == 0 {
            bits.at = bits.at.div_ceil(8) * 8;
            let length = bits.take(16)?;
            bits.take(16)?;
            for _ in 0..length {
                out.push(bits.take(8)? as u8);
            }
        } else {
            let (codes, distances) = if kind == 1 {
                ([[8u8; 144].as_slice(), &[9; 112], &[7; 24], &[8; 8]].concat(), vec![5u8; 32])
            } else {
                tables(&mut bits)?
            };
            loop {
                let symbol = bits.symbol(&codes)?;
                if symbol == 256 {
                    break;
                }
                if symbol < 256 {
                    out.push(symbol as u8);
                    continue;
                }
                let i = symbol - 257;
                let step = |k: usize| if k < 8 { 0 } else { k / 4 - 1 };
                let length = if i == 28 { 258 } else { 3 + (0..i).map(|k| 1 << step(k)).sum::<usize>() };
                let length = length + bits.take(if i == 28 { 0 } else { step(i) })?;
                let d = bits.symbol(&distances)?;
                let extra = |k: usize| if k < 4 { 0 } else { k / 2 - 1 };
                let distance = 1 + (0..d).map(|k| 1 << extra(k)).sum::<usize>() + bits.take(extra(d))?;
                for _ in 0..length {
                    let from = out.len().checked_sub(distance);
                    let byte = from.and_then(|from| out.get(from).copied()).ok_or_else(damaged)?;
                    out.push(byte);
                }
            }
        }
        if last {
            return Ok(out);
        }
    }
}

fn damaged() -> Error {
    Error::argument("a packed stream that is damaged")
}

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, count: usize) -> Result<usize> {
        let mut value = 0;
        for i in 0..count {
            let byte = self.data.get(self.at / 8).ok_or_else(damaged)?;
            value |= usize::from((byte >> (self.at % 8)) & 1) << i;
            self.at += 1;
        }
        Ok(value)
    }

    /// The next symbol of a code that is given by the length of each symbol's code.
    fn symbol(&mut self, lengths: &[u8]) -> Result<usize> {
        let (mut code, mut first) = (0, 0);
        for length in 1..16 {
            code |= self.take(1)?;
            let mut symbols = (0..lengths.len()).filter(|&s| lengths[s] == length);
            let count = symbols.clone().count();
            if code < first + count {
                return symbols.nth(code - first).ok_or_else(damaged);
            }
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(damaged())
    }
}

fn tables(bits: &mut Bits) -> Result<(Vec<u8>, Vec<u8>)> {
    let (symbols, distances) = (bits.take(5)? + 257, bits.take(5)? + 1);
    let count = bits.take(4)? + 4;
    let mut codes = [0u8; 19];
    for &place in &[16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15][..count] {
        codes[place] = bits.take(3)? as u8;
    }
    let mut all: Vec<u8> = Vec::new();
    while all.len() < symbols + distances {
        let (length, times) = match bits.symbol(&codes)? {
            16 => (*all.last().ok_or_else(damaged)?, 3 + bits.take(2)?),
            17 => (0, 3 + bits.take(3)?),
            18 => (0, 11 + bits.take(7)?),
            length => (length as u8, 1),
        };
        all.extend((0..times).map(|_| length));
    }
    let rest = all.split_off(symbols);
    Ok((all, rest))
}
