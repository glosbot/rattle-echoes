// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Unpacking, driven by tables: the next bits of the data are looked up at once, not one by one.

use super::{DISTANCES, END, FAR_DISTANCES, LENGTHS, ORDER};

const EARLY: &str = "the data end too early";
const TOO_MANY: &str = "more data than the file says";
const NO_CODE: &str = "a code that does not exist";

/// The longest code that there can be.
const LONGEST_CODE: usize = 15;
/// How many bits the first table of the codes for bytes and lengths is looked up with. Longer codes are rare and go
/// through a second table. A larger first table costs more to build for every block than it saves.
const FIRST: u32 = 11;
/// The same for distances, of which there are far fewer.
const FIRST_DISTANCE: u32 = 8;

// An entry of a table is one number: the bits of the code (bits 0 to 3), what it is (4 to 7), how many more bits follow
// it (8 to 12), and from bit 16 on the byte, the first length or distance, or where the second table begins.
const LITERAL: u32 = 0;
const BASE: u32 = 1 << 4;
const STOP: u32 = 2 << 4;
/// A symbol that the codes can name but the standard has no meaning for.
const ABSENT: u32 = 3 << 4;
/// The code goes on in a second table; the entry holds its place and its bits.
const SECOND: u32 = 4 << 4;
/// Bits that begin no code.
const NOTHING: u32 = 5 << 4;
const KIND: u32 = 15 << 4;

/// Which of the two ways of compression the data have.
#[derive(Clone, Copy, PartialEq)]
enum Form {
    /// RFC 1951: repeats from at most 32 kB back.
    Plain,
    /// Deflate64, method 9 of zip (APPNOTE.TXT calls it enhanced deflating): repeats from 64 kB back, so two more codes
    /// of distances with 14 more bits, and the last code of a length is 3 and 16 more bits instead of always 258.
    Long,
}

/// What a symbol means, without the length of its code.
#[derive(Clone, Copy)]
enum Meaning {
    /// Bytes, the end of a block, and lengths.
    Lengths,
    /// Distances.
    Distances,
    /// The lengths of the codes of the other two.
    CodeLengths,
}

impl Meaning {
    fn entry(self, symbol: usize, form: Form) -> u32 {
        let base = |(first, more): (u16, u8)| BASE | u32::from(more) << 8 | u32::from(first) << 16;
        match self {
            Meaning::CodeLengths => LITERAL | (symbol as u32) << 16,
            Meaning::Lengths if symbol < END => LITERAL | (symbol as u32) << 16,
            Meaning::Lengths if symbol == END => STOP,
            Meaning::Lengths if symbol == 285 && form == Form::Long => base((3, 16)),
            Meaning::Lengths => LENGTHS.get(symbol - END - 1).map_or(ABSENT, |&length| base(length)),
            Meaning::Distances if symbol >= 30 && form == Form::Long => {
                FAR_DISTANCES.get(symbol - 30).map_or(ABSENT, |&distance| base(distance))
            }
            Meaning::Distances => DISTANCES.get(symbol).map_or(ABSENT, |&distance| base(distance)),
        }
    }
}

/// The codes of one kind as a table that the next bits of the data are the place in.
#[derive(Default)]
struct Table {
    /// The first table, and behind it the second ones.
    entries: Vec<u32>,
    /// How many bits the first table is looked up with.
    first: u32,
}

impl Table {
    /// Fills the table for codes by symbol: how many bits each one has, 0 for a symbol that does not occur. The codes
    /// are those of the standard, in the order of their lengths and then of their symbols.
    fn fill(&mut self, lengths: &[u8], meaning: Meaning, form: Form, most_first: u32) -> Result<(), &'static str> {
        let mut count = [0u32; LONGEST_CODE + 1];
        for &length in lengths {
            count[usize::from(length)] += 1;
        }
        count[0] = 0;
        let mut free = 1i32;
        for &n in &count[1..] {
            free = free * 2 - n as i32;
            if free < 0 {
                return Err("more codes than there can be");
            }
        }
        // Only a single code may leave others unused
        if free > 0 && count.iter().sum::<u32>() > 1 {
            return Err("codes that lead nowhere");
        }
        let longest = count.iter().rposition(|&n| n > 0).unwrap_or(0) as u32;
        self.first = longest.clamp(1, most_first);
        let size = 1usize << self.first;
        self.entries.clear();
        self.entries.resize(size, NOTHING);
        // The first code of each length
        let mut next = [0u32; LONGEST_CODE + 1];
        for length in 1..=LONGEST_CODE {
            next[length] = (next[length - 1] + count[length - 1]) << 1;
        }
        // Codes come into the data with their first bit lowest
        let mut reversed = |length: u32| {
            let code = next[length as usize];
            next[length as usize] += 1;
            (code.reverse_bits() >> (32 - length)) as usize
        };
        let mut long: Vec<(usize, u32, usize)> = Vec::new();
        for (symbol, &length) in lengths.iter().enumerate() {
            let length = u32::from(length);
            if length == 0 {
                continue;
            }
            let code = reversed(length);
            if length > self.first {
                long.push((code, length, symbol));
                continue;
            }
            let entry = meaning.entry(symbol, form) | length;
            self.entries[code..size].iter_mut().step_by(1 << length).for_each(|place| *place = entry);
        }
        // A second table for each beginning, as large as its longest code needs
        for &(code, length, _) in &long {
            let place = &mut self.entries[code & (size - 1)];
            let bits = (length - self.first).max(*place >> 8 & 31);
            *place = SECOND | bits << 8;
        }
        for &(code, length, symbol) in &long {
            let beginning = code & (size - 1);
            let mut head = self.entries[beginning];
            let bits = head >> 8 & 31;
            if head >> 16 == 0 {
                head |= (self.entries.len() as u32) << 16;
                self.entries[beginning] = head;
                self.entries.resize(self.entries.len() + (1 << bits), NOTHING);
            }
            let start = (head >> 16) as usize;
            let entry = meaning.entry(symbol, form) | length;
            let second = &mut self.entries[start..start + (1 << bits)];
            second[code >> self.first..]
                .iter_mut()
                .step_by(1 << (length - self.first))
                .for_each(|place| *place = entry);
        }
        Ok(())
    }
}

