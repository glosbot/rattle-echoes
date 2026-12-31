// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The lines of a file: what it says about itself, the directory of its pieces, and their parameters.

use crate::Error;
use std::collections::BTreeMap;

/// The letters that divide parameters and end a record.
#[derive(Clone, Copy)]
struct Marks {
    between: u8,
    end: u8,
}

/// A parameter.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// Left out: the reader has to know what then counts.
    Empty,
    Number(f64),
    Text(String),
}

/// A line of the directory.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub kind: i64,
    pub form: i64,
    /// The first line of its parameters and their count.
    lines: (usize, usize),
    /// The entry of its place, or 0.
    pub matrix: i64,
    /// It belongs to another one and is no shape of its own.
    pub is_part: bool,
    /// A note for a drawing, or a curve in the u and v of a surface.
    pub is_aside: bool,
    /// The number of a color, or the negative one of the entry that has it.
    pub color: i64,
    pub label: String,
}

/// A whole file.
pub struct File<'a> {
    pub global: Vec<Value>,
    /// Under their numbers in the file, which are odd.
    pub entries: BTreeMap<i64, Entry>,
    /// The parameter lines, without their numbers.
    text: Vec<&'a [u8]>,
    marks: Marks,
}

/// The parameters of one entry.
pub struct Record {
    pub number: i64,
    pub kind: i64,
    pub form: i64,
    pub values: Vec<Value>,
}

/// The letter that tells to which part a line belongs, and what stands before it.
fn split(line: &[u8]) -> Option<(u8, &[u8])> {
    let letter = *line.get(72)?;
    Some((letter, &line[..72]))
}

