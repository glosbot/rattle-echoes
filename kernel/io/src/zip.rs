// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Zip archives, as 3MF files are: writing and reading, stored and compressed (deflate; Deflate64 is read
//! too), with checksums, also the larger kind ZIP64.
//!
//! Every file gets the date 1 January 1980, so the same files give the same bytes. The format is the one of PKWARE's
//! APPNOTE.TXT, version 6.3; the compression is that of RFC 1951.

use crate::{Error, deflate};
use std::collections::{BTreeMap, BTreeSet};

const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
/// The end of the list in ZIP64, and the record before [`END`] that says where it is.
const END64: u32 = 0x0606_4b50;
const LOCATOR64: u32 = 0x0706_4b50;
/// The number of the further entry of a file that holds its large values.
const ZIP64: u16 = 1;
/// What a number of 4 bytes says when the real one is in a ZIP64 record.
const MOVED: u32 = u32::MAX;
/// 1 January 1980, the first day that zip knows.
const DATE: u16 = 1 << 5 | 1;

/// A file for an archive.
#[derive(Clone, Copy, Debug)]
pub struct File<'a> {
    /// With `/` between folders, at most 65535 bytes.
    pub name: &'a str,
    /// The contents.
    pub data: &'a [u8],
    /// Whether to pack it. What does not get smaller by that, such as pictures, can go in as it is.
    pub compressed: bool,
}

/// From which values on a number goes into a ZIP64 record. Only tests set others than [`LIMITS`].
#[derive(Clone, Copy)]
struct Limits {
    /// For sizes and places, in bytes.
    size: u64,
    /// For the number of files.
    count: u64,
}

/// What the fields of 4 and 2 bytes can not hold: their largest value already means that the number is elsewhere.
const LIMITS: Limits = Limits { size: MOVED as u64, count: u16::MAX as u64 };

/// An archive with these files in this order. An error when two files have the same name, when a name is longer than
/// 65535 bytes, and for a name that is empty or leads out of the folder into which somebody unpacks the archive: one
/// that begins with `/`, and one with a `..`, a `\\` or a `:`.
///
/// ZIP64 records are written only where a size or a place reaches 4 GB or there are 65535 files or more, so smaller
/// archives can be read by programs that do not know them.
pub fn write(files: &[File]) -> Result<Vec<u8>, Error> {
    write_within(files, LIMITS)
}

