// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `.usdz`: a zip archive in which nothing is compressed and the data of every file begins at a multiple of 64 bytes, so
//! that a program can use the file as it lies in memory.

use crate::{Error, zip};
use std::collections::BTreeSet;

/// Where the data of a file may begin.
const STEP: usize = 64;
/// The kind of a further entry in a zip file that readers do not know and pass over. It only takes up room.
const FILLER: u16 = 0x1986;
/// 1 January 1980, the first day that zip knows.
const DATE: u16 = 1 << 5 | 1;

/// A file for a `.usdz` archive.
#[derive(Clone, Copy, Debug)]
pub struct File<'a> {
    /// With `/` between folders.
    pub name: &'a str,
    /// The contents.
    pub data: &'a [u8],
}

/// An archive as `.usdz` wants it. Programs open the first file, so that one is the scene, and the others are what it
/// names, such as pictures.
///
/// An error when there is no file or the first one is no USD file, for a kind of file that the format does not allow, for
/// a name that is there twice, is empty or leads out of the archive, and above 4 GB or 65,535 files.
pub fn pack(files: &[File]) -> Result<Vec<u8>, Error> {
    check(files)?;
    let large = |name: &str| Error::new(name, "too large for a usdz file (4 GB, 65,535 files)");
    let (mut out, mut list): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
    for file in files {
        let small =
            |size: usize| u32::try_from(size).ok().filter(|&size| size < u32::MAX).ok_or_else(|| large(file.name));
        let name = file.name.as_bytes();
        let name_length = u16::try_from(name.len()).map_err(|_| Error::new(file.name, "the name is too long"))?;
        // Room up to the next multiple; an entry of its own takes four bytes at least
        let begin = out.len() + 30 + name.len();
        let mut room = begin.next_multiple_of(STEP) - begin;
        if (1..4).contains(&room) {
            room += STEP;
        }
        let mut head: Vec<u8> = Vec::new();
        // Version 1.0, names in UTF-8, stored, time, date
        for value in [10, 0x0800, 0, 0, DATE] {
            head.extend_from_slice(&u16::to_le_bytes(value));
        }
        let size = small(file.data.len())?;
        for value in [zip::checksum(file.data), size, size] {
            head.extend_from_slice(&value.to_le_bytes());
        }
        head.extend_from_slice(&name_length.to_le_bytes());

        list.extend_from_slice(b"PK\x01\x02");
        list.extend_from_slice(&10u16.to_le_bytes());
        list.extend_from_slice(&head);
        // No further entries, no comment, one disk, nothing to say about the kind of file
        list.extend_from_slice(&[0; 12]);
        list.extend_from_slice(&small(out.len())?.to_le_bytes());
        list.extend_from_slice(name);

        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&head);
        out.extend_from_slice(&(room as u16).to_le_bytes());
        out.extend_from_slice(name);
        if room > 0 {
            out.extend_from_slice(&FILLER.to_le_bytes());
            out.extend_from_slice(&(room as u16 - 4).to_le_bytes());
            out.resize(out.len() + room - 4, 0);
        }
        out.extend_from_slice(file.data);
    }
    let whole = |size: usize| u32::try_from(size).map_err(|_| large("the archive"));
    let count =
        u16::try_from(files.len()).ok().filter(|&count| count < u16::MAX).ok_or_else(|| large("the archive"))?;
    let (size, start) = (whole(list.len())?, whole(out.len())?);
    out.extend_from_slice(&list);
    out.extend_from_slice(b"PK\x05\x06\0\0\0\0");
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&start.to_le_bytes());
    out.extend_from_slice(&[0; 2]);
    Ok(out)
}

/// The kinds of files that the specification lists for the inside of a `.usdz`, those of USD first.
const KINDS: [&str; 11] = ["usda", "usdc", "usd", "png", "jpg", "jpeg", "exr", "avif", "m4a", "mp3", "wav"];

fn check(files: &[File]) -> Result<(), Error> {
    let kind = |name: &str| {
        let end = name.rsplit_once('.').map_or("", |(_, end)| end).to_ascii_lowercase();
        KINDS.iter().position(|kind| **kind == end)
    };
    let Some(first) = files.first() else {
        return Err(Error::new("the archive", "there is nothing to write"));
    };
    if kind(first.name).is_none_or(|kind| kind > 2) {
        return Err(Error::new(first.name, "the first file in a usdz file is the scene: usda, usdc or usd"));
    }
    let mut names = BTreeSet::new();
    for File { name, .. } in files {
        let leads_out = name.contains(['\\', ':']) || name.split('/').any(|folder| ["", ".", ".."].contains(&folder));
        if leads_out {
            return Err(Error::new(*name, "a name in an archive is not empty and does not lead out of its folder"));
        }
        if kind(name).is_none() {
            return Err(Error::new(*name, "a usdz file holds USD files, pictures and sounds only"));
        }
        if !names.insert(*name) {
            return Err(Error::new(*name, "this name is there twice"));
        }
    }
    Ok(())
}