impl<'a> File<'a> {
    pub fn new(data: &'a [u8]) -> Result<File<'a>, Error> {
        // Old systems end a line with a return alone, and tapes have lines of 80 letters without any end
        let lines: Vec<&[u8]> = if data.contains(&b'\n') {
            data.split(|&byte| byte == b'\n').map(|line| line.strip_suffix(b"\r").unwrap_or(line)).collect()
        } else if data.contains(&b'\r') {
            data.split(|&byte| byte == b'\r').collect()
        } else {
            data.chunks(80).collect()
        };
        let (mut head, mut directory, mut text) = (Vec::new(), Vec::new(), Vec::new());
        let mut seen = false;
        for (i, line) in lines.into_iter().enumerate() {
            let place = || format!("line {}", i + 1);
            if line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            let Some((letter, content)) = split(line) else {
                let what =
                    if seen { "a line that is too short" } else { "this is not an IGES file with lines of 80 letters" };
                return Err(Error::new(place(), what));
            };
            match letter {
                b'S' => {}
                b'G' => head.extend_from_slice(content),
                b'D' => directory.push((i + 1, content)),
                // The last letters before the mark are the number of the entry
                b'P' => text.push(&content[..64]),
                b'T' => break,
                b'C' if !seen => return Err(Error::new(place(), "this is an IGES file in its compressed form")),
                b'B' if !seen => return Err(Error::new(place(), "this is an IGES file in its binary form")),
                _ if !seen => return Err(Error::new(place(), "this is not an IGES file")),
                _ => return Err(Error::new(place(), "a line that belongs to no part of the file")),
            }
            seen = true;
        }
        if head.is_empty() {
            return Err(Error::new("the beginning", "the file says nothing about itself, or is not an IGES file"));
        }
        let (global, marks) = global(&head)?;
        let mut entries = BTreeMap::new();
        for (i, two) in directory.chunks(2).enumerate() {
            let [(line, one), (_, other)] = two else {
                return Err(Error::new(format!("line {}", two[0].0), "half an entry of the directory"));
            };
            entries.insert(2 * i as i64 + 1, entry(*line, one, other)?);
        }
        Ok(File { global, entries, text, marks })
    }

    pub fn error(&self, number: i64, what: impl Into<String>) -> Error {
        let kind = self.entries.get(&number).map_or(0, |entry| entry.kind);
        Error::new(format!("entry {number}, type {kind}"), what)
    }

    pub fn entry(&self, number: i64) -> Result<&Entry, Error> {
        self.entries.get(&number).ok_or_else(|| Error::new(format!("entry {number}"), "this entry does not exist"))
    }

    /// How many letters the parameters of an entry have.
    pub fn size(&self, number: i64) -> usize {
        self.entries.get(&number).map_or(0, |entry| entry.lines.1.min(self.text.len()) * 64)
    }

    pub fn record(&self, number: i64) -> Result<Record, Error> {
        let entry = self.entry(number)?;
        let (first, count) = entry.lines;
        let lines = first.checked_sub(1).and_then(|first| self.text.get(first..first.checked_add(count)?));
        let Some(lines) = lines.filter(|lines| !lines.is_empty()) else {
            return Err(self.error(number, "its parameters are not in the file"));
        };
        let mut words = Words { text: &lines.concat(), at: 0, marks: self.marks };
        let mut values = Vec::new();
        while let Some(value) = words.value().map_err(|what| self.error(number, what))? {
            values.push(value);
        }
        // The first one is the type again
        let kind = if values.is_empty() { Value::Empty } else { values.remove(0) };
        if kind != Value::Number(entry.kind as f64) {
            return Err(self.error(number, "its parameters belong to another entry"));
        }
        Ok(Record { number, kind: entry.kind, form: entry.form, values })
    }
}

fn entry(line: usize, one: &[u8], other: &[u8]) -> Result<Entry, Error> {
    let field = |line: &[u8], i: usize| String::from_utf8_lossy(&line[8 * i..8 * i + 8]).trim().to_string();
    let whole = |text: String| {
        if text.is_empty() {
            return Ok(0);
        }
        text.parse::<i64>()
            .map_err(|_| Error::new(format!("line {line}"), format!("\"{text}\" should be a whole number")))
    };
    let count = |number: i64| usize::try_from(number).unwrap_or(0);
    // Two digits each: hidden, belongs to another, what for, how it is put together. Blanks are zeros
    let status = one[64..72].iter().map(|&byte| if byte == b' ' { b'0' } else { byte }).collect::<Vec<u8>>();
    let (name, number) = (field(other, 7), field(other, 8));
    let label = match (name.is_empty(), number.is_empty() || number == "0") {
        (false, false) => format!("{name}{number}"),
        _ => name,
    };
    Ok(Entry {
        kind: whole(field(one, 0))?,
        form: whole(field(other, 4))?,
        lines: (count(whole(field(one, 1))?), count(whole(field(other, 3))?)),
        matrix: whole(field(one, 6))?,
        is_part: matches!(status[3], b'1' | b'3'),
        is_aside: matches!(&status[4..6], b"01" | b"05"),
        color: whole(field(other, 2))?,
        label,
    })
}

/// What the file says about itself. It begins with the two marks, which are themselves parameters.
fn global(text: &[u8]) -> Result<(Vec<Value>, Marks), Error> {
    let wrong = |what: &str| Error::new("the part G", what);
    let mut marks = Marks { between: b',', end: b';' };
    let mut at = 0;
    let mut values = Vec::new();
    for mark in 0..2 {
        while text.get(at) == Some(&b' ') {
            at += 1;
        }
        if text.get(at..at + 2) == Some(b"1H") {
            let letter = *text.get(at + 2).ok_or_else(|| wrong("it ends too early"))?;
            if letter.is_ascii_alphanumeric() || b" +-.".contains(&letter) {
                return Err(wrong("a mark between parameters that cannot be one"));
            }
            if mark == 0 {
                marks.between = letter;
            } else {
                marks.end = letter;
            }
            values.push(Value::Text((letter as char).to_string()));
            at += 3;
        } else {
            values.push(Value::Empty);
        }
        if text.get(at) != Some(&marks.between) {
            return Err(wrong("it does not begin with the marks between parameters"));
        }
        at += 1;
    }
    let mut words = Words { text, at, marks };
    while let Some(value) = words.value().map_err(|what| wrong(&what))? {
        values.push(value);
    }
    Ok((values, marks))
}

struct Words<'a> {
    text: &'a [u8],
    at: usize,
    marks: Marks,
}

impl Words<'_> {
    /// The next parameter, or `None` behind the last one.
    fn value(&mut self) -> Result<Option<Value>, String> {
        let marks = [self.marks.between, self.marks.end];
        while self.text.get(self.at) == Some(&b' ') {
            self.at += 1;
        }
        // Behind the end mark `at` lies beyond the text
        if self.at > self.text.len() {
            return Ok(None);
        }
        let rest = &self.text[self.at..];
        let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
        let value;
        if digits > 0 && rest.get(digits) == Some(&b'H') {
            let count: usize =
                std::str::from_utf8(&rest[..digits]).ok().and_then(|text| text.parse().ok()).unwrap_or(0);
            let Some(text) = rest.get(digits + 1..).and_then(|rest| rest.get(..count)) else {
                return Err("a text that is longer than the rest of the record".into());
            };
            value = Value::Text(String::from_utf8_lossy(text).into_owned());
            self.at += digits + 1 + count;
            while self.text.get(self.at) == Some(&b' ') {
                self.at += 1;
            }
        } else {
            let count = rest.iter().take_while(|byte| !marks.contains(byte)).count();
            value = number(&rest[..count])?;
            self.at += count;
        }
        match self.text.get(self.at) {
            Some(mark) if *mark == marks[0] => self.at += 1,
            Some(mark) if *mark == marks[1] => self.at = self.text.len() + 1,
            None => return Err("it ends without its mark".into()),
            Some(_) => return Err("a text that does not end where it says".into()),
        }
        Ok(Some(value))
    }
}