fn write_within(files: &[File], limits: Limits) -> Result<Vec<u8>, Error> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    let mut names = BTreeSet::new();
    // A value for a field of 4 bytes
    let short = |value: u64| if value >= limits.size { MOVED } else { value as u32 };
    for file in files {
        let leads_out = file.name.starts_with('/') || file.name.contains(['\\', ':']);
        if file.name.is_empty() || leads_out || file.name.split('/').any(|folder| folder == "..") {
            return Err(Error::new(file.name, "a name in an archive is not empty and does not lead out of its folder"));
        }
        if !names.insert(file.name) {
            return Err(Error::new(file.name, "this name is there twice"));
        }
        let packed = if file.compressed { Some(deflate::pack(file.data)) } else { None };
        let body = packed.as_deref().unwrap_or(file.data);
        let Ok(name_length) = u16::try_from(file.name.len()) else {
            return Err(Error::new(file.name, "the name is too long"));
        };
        let (size, packed_size, start) = (file.data.len() as u64, body.len() as u64, out.len() as u64);
        let method = if file.compressed { 8 } else { 0 };
        let sum = checksum(file.data);
        // Version, names in UTF-8, method, time, date, checksum, both sizes, the lengths of the name and further entries
        let head = |version: u16, sizes: [u32; 2], extra: &[u8]| {
            let mut head: Vec<u8> = Vec::new();
            for value in [version, 0x0800, method, 0, DATE] {
                head.extend_from_slice(&value.to_le_bytes());
            }
            for value in [sum, sizes[0], sizes[1]] {
                head.extend_from_slice(&value.to_le_bytes());
            }
            head.extend_from_slice(&name_length.to_le_bytes());
            head.extend_from_slice(&(extra.len() as u16).to_le_bytes());
            head
        };
        let further = |values: &[u64]| {
            let mut extra: Vec<u8> = Vec::new();
            if !values.is_empty() {
                extra.extend_from_slice(&ZIP64.to_le_bytes());
                extra.extend_from_slice(&(8 * values.len() as u16).to_le_bytes());
                values.iter().for_each(|value| extra.extend_from_slice(&value.to_le_bytes()));
            }
            extra
        };
        // Before the data, both sizes are moved if one is (APPNOTE 4.5.3); in the list, each value on its own
        let large = size >= limits.size || packed_size >= limits.size;
        let both = [size, packed_size];
        let local_extra = further(&both[..if large { 2 } else { 0 }]);
        let local_sizes = if large { [MOVED, MOVED] } else { [short(packed_size), short(size)] };
        let moved: Vec<u64> = [size, packed_size, start].into_iter().filter(|&value| value >= limits.size).collect();
        let central_extra = further(&moved);
        // 4.5 is the version that knows ZIP64, 2.0 is enough otherwise
        let version = |extra: &[u8]| if extra.is_empty() { 20 } else { 45 };

        central.extend_from_slice(&CENTRAL.to_le_bytes());
        central.extend_from_slice(&u16::to_le_bytes(version(&central_extra)));
        central.extend(head(version(&central_extra), [short(packed_size), short(size)], &central_extra));
        // No comment, first disk, no attributes
        central.extend_from_slice(&[0; 10]);
        central.extend_from_slice(&short(start).to_le_bytes());
        central.extend_from_slice(file.name.as_bytes());
        central.extend(central_extra);

        out.extend_from_slice(&LOCAL.to_le_bytes());
        out.extend(head(version(&local_extra), local_sizes, &local_extra));
        out.extend_from_slice(file.name.as_bytes());
        out.extend(local_extra);
        out.extend_from_slice(body);
    }
    let (count, size, start) = (files.len() as u64, central.len() as u64, out.len() as u64);
    out.extend_from_slice(&central);
    if count >= limits.count || size >= limits.size || start >= limits.size {
        let record = out.len() as u64;
        out.extend_from_slice(&END64.to_le_bytes());
        // The length of the rest, the versions, the number of this disk and of the one with the list
        out.extend_from_slice(&44u64.to_le_bytes());
        out.extend_from_slice(&[45, 0, 45, 0]);
        out.extend_from_slice(&[0; 8]);
        for value in [count, count, size, start] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&LOCATOR64.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&record.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
    }
    let count = if count >= limits.count { u16::MAX } else { count as u16 };
    out.extend_from_slice(&END.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&short(size).to_le_bytes());
    out.extend_from_slice(&short(start).to_le_bytes());
    out.extend_from_slice(&[0; 2]);
    Ok(out)
}

/// An archive to read from.
#[derive(Clone, Debug)]
pub struct Archive<'a> {
    data: &'a [u8],
    entries: BTreeMap<String, Entry>,
}

#[derive(Clone, Debug)]
struct Entry {
    method: usize,
    checksum: u32,
    packed: usize,
    size: usize,
    start: usize,
}

