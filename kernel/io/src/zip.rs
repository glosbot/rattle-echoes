// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Zip archives, as 3MF files are: writing and reading, stored and compressed (deflate), with checksums. No ZIP64.
//!
//! Every file gets the date 1 January 1980, so the same files give the same bytes. The format is the one of PKWARE's
//! APPNOTE.TXT, version 6.3; the compression is that of RFC 1951.

use crate::{Error, deflate};
use std::collections::{BTreeMap, BTreeSet};

const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
/// 1 January 1980, the first day that zip knows.
const DATE: u16 = 1 << 5 | 1;

/// A file for an archive.
#[derive(Clone, Copy, Debug)]
pub struct File<'a> {
    /// With `/` between folders, at most 65535 bytes.
    pub name: &'a str,
    /// The contents, less than 4 GB.
    pub data: &'a [u8],
    /// Whether to pack it. What does not get smaller by that, such as pictures, can go in as it is.
    pub compressed: bool,
}

/// An archive with these files in this order. An error when a file or the archive is too large (4 GB, 65535 files), when
/// two files have the same name, and for a name that is empty or leads out of the folder into which somebody unpacks the
/// archive: one that begins with `/`, and one with a `..`, a `\\` or a `:`.
pub fn write(files: &[File]) -> Result<Vec<u8>, Error> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    let mut names = BTreeSet::new();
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
        let small = |size: usize| match u32::try_from(size) {
            Ok(size) if size < u32::MAX => Ok(size),
            _ => Err(Error::new(file.name, "too large for a zip archive (4 GB)")),
        };
        let Ok(name_length) = u16::try_from(file.name.len()) else {
            return Err(Error::new(file.name, "the name is too long"));
        };
        let mut head: Vec<u8> = Vec::new();
        // Version 2.0, names in UTF-8, method, time, date
        for value in [20, 0x0800, if file.compressed { 8 } else { 0 }, 0, DATE] {
            head.extend_from_slice(&u16::to_le_bytes(value));
        }
        for value in [checksum(file.data), small(body.len())?, small(file.data.len())?] {
            head.extend_from_slice(&value.to_le_bytes());
        }
        // The length of the name and of further entries
        head.extend_from_slice(&u32::from(name_length).to_le_bytes());

        central.extend_from_slice(&CENTRAL.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&head);
        central.extend_from_slice(&[0; 10]);
        central.extend_from_slice(&small(out.len())?.to_le_bytes());
        central.extend_from_slice(file.name.as_bytes());

        out.extend_from_slice(&LOCAL.to_le_bytes());
        out.extend_from_slice(&head);
        out.extend_from_slice(file.name.as_bytes());
        out.extend_from_slice(body);
    }
    let too_many = |_| Error::new("the archive", "too many files or too large for a zip archive");
    let count = u16::try_from(files.len()).map_err(too_many)?;
    let (size, start) = (u32::try_from(central.len()).map_err(too_many)?, u32::try_from(out.len()).map_err(too_many)?);
    out.extend_from_slice(&central);
    out.extend_from_slice(&END.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&start.to_le_bytes());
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
        let count = number(data, end + 10, 2).ok_or_else(cut)?;
        let mut at = number(data, end + 16, 4).ok_or_else(cut)?;
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            let field = |place: usize, size: usize| number(data, at + place, size).ok_or_else(cut);
            if field(0, 4)? != CENTRAL as usize {
                return Err(wrong("the list of files is damaged"));
            }
            let (name_length, more, comment) = (field(28, 2)?, field(30, 2)?, field(32, 2)?);
            let name = data.get(at + 46..at + 46 + name_length).ok_or_else(cut)?;
            let Ok(name) = std::str::from_utf8(name) else {
                return Err(wrong("a name that is not UTF-8 text"));
            };
            if field(8, 2)? & 1 == 1 {
                return Err(Error::new(name, "this file has a password"));
            }
            let entry = Entry {
                method: field(10, 2)?,
                checksum: field(16, 4)? as u32,
                packed: field(20, 4)?,
                size: field(24, 4)?,
                start: field(42, 4)?,
            };
            if [entry.packed, entry.size, entry.start].contains(&(u32::MAX as usize)) {
                return Err(Error::new(name, "archives of the kind ZIP64 cannot be read"));
            }
            if entries.insert(name.to_string(), entry).is_some() {
                return Err(Error::new(name, "this name is there twice"));
            }
            at += 46 + name_length + more + comment;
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
        let field = |place: usize, size: usize| {
            number(self.data, entry.start + place, size).ok_or_else(|| wrong("the file ends too early"))
        };
        if field(0, 4)? != LOCAL as usize {
            return Err(wrong("the archive is damaged where this file begins"));
        }
        let start = entry.start + 30 + field(26, 2)? + field(28, 2)?;
        let body = self.data.get(start..start + entry.packed).ok_or_else(|| wrong("the file ends too early"))?;
        let data = match entry.method {
            0 if body.len() == entry.size => body.to_vec(),
            0 => return Err(wrong("the archive says two different sizes")),
            8 => deflate::unpack(body, entry.size).map_err(wrong)?,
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

/// A number of 2 or 4 bytes, lowest first.
fn number(data: &[u8], at: usize, size: usize) -> Option<usize> {
    let bytes = data.get(at..at + size)?;
    Some(bytes.iter().rev().fold(0, |sum, &b| sum << 8 | usize::from(b)))
}

/// CRC-32, as zip, gzip and PNG use it.
pub fn checksum(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (n, entry) in (0u32..).zip(&mut table) {
        *entry = (0..8).fold(n, |c, _| if c & 1 == 1 { 0xedb8_8320 ^ c >> 1 } else { c >> 1 });
    }
    !data.iter().fold(!0u32, |c, &b| table[usize::from(c as u8 ^ b)] ^ c >> 8)
}
