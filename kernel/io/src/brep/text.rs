// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The words and numbers of a file.

use crate::Error;
use num::Vec3;

/// The words of the file, one after the other.
pub struct Words<'a> {
    text: &'a [u8],
    at: usize,
    /// Where the last word began.
    last: usize,
}

impl<'a> Words<'a> {
    pub fn new(text: &'a [u8]) -> Words<'a> {
        Words { text, at: 0, last: 0 }
    }

    /// An error at the word that was read last.
    pub fn error(&self, what: impl Into<String>) -> Error {
        let line = 1 + self.text[..self.last].iter().filter(|&&byte| byte == b'\n').count();
        Error::new(format!("line {line}"), what)
    }

    pub fn next(&mut self) -> Option<&'a [u8]> {
        while self.text.get(self.at).is_some_and(u8::is_ascii_whitespace) {
            self.at += 1;
        }
        self.last = self.at;
        while self.text.get(self.at).is_some_and(|byte| !byte.is_ascii_whitespace()) {
            self.at += 1;
        }
        (self.last < self.at).then(|| &self.text[self.last..self.at])
    }

    pub fn word(&mut self) -> Result<&'a [u8], Error> {
        match self.next() {
            Some(word) => Ok(word),
            None => Err(self.error("the file ends too early")),
        }
    }

    /// Goes on behind the line that begins with this word, and the count that stands there.
    pub fn section(&mut self, name: &str) -> Result<usize, Error> {
        loop {
            match self.next() {
                Some(word) if word == name.as_bytes() => break,
                Some(_) => {}
                None => return Err(self.error(format!("the part \"{name}\" is missing"))),
            }
        }
        let count = self.count()?;
        // Each piece of a table takes at least two bytes
        if count > self.text.len() / 2 {
            Err(self.error("the file is too short for so many pieces"))
        } else {
            Ok(count)
        }
    }

    pub fn count(&mut self) -> Result<usize, Error> {
        let word = self.word()?;
        match std::str::from_utf8(word).ok().and_then(|text| text.parse().ok()) {
            Some(count) => Ok(count),
            None => Err(self.unlike("a whole number", word)),
        }
    }

    pub fn number(&mut self) -> Result<f64, Error> {
        let word = self.word()?;
        match std::str::from_utf8(word).ok().and_then(|text| text.parse::<f64>().ok()) {
            Some(number) if number.is_finite() => Ok(number),
            _ => Err(self.unlike("a number", word)),
        }
    }

    pub fn whole(&mut self) -> Result<i64, Error> {
        let word = self.word()?;
        match std::str::from_utf8(word).ok().and_then(|text| text.parse().ok()) {
            Some(number) => Ok(number),
            None => Err(self.unlike("a whole number", word)),
        }
    }

    pub fn flag(&mut self) -> Result<bool, Error> {
        match self.word()? {
            b"0" => Ok(false),
            b"1" => Ok(true),
            word => Err(self.unlike("0 or 1", word)),
        }
    }

    /// Three coordinates, or two for a place in u and v.
    pub fn triple(&mut self, flat: bool) -> Result<Vec3, Error> {
        let (x, y) = (self.number()?, self.number()?);
        Ok(Vec3::new(x, y, if flat { 0.0 } else { self.number()? }))
    }

    pub fn unlike(&self, wanted: &str, word: &[u8]) -> Error {
        let word: String = String::from_utf8_lossy(word).chars().take(40).collect();
        self.error(format!("here should be {wanted}, not \"{word}\""))
    }
}
