// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::{Error, Result};

/// A part of a font file. A read outside it is an error, so a damaged file can't end the program.
#[derive(Clone, Copy)]
pub(crate) struct Bytes<'a> {
    data: &'a [u8],
    /// The table it belongs to, for the error.
    table: &'static str,
}

impl<'a> Bytes<'a> {
    pub fn new(data: &'a [u8], table: &'static str) -> Bytes<'a> {
        Bytes { data, table }
    }

    pub fn all(self) -> &'a [u8] {
        self.data
    }

    pub fn len(self) -> usize {
        self.data.len()
    }

    /// The error for something in this table that can't be right.
    pub fn wrong(self, what: &str) -> Error {
        Error::refused(format!("the font is damaged: table '{}' {}", self.table, what))
    }

    pub fn part(self, start: usize, length: usize) -> Result<Bytes<'a>> {
        match start.checked_add(length) {
            Some(end) if end <= self.data.len() => Ok(Bytes { data: &self.data[start..end], table: self.table }),
            _ => Err(self.wrong("ends too early")),
        }
    }

    pub fn from(self, start: usize) -> Result<Bytes<'a>> {
        if start > self.data.len() {
            return Err(self.wrong("ends too early"));
        }
        Ok(Bytes { data: &self.data[start..], table: self.table })
    }

    pub fn u8(self, at: usize) -> Result<u8> {
        Ok(self.part(at, 1)?.data[0])
    }

    pub fn u16(self, at: usize) -> Result<u16> {
        let b = self.part(at, 2)?.data;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    pub fn i16(self, at: usize) -> Result<i16> {
        Ok(self.u16(at)? as i16)
    }

    pub fn u32(self, at: usize) -> Result<u32> {
        let b = self.part(at, 4)?.data;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// A number of 1 to 4 bytes.
    pub fn uint(self, at: usize, size: usize) -> Result<usize> {
        let mut value = 0usize;
        for &byte in self.part(at, size)?.data {
            value = value << 8 | byte as usize;
        }
        Ok(value)
    }
}
