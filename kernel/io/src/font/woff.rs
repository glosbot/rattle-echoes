// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! WOFF files, version 1: a font whose tables are packed one by one with zlib (the W3C's "WOFF File Format 1.0").

use super::bytes::Bytes;
use super::{Error, Result, error};
use crate::deflate;
use num::Fault;

/// How large the unpacked font may be, so that a small file can't make us ask for all memory.
const LARGEST: usize = 1 << 28;

/// The font of the file as an ordinary one: a WOFF file is unpacked, the forms that are not read are an error, and
/// everything else stays as it is.
pub(crate) fn unpacked(data: Vec<u8>) -> Result<Vec<u8>> {
    let missing = |what: &str| {
        let text = format!("{what} is not read yet");
        Err(Error { fault: Fault::Missing, text, case: None })
    };
    match data.get(..4) {
        Some(b"wOFF") => unpack(&data),
        Some(b"wOF2") => missing("a WOFF2 file (packed with Brotli)"),
        Some([0x80, 0x01, ..]) => missing("a PostScript Type 1 font (.pfb)"),
        Some(b"%!PS" | b"%!Fo") => missing("a PostScript Type 1 font (.pfa)"),
        _ => Ok(data),
    }
}

fn unpack(data: &[u8]) -> Result<Vec<u8>> {
    let file = Bytes::new(data, "of the WOFF file");
    let count = usize::from(file.u16(12)?);
    let flavour = file.part(4, 4)?.all();
    if flavour == b"ttcf" {
        return error("the WOFF file holds a collection, which the format does not allow");
    }
    let mut out = flavour.to_vec();
    out.extend_from_slice(&(count as u16).to_be_bytes());
    out.extend_from_slice(&[0; 6]);
    let mut tables = Vec::new();
    let mut at = 12 + 16 * count;
    let mut total = at;
    for i in 0..count {
        let entry = file.part(44 + 20 * i, 20)?;
        let (offset, packed, size) = (entry.u32(4)? as usize, entry.u32(8)? as usize, entry.u32(12)? as usize);
        total = total.saturating_add(size).saturating_add(3);
        if total > LARGEST || packed > size {
            return Err(file.wrong("has a table with a wrong size"));
        }
        let body = file.part(offset, packed)?.all();
        let table = if packed == size { body.to_vec() } else { inflate(file, body, size)? };
        out.extend_from_slice(entry.part(0, 4)?.all());
        out.extend_from_slice(entry.part(16, 4)?.all());
        out.extend_from_slice(&(at as u32).to_be_bytes());
        out.extend_from_slice(&(size as u32).to_be_bytes());
        at += size.div_ceil(4) * 4;
        tables.push(table);
    }
    for table in tables {
        out.extend_from_slice(&table);
        out.resize(out.len().div_ceil(4) * 4, 0);
    }
    Ok(out)
}

/// Unpacks one table: a zlib stream (RFC 1950), which is a deflate stream with a head of 2 bytes and a checksum.
fn inflate(file: Bytes<'_>, body: &[u8], size: usize) -> Result<Vec<u8>> {
    let damaged = || file.wrong("has a table that can't be unpacked");
    let [first, second, ref rest @ ..] = *body else { return Err(damaged()) };
    if first & 0x0F != 8 || (u16::from(first) << 8 | u16::from(second)) % 31 != 0 || second & 0x20 != 0 {
        return Err(damaged());
    }
    let Some(end) = rest.len().checked_sub(4) else { return Err(damaged()) };
    let table =
        deflate::unpack(&rest[..end], size).map_err(|what| file.wrong(&format!("has a packed table: {what}")))?;
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &table {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    if (b << 16 | a).to_be_bytes() != rest[end..] {
        return Err(damaged());
    }
    Ok(table)
}
