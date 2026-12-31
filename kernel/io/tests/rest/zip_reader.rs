// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A reader of zip archives of our own, for the tests only: it shares no code with `io::zip`. PKWARE APPNOTE 6.3 and
//! RFC 1951; checks the CRC-32 of every file, that the two headers of a file say the same, and that nothing is left over.

/// The names and contents of all files, in the order of the archive.
pub fn read(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let end = data.len().checked_sub(22).ok_or("zip: too short")?;
    if number(data, end, 4)? != 0x0605_4b50 || number(data, end + 20, 2)? != 0 {
        return Err("zip: no end record at the end".into());
    }
    let count = number(data, end + 10, 2)?;
    let (size, mut at) = (number(data, end + 12, 4)?, number(data, end + 16, 4)?);
    if at + size != end || number(data, end + 8, 2)? != count {
        return Err("zip: the list of files does not reach the end record".into());
    }
    let mut next = 0;
    let mut files = Vec::new();
    for _ in 0..count {
        if number(data, at, 4)? != 0x0201_4b50 {
            return Err("zip: a damaged entry of the list".into());
        }
        let method = number(data, at + 10, 2)?;
        let (crc, packed, full) = (number(data, at + 16, 4)?, number(data, at + 20, 4)?, number(data, at + 24, 4)?);
        let length = number(data, at + 28, 2)?;
        let start = number(data, at + 42, 4)?;
        let name = data.get(at + 46..at + 46 + length).ok_or("zip: a name ends early")?;
        let name = std::str::from_utf8(name).map_err(|_| "zip: a name that is not UTF-8")?.to_string();
        at += 46 + length + number(data, at + 30, 2)? + number(data, at + 32, 2)?;
        // The local header of the file says the same, and the files follow each other without a gap.
        if start != next || number(data, start, 4)? != 0x0403_4b50 {
            return Err(format!("zip: {name} is not where the list says"));
        }
        let same = [(8, 2, method), (14, 4, crc), (18, 4, packed), (22, 4, full), (26, 2, length)];
        for (place, width, value) in same {
            if number(data, start + place, width)? != value {
                return Err(format!("zip: the headers of {name} disagree"));
            }
        }
        let from = start + 30 + length + number(data, start + 28, 2)?;
        let body = data.get(from..from + packed).ok_or("zip: contents end early")?;
        next = from + packed;
        let content = match method {
            0 => body.to_vec(),
            8 => inflate(body)?,
            other => return Err(format!("zip: method {other}")),
        };
        if content.len() != full || crc32(&content) != crc {
            return Err(format!("zip: the size or checksum of {name} is wrong"));
        }
        files.push((name, content));
    }
    if next != end - size {
        return Err("zip: bytes between the files and the list".into());
    }
    Ok(files)
}

fn number(data: &[u8], at: usize, size: usize) -> Result<usize, String> {
    let bytes = data.get(at..at + size).ok_or("zip: ends early")?;
    Ok(bytes.iter().rev().fold(0, |sum, &b| sum * 256 + usize::from(b)))
}

pub fn crc32(data: &[u8]) -> usize {
    let mut c = 0xffff_ffffu32;
    for &byte in data {
        c ^= u32::from(byte);
        for _ in 0..8 {
            c = if c & 1 == 1 { (c >> 1) ^ 0xedb8_8320 } else { c >> 1 };
        }
    }
    !c as usize
}

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, count: usize) -> Result<usize, String> {
        let mut value = 0;
        for i in 0..count {
            let byte = self.data.get(self.at / 8).ok_or("deflate: ends early")?;
            value |= usize::from(byte >> (self.at % 8) & 1) << i;
            self.at += 1;
        }
        Ok(value)
    }

    /// A symbol of a code given by the lengths of its codes, read bit by bit.
    fn symbol(&mut self, lengths: &[usize]) -> Result<usize, String> {
        let (mut code, mut first) = (0, 0);
        for length in 1..16 {
            code += self.take(1)?;
            let mut count = 0;
            for (symbol, &l) in lengths.iter().enumerate() {
                if l == length {
                    if code - first == count {
                        return Ok(symbol);
                    }
                    count += 1;
                }
            }
            first = (first + count) * 2;
            code *= 2;
        }
        Err("deflate: a code that does not exist".into())
    }
}

fn inflate(data: &[u8]) -> Result<Vec<u8>, String> {
    const LENGTH: [usize; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227,
        258,
    ];
    const DISTANCE: [usize; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097,
        6145, 8193, 12289, 16385, 24577,
    ];
    let mut bits = Bits { data, at: 0 };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = bits.take(1)? == 1;
        let kind = bits.take(2)?;
        if kind == 0 {
            bits.at = bits.at.next_multiple_of(8);
            let (length, check) = (bits.take(16)?, bits.take(16)?);
            if length ^ check != 0xffff {
                return Err("deflate: a wrong length".into());
            }
            for _ in 0..length {
                out.push(bits.take(8)? as u8);
            }
        } else {
            let (symbols, distances) = if kind == 1 {
                let mut l = vec![8; 288];
                l[144..256].fill(9);
                l[256..280].fill(7);
                (l, vec![5; 30])
            } else if kind == 2 {
                let (n, m, k) = (bits.take(5)? + 257, bits.take(5)? + 1, bits.take(4)? + 4);
                let mut small = [0; 19];
                for &i in &[16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15][..k] {
                    small[i] = bits.take(3)?;
                }
                let mut all = Vec::new();
                while all.len() < n + m {
                    let (value, times) = match bits.symbol(&small)? {
                        16 => (*all.last().ok_or("deflate: nothing to repeat")?, bits.take(2)? + 3),
                        17 => (0, bits.take(3)? + 3),
                        18 => (0, bits.take(7)? + 11),
                        v => (v, 1),
                    };
                    all.resize(all.len() + times, value);
                }
                let d = all.split_off(n);
                (all, d)
            } else {
                return Err("deflate: a block of an unknown kind".into());
            };
            loop {
                let s = bits.symbol(&symbols)?;
                if s == 256 {
                    break;
                }
                if s < 256 {
                    out.push(s as u8);
                    continue;
                }
                let i = s - 257;
                let extra = if i < 8 || i == 28 { 0 } else { i / 4 - 1 };
                let length = LENGTH.get(i).ok_or("deflate: a wrong length code")? + bits.take(extra)?;
                let j = bits.symbol(&distances)?;
                let extra = if j < 4 { 0 } else { j / 2 - 1 };
                let back = DISTANCE.get(j).ok_or("deflate: a wrong distance code")? + bits.take(extra)?;
                let from = out.len().checked_sub(back).ok_or("deflate: back before the beginning")?;
                for k in from..from + length {
                    out.push(out[k]);
                }
            }
        }
        if last {
            // Only the bits that fill the last byte may be left.
            if bits.at.div_ceil(8) != data.len() {
                return Err("deflate: something follows the last block".into());
            }
            return Ok(out);
        }
    }
}