impl<'a> Archive<'a> {
    /// Reads the list of files. Their contents are checked when they are read.
    pub fn open(data: &'a [u8]) -> Result<Archive<'a>, Error> {
        let wrong = |message: &str| Error::new("the archive", message);
        let cut = || wrong("the file ends too early");
        // The list is at the end, before a comment of any length
        let last = data.len().checked_sub(22).ok_or_else(|| wrong("this is not a zip archive"))?;
        let end = (last.saturating_sub(65535)..=last).rev().find(|&at| number(data, at, 4) == Some(END as usize));
        let end = end.ok_or_else(|| wrong("this is not a zip archive"))?;
        let mut count = number(data, end + 10, 2).ok_or_else(cut)?;
        let mut at = number(data, end + 16, 4).ok_or_else(cut)?;
        // Where a number does not fit, the field has its largest value and a record before the end holds the number
        let (many, far) = (count == usize::from(u16::MAX), at == MOVED as usize);
        let locator = end.checked_sub(20).filter(|&at| number(data, at, 4) == Some(LOCATOR64 as usize));
        if let Some(locator) = locator.filter(|_| many || far) {
            let record = number(data, locator + 8, 8).ok_or_else(cut)?;
            if number(data, record, 4) != Some(END64 as usize) {
                return Err(wrong("the end of the list of files is damaged"));
            }
            let field = |place: usize| record.checked_add(place).and_then(|at| number(data, at, 8)).ok_or_else(cut);
            if many {
                count = field(32)?;
            }
            if far {
                at = field(48)?;
            }
        }
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            let field =
                |place: usize, size: usize| at.checked_add(place).and_then(|at| number(data, at, size)).ok_or_else(cut);
            if field(0, 4)? != CENTRAL as usize {
                return Err(wrong("the list of files is damaged"));
            }
            let (name_length, more, comment) = (field(28, 2)?, field(30, 2)?, field(32, 2)?);
            // `at` lies within the data, and the three lengths are below 2^16 each
            let name_end = at + 46 + name_length;
            let name = data.get(at + 46..name_end).ok_or_else(cut)?;
            let Ok(name) = std::str::from_utf8(name) else {
                return Err(wrong("a name that is not UTF-8 text"));
            };
            if field(8, 2)? & 1 == 1 {
                return Err(Error::new(name, "this file has a password"));
            }
            let mut entry = Entry {
                method: field(10, 2)?,
                checksum: field(16, 4)? as u32,
                packed: field(20, 4)?,
                size: field(24, 4)?,
                start: field(42, 4)?,
            };
            let extra = data.get(name_end..name_end + more).ok_or_else(cut)?;
            let mut large = further(extra, usize::from(ZIP64)).unwrap_or_default();
            // Only the values that did not fit are there, in this order (APPNOTE 4.5.3)
            for value in [&mut entry.size, &mut entry.packed, &mut entry.start] {
                if *value == MOVED as usize {
                    let (number_of_8, rest) = large
                        .split_first_chunk()
                        .ok_or_else(|| Error::new(name, "its size or its place in the archive is missing"))?;
                    let number_of_8 = usize::try_from(u64::from_le_bytes(*number_of_8));
                    *value = number_of_8.map_err(|_| Error::new(name, "too large for this computer"))?;
                    large = rest;
                }
            }
            if entries.insert(name.to_string(), entry).is_some() {
                return Err(Error::new(name, "this name is there twice"));
            }
            at = name_end + more + comment;
        }
        Ok(Archive { data, entries })
    }

    /// The names of all files, in the order of the alphabet.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// The contents of one file. `most` is how many bytes the caller is ready to take: a small archive can say that it
    /// holds gigabytes.
    pub fn read(&self, name: &str, most: usize) -> Result<Vec<u8>, Error> {
        let wrong = |message: &str| Error::new(name, message);
        let entry = self.entries.get(name).ok_or_else(|| wrong("the archive has no such file"))?;
        if entry.size > most {
            return Err(wrong(&format!("this file has {} bytes, more than the {most} allowed", entry.size)));
        }
        let early = || wrong("the file ends too early");
        let field = |place: usize, size: usize| {
            entry.start.checked_add(place).and_then(|at| number(self.data, at, size)).ok_or_else(early)
        };
        if field(0, 4)? != LOCAL as usize {
            return Err(wrong("the archive is damaged where this file begins"));
        }
        // `entry.start` lies within the data here, and the two lengths are below 2^16
        let start = entry.start + 30 + field(26, 2)? + field(28, 2)?;
        let end = start.checked_add(entry.packed).ok_or_else(early)?;
        let body = self.data.get(start..end).ok_or_else(early)?;
        let data = match entry.method {
            0 if body.len() == entry.size => body.to_vec(),
            0 => return Err(wrong("the archive says two different sizes")),
            8 => deflate::unpack(body, entry.size).map_err(wrong)?,
            9 => deflate::unpack64(body, entry.size).map_err(wrong)?,
            other => {
                return Err(wrong(&format!("the compression method {other} cannot be read")));
            }
        };
        if checksum(&data) == entry.checksum {
            Ok(data)
        } else {
            Err(wrong("the checksum is wrong: the file is damaged"))
        }
    }
}

/// A number of 2, 4 or 8 bytes, lowest first. `None` when it is not there, or too large for this computer.
fn number(data: &[u8], at: usize, size: usize) -> Option<usize> {
    let bytes = data.get(at..at.checked_add(size)?)?;
    usize::try_from(bytes.iter().rev().fold(0u64, |sum, &b| sum << 8 | u64::from(b))).ok()
}

/// The contents of the further entry of a file with this number, if it has one: each is a number, a length and so many
/// bytes.
fn further(mut extra: &[u8], wanted: usize) -> Option<&[u8]> {
    while let (Some(id), Some(length)) = (number(extra, 0, 2), number(extra, 2, 2)) {
        let body = extra.get(4..4 + length)?;
        if id == wanted {
            return Some(body);
        }
        extra = &extra[4 + length..];
    }
    None
}

/// How many bytes the checksum takes in one step.
const STRIDE: usize = 16;