/// The bits of the data, the next one lowest.
struct Bits<'a> {
    data: &'a [u8],
    /// The first byte that is not yet held.
    at: usize,
    /// The held bits. Above the first `count` there may be some of the bytes that come next, never anything else.
    held: u64,
    count: u32,
}

impl Bits<'_> {
    /// Holds 56 bits or more, or all that are left.
    #[inline]
    fn fill(&mut self) {
        if let Some(next) = self.data.get(self.at..).and_then(<[u8]>::first_chunk::<8>) {
            self.held |= u64::from_le_bytes(*next) << self.count;
            self.at += ((63 - self.count) >> 3) as usize;
            self.count |= 56;
        } else {
            while self.count <= 56 {
                let Some(&byte) = self.data.get(self.at) else { break };
                self.held |= u64::from(byte) << self.count;
                self.at += 1;
                self.count += 8;
            }
        }
    }

    /// Drops bits that have been looked at.
    #[inline]
    fn drop_bits(&mut self, count: u32) -> Result<(), &'static str> {
        self.count = self.count.checked_sub(count).ok_or(EARLY)?;
        self.held >>= count;
        Ok(())
    }

    /// The next `count` bits, at most 32.
    #[inline]
    fn take(&mut self, count: u32) -> Result<u32, &'static str> {
        if self.count < count {
            self.fill();
        }
        let result = self.held & ((1 << count) - 1);
        self.drop_bits(count)?;
        Ok(result as u32)
    }

    /// The entry of the next code, whose bits are dropped.
    #[inline]
    fn symbol(&mut self, table: &Table) -> Result<u32, &'static str> {
        if self.count < LONGEST_CODE as u32 {
            self.fill();
        }
        let mut entry = table.entries[self.held as usize & ((1 << table.first) - 1)];
        if entry & KIND == SECOND {
            let more = self.held >> table.first & ((1 << (entry >> 8 & 31)) - 1);
            entry = table.entries[(entry >> 16) as usize + more as usize];
        }
        if entry & KIND == NOTHING {
            return Err(if self.count < LONGEST_CODE as u32 { EARLY } else { NO_CODE });
        }
        self.drop_bits(entry & 15)?;
        Ok(entry)
    }

    /// Goes on with the next whole byte and gives its place.
    fn align(&mut self) -> usize {
        let at = self.at - (self.count / 8) as usize;
        (self.held, self.count) = (0, 0);
        at
    }
}

/// The result so far. It grows with what is found, never to what the file claims before there is that much.
struct Out {
    bytes: Vec<u8>,
    /// How many bytes there have to be in the end.
    size: usize,
}

impl Out {
    /// Makes room for this many more bytes, if the file may have them.
    #[inline]
    fn room(&mut self, more: usize) -> Result<(), &'static str> {
        let length = self.bytes.len();
        if more > self.size - length {
            return Err(TOO_MANY);
        }
        if more > self.bytes.capacity() - length {
            // Twice as much as now, but never more than there have to be in the end
            let wanted = self.bytes.capacity().saturating_mul(2).max(length + more).min(self.size);
            self.bytes.reserve_exact(wanted - length);
        }
        Ok(())
    }

    /// Repeats `length` bytes from `distance` back. The piece can reach into itself.
    #[inline]
    fn repeat(&mut self, distance: usize, length: usize) -> Result<(), &'static str> {
        let from = self.bytes.len().checked_sub(distance).ok_or("a repeat from before the beginning")?;
        self.room(length)?;
        if distance == 1 {
            let byte = self.bytes[from];
            self.bytes.resize(self.bytes.len() + length, byte);
            return Ok(());
        }
        // What has been added repeats with the same distance, so each turn can copy twice as much
        let mut left = length;
        while left > 0 {
            let piece = left.min(self.bytes.len() - from);
            self.bytes.extend_from_within(from..from + piece);
            left -= piece;
        }
        Ok(())
    }
}