/// A number, also as Fortran writes it: 1.5D+3.
fn number(text: &[u8]) -> Result<Value, String> {
    let text: String = String::from_utf8_lossy(text).chars().filter(|c| *c != ' ').collect();
    if text.is_empty() {
        return Ok(Value::Empty);
    }
    let plain = text.replace(['D', 'd'], "E");
    let is_number = plain.bytes().all(|byte| byte.is_ascii_digit() || b"+-.eE".contains(&byte));
    match plain.parse::<f64>() {
        Ok(number) if is_number && number.is_finite() => Ok(Value::Number(number)),
        _ => Err(format!("\"{}\" should be a number", text.chars().take(40).collect::<String>())),
    }
}

impl Record {
    /// The number at this place, counted from 0 behind the type. An empty one is 0.
    pub fn number(&self, at: usize) -> Result<f64, String> {
        match self.values.get(at) {
            Some(Value::Number(number)) => Ok(*number),
            Some(Value::Empty) => Ok(0.0),
            Some(Value::Text(_)) => Err(format!("its parameter {} should be a number", at + 1)),
            None => Err(format!("its parameter {} is missing", at + 1)),
        }
    }

    pub fn whole(&self, at: usize) -> Result<i64, String> {
        let number = self.number(at)?;
        if number.fract() == 0.0 && number.abs() < 1e15 {
            Ok(number as i64)
        } else {
            Err(format!("its parameter {} should be a whole number", at + 1))
        }
    }

    /// A number of pieces, each with at least one parameter.
    pub fn count(&self, at: usize) -> Result<usize, String> {
        let number = self.whole(at)?;
        match usize::try_from(number) {
            Ok(count) if count <= self.values.len() => Ok(count),
            _ => Err(format!("its parameter {} is a number of pieces that it does not have", at + 1)),
        }
    }

    pub fn text(&self, at: usize) -> Option<String> {
        match self.values.get(at) {
            Some(Value::Text(text)) => Some(text.trim().to_string()),
            _ => None,
        }
    }

    /// How many parameters belong to the type itself. Behind them come other entries that have to do with this one.
    /// `None` where nobody asks for them.
    pub fn own_size(&self) -> Option<usize> {
        let list = |at: usize, first: usize, each: usize| Some(first + each * self.count(at).ok()?);
        match self.kind {
            100 => Some(7),
            102 | 180 | 402 => list(0, 1, 1),
            104 => Some(11),
            106 => {
                let (first, each) = match self.whole(0).ok()? {
                    1 => (3, 2),
                    2 => (2, 3),
                    _ => (2, 6),
                };
                list(1, first, each)
            }
            108 => Some(9),
            110 => Some(6),
            112 => list(3, 17, 13),
            116 | 120 | 122 | 118 => Some(4),
            126 => {
                let (count, degree) = (self.count(0).ok()? + 1, self.count(1).ok()?);
                Some(6 + count + degree + 1 + 4 * count + 5)
            }
            128 => {
                let (rows, row) = (self.count(0).ok()? + 1, self.count(1).ok()? + 1);
                let knots = rows + row + self.count(2).ok()? + self.count(3).ok()? + 2;
                Some(9 + knots + 4 * rows.checked_mul(row)? + 4)
            }
            130 => Some(14),
            140 => Some(5),
            142 => Some(5),
            160 => Some(8),
            143 => list(2, 3, 1),
            144 => list(2, 4, 1),
            150 | 168 => Some(12),
            152 => Some(13),
            154 | 162 => Some(8),
            164 => Some(5),
            156 => Some(9),
            158 => Some(4),
            184 => list(0, 1, 2),
            186 => list(2, 3, 2),
            308 => list(2, 3, 1),
            408 => Some(5),
            430 => Some(1),
            510 => list(1, 3, 1),
            514 => list(0, 1, 2),
            _ => None,
        }
    }

    pub fn point(&self, at: usize) -> Result<num::Vec3, String> {
        Ok(num::Vec3::new(self.number(at)?, self.number(at + 1)?, self.number(at + 2)?))
    }
}