/// For the checksum: the first table says what one byte does to it, table `n` what a byte does that has `n` more bytes
/// behind it. So a step can look up [`STRIDE`] bytes at once ("slicing by 16").
static TABLES: [[u32; 256]; STRIDE] = tables();

const fn tables() -> [[u32; 256]; STRIDE] {
    let mut tables = [[0u32; 256]; STRIDE];
    // `for` cannot be used in a `const fn`
    let mut byte = 0;
    while byte < 256 {
        let mut value = byte as u32;
        let mut bit = 0;
        while bit < 8 {
            value = if value & 1 == 1 { 0xedb8_8320 ^ (value >> 1) } else { value >> 1 };
            bit += 1;
        }
        tables[0][byte] = value;
        byte += 1;
    }
    let mut table = 1;
    while table < STRIDE {
        byte = 0;
        while byte < 256 {
            let value = tables[table - 1][byte];
            tables[table][byte] = (value >> 8) ^ tables[0][(value & 255) as usize];
            byte += 1;
        }
        table += 1;
    }
    tables
}

/// CRC-32, as zip, gzip and PNG use it.
pub fn checksum(data: &[u8]) -> u32 {
    let (steps, rest) = data.as_chunks::<STRIDE>();
    let mut sum = !0u32;
    for step in steps {
        let mut bytes = *step;
        for (byte, held) in bytes.iter_mut().zip(sum.to_le_bytes()) {
            *byte ^= held;
        }
        sum = 0;
        for (table, &byte) in TABLES.iter().rev().zip(&bytes) {
            sum ^= table[usize::from(byte)];
        }
    }
    !rest.iter().fold(sum, |sum, &byte| TABLES[0][usize::from(sum as u8 ^ byte)] ^ (sum >> 8))
}

#[cfg(test)]
mod tests {
    use super::{Archive, File, LIMITS, Limits, write, write_within};

    const FILES: [File; 3] = [
        File { name: "a", data: b"one", compressed: false },
        File { name: "b", data: &[7; 500], compressed: true },
        File { name: "c", data: b"", compressed: false },
    ];

    fn read_back(data: &[u8]) {
        let archive = Archive::open(data).unwrap();
        assert_eq!(archive.names().collect::<Vec<_>>(), ["a", "b", "c"]);
        for file in FILES {
            assert_eq!(archive.read(file.name, 500).unwrap(), file.data);
        }
    }

    /// With limits that a small archive reaches, what would need gigabytes can be tried: every value moved, only the
    /// larger sizes, only the places, only the number of files.
    #[test]
    fn zip64_records() {
        let plain = write(&FILES).unwrap();
        let all = write_within(&FILES, Limits { size: 0, count: 0 }).unwrap();
        // 20 and 28 more bytes for each file, and a record of 56 with its locator of 20
        assert_eq!(all.len(), plain.len() + 3 * (20 + 28) + 56 + 20);
        read_back(&all);
        // As APPNOTE 4.3.7 and 4.5.3 lay out the head of the first file: version 4.5, both sizes moved, the entry 1
        assert_eq!(all[4..6], [45, 0]);
        assert_eq!(all[18..26], [0xff; 8]);
        assert_eq!(all[31..35], [1, 0, 16, 0]);
        assert_eq!(all[35..43], 3u64.to_le_bytes());
        for limits in [Limits { size: 4, ..LIMITS }, Limits { size: 100, ..LIMITS }, Limits { count: 3, ..LIMITS }] {
            read_back(&write_within(&FILES, limits).unwrap());
        }
        assert_eq!(write_within(&FILES, Limits { size: 1 << 20, count: 4 }).unwrap(), plain);
        // Without the further entry of a moved value there is nothing to read
        let mut damaged = all.clone();
        let entry = damaged.windows(4).position(|four| four == b"PK\x01\x02").unwrap();
        damaged[entry + 47] = 9;
        let error = Archive::open(&damaged).unwrap_err().to_string();
        assert_eq!(error, "a: its size or its place in the archive is missing");
        // Every cut and every byte changed: an answer, never a panic
        for end in 0..all.len() {
            _ = Archive::open(&all[..end]);
        }
        for at in 0..all.len() {
            for value in [0, 1, 0x7f, 0xff] {
                let mut copy = all.clone();
                copy[at] = value;
                if let Ok(archive) = Archive::open(&copy) {
                    archive.names().for_each(|name| _ = archive.read(name, 1 << 20));
                }
            }
        }
    }
}