/// Unpacks data that must have exactly `size` bytes then. More of them end it at once, so nothing grows without end.
pub fn unpack(data: &[u8], size: usize) -> Result<Vec<u8>, &'static str> {
    unpack_as(Form::Plain, data, size)
}

/// The same for Deflate64.
pub fn unpack64(data: &[u8], size: usize) -> Result<Vec<u8>, &'static str> {
    unpack_as(Form::Long, data, size)
}

fn unpack_as(form: Form, data: &[u8], size: usize) -> Result<Vec<u8>, &'static str> {
    let mut bits = Bits { data, at: 0, held: 0, count: 0 };
    // Most data grow by less than this; the rest grows as it comes
    let mut out = Out { bytes: Vec::with_capacity(size.min(data.len().saturating_mul(4))), size };
    let (mut codes, mut distances) = (Table::default(), Table::default());
    // The fixed codes are the same every time, so they are built once: a file can have millions of tiny blocks
    let mut fixed_tables: Option<(Table, Table)> = None;
    loop {
        let last = bits.take(1)? == 1;
        match bits.take(2)? {
            0 => stored(&mut bits, &mut out)?,
            1 => {
                if fixed_tables.is_none() {
                    let (mut codes, mut distances) = (Table::default(), Table::default());
                    codes.fill(&fixed(), Meaning::Lengths, form, FIRST)?;
                    distances.fill(&[5; 32], Meaning::Distances, form, FIRST_DISTANCE)?;
                    fixed_tables = Some((codes, distances));
                }
                if let Some((codes, distances)) = &fixed_tables {
                    block(&mut bits, &mut out, codes, distances)?;
                }
            }
            2 => {
                tables(&mut bits, form, &mut codes, &mut distances)?;
                block(&mut bits, &mut out, &codes, &distances)?;
            }
            _ => return Err("a block of an unknown kind"),
        }
        if last {
            break;
        }
    }
    if out.bytes.len() == size { Ok(out.bytes) } else { Err("less data than the file says") }
}

/// A block as it is, from the next whole byte on.
fn stored(bits: &mut Bits, out: &mut Out) -> Result<(), &'static str> {
    let at = bits.align();
    let head = bits.data.get(at..at + 4).ok_or(EARLY)?;
    let length = usize::from(u16::from_le_bytes([head[0], head[1]]));
    if length != usize::from(!u16::from_le_bytes([head[2], head[3]])) {
        return Err("a block with a wrong length");
    }
    let piece = bits.data.get(at + 4..at + 4 + length).ok_or(EARLY)?;
    out.room(length)?;
    out.bytes.extend_from_slice(piece);
    bits.at = at + 4 + length;
    Ok(())
}

/// The bytes and repeats of a block with codes, up to its end.
fn block(bits: &mut Bits, out: &mut Out, codes: &Table, distances: &Table) -> Result<(), &'static str> {
    loop {
        bits.fill();
        let entry = bits.symbol(codes)?;
        match entry & KIND {
            LITERAL => {
                out.room(1)?;
                out.bytes.push((entry >> 16) as u8);
            }
            BASE => {
                let length = (entry >> 16) as usize + bits.take(entry >> 8 & 31)? as usize;
                let entry = bits.symbol(distances)?;
                if entry & KIND != BASE {
                    return Err("a distance that does not exist");
                }
                let distance = (entry >> 16) as usize + bits.take(entry >> 8 & 31)? as usize;
                out.repeat(distance, length)?;
            }
            STOP => return Ok(()),
            _ => return Err("a length that does not exist"),
        }
    }
}

fn fixed() -> Vec<u8> {
    [[8; 144].as_slice(), &[9; 112], &[7; 24], &[8; 8]].concat()
}

/// The codes that a block brings along.
fn tables(bits: &mut Bits, form: Form, codes: &mut Table, distances: &mut Table) -> Result<(), &'static str> {
    let (symbols, places) = (bits.take(5)? as usize + 257, bits.take(5)? as usize + 1);
    let count = bits.take(4)? as usize + 4;
    let most_places = if form == Form::Long { 32 } else { 30 };
    if symbols > 286 || places > most_places {
        return Err("too many codes");
    }
    let mut lengths = [0u8; 19];
    for &place in &ORDER[..count] {
        lengths[place] = bits.take(3)? as u8;
    }
    // Their codes are at most 7 bits long, so one table holds them all
    codes.fill(&lengths, Meaning::CodeLengths, form, 7)?;
    let mut lengths: Vec<u8> = Vec::with_capacity(symbols + places);
    while lengths.len() < symbols + places {
        let (length, times) = match bits.symbol(codes)? >> 16 {
            16 => (*lengths.last().ok_or("a repeat without a beginning")?, 3 + bits.take(2)?),
            17 => (0, 3 + bits.take(3)?),
            18 => (0, 11 + bits.take(7)?),
            length => (length as u8, 1),
        };
        lengths.extend((0..times).map(|_| length));
    }
    if lengths.len() > symbols + places || lengths[END] == 0 {
        return Err("wrong lengths of codes");
    }
    codes.fill(&lengths[..symbols], Meaning::Lengths, form, FIRST)?;
    distances.fill(&lengths[symbols..], Meaning::Distances, form, FIRST_DISTANCE)
}
