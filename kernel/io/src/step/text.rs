// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The text of a STEP file (ISO 10303-21): records with a number, a kind and values.

use crate::Error;

/// A file whose records have been found, but not yet read.
pub struct File<'a> {
    data: &'a [u8],
    /// Number of the record and where its text begins, sorted by number.
    records: Vec<(u64, usize)>,
    /// Where the records of the header begin.
    header: Vec<usize>,
    /// Numbers of records that stand in another file.
    outside: Vec<u64>,
    /// Where the lines end, for messages.
    lines: Vec<usize>,
}

/// One record: usually one part, several when an object is of several kinds at once.
pub struct Record<'a> {
    pub parts: Vec<Part<'a>>,
    /// How long its text is.
    pub bytes: usize,
}

/// A kind with its values.
pub struct Part<'a> {
    pub kind: &'a str,
    values: Vec<Value<'a>>,
    /// Where it stands, for messages.
    place: Place<'a>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value<'a> {
    /// `$`
    Missing,
    /// `*`
    Derived,
    Number(f64),
    Text(String),
    /// `.WORD.`
    Word(&'a str),
    Ref(u64),
    List(Vec<Value<'a>>),
    /// `KIND(value)`
    Typed(&'a str, Vec<Value<'a>>),
}

#[derive(Clone, Copy)]
struct Place<'a> {
    data: &'a [u8],
    at: usize,
    id: u64,
}

impl Place<'_> {
    fn error(&self, message: impl Into<String>) -> Error {
        let before = &self.data[..self.at.min(self.data.len())];
        Error::new(name(1 + before.iter().filter(|&&b| b == b'\n').count(), self.id), message)
    }
}

/// A place in words. 0 stands for no record.
fn name(line: usize, id: u64) -> String {
    if id == 0 { format!("line {line}") } else { format!("line {line}, #{id}") }
}

impl<'a> File<'a> {
    pub fn new(data: &'a [u8]) -> Result<File<'a>, Error> {
        File::scan(data, None)
    }

    /// Finds the records of a damaged file as far as they can be found. What is wrong goes into `faults`.
    pub fn as_far(data: &'a [u8], faults: &mut Vec<Error>) -> Result<File<'a>, Error> {
        File::scan(data, Some(faults))
    }

    fn scan(data: &'a [u8], mut faults: Option<&mut Vec<Error>>) -> Result<File<'a>, Error> {
        // Some programs put a mark for UTF-8 before the first letter
        let at = if data.starts_with(b"\xef\xbb\xbf") { 3 } else { 0 };
        let mut text = Text { data, at, id: 0 };
        text.space()?;
        if text.word() != "ISO-10303-21" {
            return Err(Error::new("line 1", "this is not a STEP file: it does not begin with ISO-10303-21"));
        }
        let lines = (0..data.len()).filter(|&at| data[at] == b'\n').collect();
        let mut file = File { data, records: Vec::new(), header: Vec::new(), outside: Vec::new(), lines };
        let mut in_data = false;
        text.expect(b';')?;
        loop {
            let begin = text.at;
            match file.next(&mut text, &mut in_data) {
                Ok(true) => {}
                Ok(false) => break,
                Err(error) => {
                    let Some(faults) = &mut faults else { return Err(error) };
                    if faults.len() < 1000 {
                        faults.push(error);
                    }
                    // Behind a fault the next line that begins with a record is the first that can be right again
                    file.records.retain(|record| record.1 < begin);
                    let rest = data.get(begin + 1..).unwrap_or(&[]);
                    let Some(next) = rest.windows(2).position(|two| two[0] == b'\n' && two[1] == b'#') else { break };
                    (text.at, in_data) = (begin + 2 + next, true);
                }
            }
        }
        file.records.sort_unstable();
        while let Some(i) = (1..file.records.len()).find(|&i| file.records[i - 1].0 == file.records[i].0) {
            let (id, at) = file.records[i];
            let error = Place { data, at, id }.error("this number is there twice");
            let Some(faults) = &mut faults else { return Err(error) };
            faults.push(error);
            file.records.dedup_by_key(|record| record.0);
        }
        file.outside.sort_unstable();
        Ok(file)
    }

    /// Goes over one record or the name of a section, with the `;` behind it. False at the end of the file.
    fn next(&mut self, text: &mut Text<'a>, in_data: &mut bool) -> Result<bool, Error> {
        text.space()?;
        text.id = 0;
        if text.peek() == b'#' {
            let begin = text.at;
            text.id = text.reference()?;
            if !*in_data {
                text.at = begin;
                return Err(text.error("a record outside of the data"));
            }
            text.expect(b'=')?;
            text.space()?;
            self.records.push((text.id, text.at));
            text.skip_record()?;
        } else {
            let at = text.at;
            match text.word() {
                "HEADER" => {}
                "DATA" => {
                    *in_data = true;
                    text.skip_record()?;
                }
                "ENDSEC" => *in_data = false,
                "END-ISO-10303-21" => return Ok(false),
                // Sections of the third edition: names for records, records in other files, and signatures
                "ANCHOR" | "REFERENCE" | "SIGNATURE" => self.section(text)?,
                "" if at == self.data.len() => {
                    return Err(text.error("the file ends in the middle: END-ISO-10303-21 is missing"));
                }
                "" => return Err(text.error("a record should begin here")),
                _ => {
                    if self.header.len() > 1000 {
                        return Err(text.error("the header has more than 1000 records"));
                    }
                    self.header.push(at);
                    text.skip_record()?;
                }
            }
        }
        text.expect(b';')?;
        Ok(true)
    }

    /// Goes to the end of a section that holds no shapes. Records that it has from other files are noted.
    fn section(&mut self, text: &mut Text<'a>) -> Result<(), Error> {
        let begin = text.at;
        while text.at < self.data.len() {
            text.space()?;
            let line = text.at;
            if text.peek() == b'#' {
                let id = text.reference()?;
                text.space()?;
                if text.peek() == b'=' {
                    self.outside.push(id);
                }
            }
            if self.data[line..].starts_with(b"ENDSEC") {
                text.at = line + 6;
                return Ok(());
            }
            text.at += self.data[text.at..].iter().position(|&b| b == b';').unwrap_or(self.data.len() - text.at);
            text.at = (text.at + 1).min(self.data.len());
        }
        text.at = begin;
        Err(text.error("this section never ends"))
    }

    pub fn error(&self, id: u64, message: impl Into<String>) -> Error {
        let at = self.start(id).unwrap_or(0);
        Error::new(name(1 + self.lines.partition_point(|&end| end < at), id), message)
    }

    /// Whether a record is said to stand in another file.
    pub fn is_outside(&self, id: u64) -> bool {
        self.outside.binary_search(&id).is_ok()
    }

    pub fn size(&self) -> usize {
        self.data.len()
    }

    fn start(&self, id: u64) -> Option<usize> {
        let index = self.records.binary_search_by(|r| r.0.cmp(&id)).ok()?;
        Some(self.records[index].1)
    }

    /// The numbers of all records of this kind, for kinds that stand alone.
    pub fn all(&self, kind: &str) -> Vec<u64> {
        let is_kind = |at: usize| {
            let rest = &self.data[at..];
            rest.starts_with(kind.as_bytes()) && rest.get(kind.len()).is_some_and(|&b| !is_word(b))
        };
        self.records.iter().filter(|r| is_kind(r.1)).map(|r| r.0).collect()
    }

    /// The same, and those that are of several kinds of which this is one.
    pub fn with(&self, kind: &str) -> Vec<u64> {
        let has = |at: usize| {
            let rest = &self.data[at..];
            let end = rest.iter().position(|&b| b == b';').unwrap_or(rest.len());
            rest[..end].windows(kind.len() + 1).enumerate().any(|(i, word)| {
                word.starts_with(kind.as_bytes()) && !is_word(word[kind.len()]) && i > 0 && !is_word(rest[i - 1])
            })
        };
        let mut result = self.all(kind);
        result.extend(self.records.iter().filter(|r| self.data.get(r.1) == Some(&b'(') && has(r.1)).map(|r| r.0));
        result.sort_unstable();
        result
    }

    pub fn record(&self, id: u64) -> Result<Record<'a>, Error> {
        let Some(at) = self.start(id) else {
            if self.outside.binary_search(&id).is_ok() {
                return Err(Error::new(format!("#{id}"), "this record stands in another file, which is not read"));
            }
            return Err(Error::new(format!("#{id}"), "the file refers to this record, but it is not there"));
        };
        Text { data: self.data, at, id }.record()
    }

    /// The first header record of this kind.
    pub fn header(&self, kind: &str) -> Result<Option<Part<'a>>, Error> {
        for &at in &self.header {
            let mut parts = Text { data: self.data, at, id: 0 }.record()?.parts;
            if parts[0].kind == kind {
                return Ok(Some(parts.swap_remove(0)));
            }
        }
        Ok(None)
    }
}

impl<'a> Record<'a> {
    pub fn part(&self, kind: &str) -> Option<&Part<'a>> {
        self.parts.iter().find(|p| p.kind == kind)
    }

    /// The kind, or all of them joined.
    pub fn kind(&self) -> String {
        self.parts.iter().map(|p| p.kind).collect::<Vec<_>>().join("+")
    }

    pub fn error(&self, message: impl Into<String>) -> Error {
        self.parts[0].place.error(message)
    }
}

impl<'a> Part<'a> {
    pub fn error(&self, message: impl Into<String>) -> Error {
        self.place.error(message)
    }

    fn wrong(&self, index: usize, wanted: &str) -> Error {
        self.error(format!("value {} of {} should be {wanted}", index + 1, self.kind))
    }

    pub fn count(&self) -> usize {
        self.values.len()
    }

    pub fn value(&self, index: usize) -> &Value<'a> {
        self.values.get(index).unwrap_or(&Value::Missing)
    }

    pub fn number(&self, index: usize) -> Result<f64, Error> {
        number(self.value(index)).ok_or_else(|| self.wrong(index, "a number"))
    }

    pub fn whole(&self, index: usize) -> Result<usize, Error> {
        number(self.value(index)).and_then(whole).ok_or_else(|| self.wrong(index, "a whole number"))
    }

    pub fn numbers(&self, index: usize) -> Result<Vec<f64>, Error> {
        let list = self.list(index)?;
        list.iter().map(|v| number(v).ok_or_else(|| self.wrong(index, "a list of numbers"))).collect()
    }

    pub fn wholes(&self, index: usize) -> Result<Vec<usize>, Error> {
        let numbers = self.numbers(index)?;
        numbers.into_iter().map(|n| whole(n).ok_or_else(|| self.wrong(index, "a list of whole numbers"))).collect()
    }

    pub fn list(&self, index: usize) -> Result<&[Value<'a>], Error> {
        if let Value::List(list) = self.value(index) { Ok(list) } else { Err(self.wrong(index, "a list")) }
    }

    pub fn reference(&self, index: usize) -> Result<u64, Error> {
        if let Value::Ref(id) = self.value(index) { Ok(*id) } else { Err(self.wrong(index, "a reference")) }
    }

    pub fn references(&self, index: usize) -> Result<Vec<u64>, Error> {
        let one = |v: &Value| {
            if let Value::Ref(id) = v { Ok(*id) } else { Err(self.wrong(index, "a list of references")) }
        };
        self.list(index)?.iter().map(one).collect()
    }

    /// A list of lists, as the points of a surface.
    pub fn rows<T>(&self, index: usize, one: impl Fn(&Value) -> Option<T>) -> Result<Vec<Vec<T>>, Error> {
        let row = |v: &Value| {
            if let Value::List(list) = v { list.iter().map(&one).collect() } else { None }
        };
        self.list(index)?.iter().map(row).collect::<Option<_>>().ok_or_else(|| self.wrong(index, "a list of lists"))
    }

    pub fn flag(&self, index: usize) -> Result<bool, Error> {
        match self.value(index) {
            Value::Word("T") => Ok(true),
            Value::Word("F") => Ok(false),
            _ => Err(self.wrong(index, ".T. or .F.")),
        }
    }

    /// A name. One that is missing is empty.
    pub fn text(&self, index: usize) -> Result<String, Error> {
        match self.value(index) {
            Value::Text(text) => Ok(text.clone()),
            Value::Missing | Value::Derived => Ok(String::new()),
            _ => Err(self.wrong(index, "a text")),
        }
    }
}

/// A number, also inside a type such as `LENGTH_MEASURE(1.)`.
pub fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => Some(*n),
        Value::Typed(_, values) if values.len() == 1 => {
            if let Value::Number(n) = values[0] {
                Some(n)
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn reference(value: &Value) -> Option<u64> {
    if let Value::Ref(id) = value { Some(*id) } else { None }
}

fn whole(n: f64) -> Option<usize> {
    if (0.0..=1e9).contains(&n) && n == n.floor() { Some(n as usize) } else { None }
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

/// How deep lists may be inside each other. Real files need three.
const DEPTH: usize = 20;

struct Text<'a> {
    data: &'a [u8],
    at: usize,
    id: u64,
}

impl<'a> Text<'a> {
    fn error(&self, message: impl Into<String>) -> Error {
        Place { data: self.data, at: self.at, id: self.id }.error(message)
    }

    /// The next byte, 0 at the end.
    fn peek(&self) -> u8 {
        if self.at < self.data.len() { self.data[self.at] } else { 0 }
    }

    /// Goes over spaces, ends of lines and comments.
    fn space(&mut self) -> Result<(), Error> {
        while self.at < self.data.len() {
            if self.data[self.at].is_ascii_whitespace() {
                self.at += 1;
            } else if self.data[self.at..].starts_with(b"/*") {
                let begin = self.at;
                self.at += 2;
                while !self.data[self.at..].starts_with(b"*/") {
                    if self.at >= self.data.len() {
                        self.at = begin;
                        return Err(self.error("this comment never ends"));
                    }
                    self.at += 1;
                }
                self.at += 2;
            } else {
                break;
            }
        }
        Ok(())
    }

    fn expect(&mut self, byte: u8) -> Result<(), Error> {
        self.space()?;
        if self.peek() != byte {
            return Err(self.error(format!("there should be a {} here", byte as char)));
        }
        self.at += 1;
        Ok(())
    }

    fn word(&mut self) -> &'a str {
        let begin = self.at;
        while is_word(self.peek()) {
            self.at += 1;
        }
        // Only ASCII gets here
        std::str::from_utf8(&self.data[begin..self.at]).unwrap_or("")
    }

    /// `#12`
    fn reference(&mut self) -> Result<u64, Error> {
        let begin = self.at;
        self.at += 1;
        let mut id: u64 = 0;
        while self.peek().is_ascii_digit() {
            id = id.saturating_mul(10).saturating_add(u64::from(self.peek() - b'0'));
            self.at += 1;
        }
        if id == 0 || id == u64::MAX {
            self.at = begin;
            return Err(self.error("after # there should be a number"));
        }
        Ok(id)
    }

    /// Goes to the `;` behind a record. The brackets and texts before it must be complete.
    fn skip_record(&mut self) -> Result<(), Error> {
        let begin = self.at;
        let mut open = 0;
        while self.at < self.data.len() {
            match self.data[self.at] {
                b'\'' => {
                    self.quoted()?;
                    continue;
                }
                b'/' => {
                    let before = self.at;
                    self.space()?;
                    if self.at == before {
                        return Err(self.error("this sign does not belong here"));
                    }
                    continue;
                }
                b'(' => open += 1,
                b')' if open == 0 => return Err(self.error("this bracket was never opened")),
                b')' => open -= 1,
                b';' if open == 0 => return Ok(()),
                b';' => break,
                _ => {}
            }
            self.at += 1;
        }
        let what = if self.at < self.data.len() {
            "a bracket is not closed before the ;"
        } else {
            "the file ends in the middle of this record"
        };
        self.at = begin;
        Err(self.error(what))
    }

    /// The bytes between two quotes; a quote in the text is written twice.
    fn quoted(&mut self) -> Result<&'a [u8], Error> {
        let begin = self.at;
        self.at += 1;
        loop {
            match self.data.get(self.at) {
                None => {
                    self.at = begin;
                    return Err(self.error("this text never ends"));
                }
                Some(b'\'') if self.data.get(self.at + 1) == Some(&b'\'') => self.at += 2,
                Some(b'\'') => {
                    self.at += 1;
                    return Ok(&self.data[begin + 1..self.at - 1]);
                }
                Some(_) => self.at += 1,
            }
        }
    }

    fn record(&mut self) -> Result<Record<'a>, Error> {
        let begin = self.at;
        let mut parts = Vec::new();
        self.space()?;
        if self.peek() == b'(' {
            self.at += 1;
            self.space()?;
            while self.peek() != b')' {
                parts.push(self.part()?);
                self.space()?;
            }
            self.at += 1;
        } else {
            parts.push(self.part()?);
        }
        if parts.is_empty() {
            return Err(self.error("an empty record"));
        }
        self.expect(b';')?;
        Ok(Record { parts, bytes: self.at - begin })
    }

    fn part(&mut self) -> Result<Part<'a>, Error> {
        let place = Place { data: self.data, at: self.at, id: self.id };
        let kind = self.word();
        if kind.is_empty() {
            return Err(self.error("there should be the kind of the record here"));
        }
        self.expect(b'(')?;
        Ok(Part { kind, values: self.values(0)?, place })
    }

    /// The values behind an opening bracket, up to the closing one.
    fn values(&mut self, depth: usize) -> Result<Vec<Value<'a>>, Error> {
        let mut values = Vec::new();
        self.space()?;
        if self.peek() == b')' {
            self.at += 1;
            return Ok(values);
        }
        loop {
            values.push(self.value(depth)?);
            self.space()?;
            match self.peek() {
                b',' => self.at += 1,
                b')' => {
                    self.at += 1;
                    return Ok(values);
                }
                _ => return Err(self.error("there should be a , or a ) here")),
            }
        }
    }

    fn value(&mut self, depth: usize) -> Result<Value<'a>, Error> {
        if depth > DEPTH {
            return Err(self.error("lists are too deep inside each other"));
        }
        self.space()?;
        match self.peek() {
            b'$' => {
                self.at += 1;
                Ok(Value::Missing)
            }
            b'*' => {
                self.at += 1;
                Ok(Value::Derived)
            }
            b'#' => Ok(Value::Ref(self.reference()?)),
            b'\'' => Ok(Value::Text(decode(self.quoted()?))),
            b'(' => {
                self.at += 1;
                Ok(Value::List(self.values(depth + 1)?))
            }
            b'.' if !self.data.get(self.at + 1).is_some_and(|b| b.is_ascii_digit()) => {
                self.at += 1;
                let word = self.word();
                if word.is_empty() || self.peek() != b'.' {
                    return Err(self.error("this word should end with a ."));
                }
                self.at += 1;
                Ok(Value::Word(word))
            }
            b'"' => {
                // Bits, which no shape needs
                self.at += 1;
                let bits = self.word();
                if self.peek() != b'"' {
                    return Err(self.error("this value should end with a \""));
                }
                self.at += 1;
                Ok(Value::Word(bits))
            }
            b if b.is_ascii_digit() || b == b'-' || b == b'+' || b == b'.' => self.digits(),
            b if b.is_ascii_alphabetic() => {
                let kind = self.word();
                self.expect(b'(')?;
                Ok(Value::Typed(kind, self.values(depth + 1)?))
            }
            _ => Err(self.error("there should be a value here")),
        }
    }

    fn digits(&mut self) -> Result<Value<'a>, Error> {
        let begin = self.at;
        while matches!(self.peek(), b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E') {
            self.at += 1;
        }
        let text = std::str::from_utf8(&self.data[begin..self.at]).unwrap_or("");
        match text.parse::<f64>() {
            Ok(number) if number.is_finite() => Ok(Value::Number(number)),
            _ => {
                self.at = begin;
                Err(self.error("this is not a number, or too large"))
            }
        }
    }
}

/// A text without its quotes. Letters beyond ASCII come as `\X2\00E9\X0\`, `\X4\0001F600\X0\`, `\X\E9` or `\S\i`; many
/// programs also write them plainly, in UTF-8 or Latin-1. A code that is damaged stays as it is written.
fn decode(bytes: &[u8]) -> String {
    let plain = |b: &u8| b.is_ascii() && *b != b'\'' && *b != b'\\' && *b != b'\n' && *b != b'\r';
    if bytes.iter().all(plain) {
        return std::str::from_utf8(bytes).unwrap_or("").to_string();
    }
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    };
    // Ends of lines inside a text only keep the lines short
    let text: Vec<char> = text.chars().filter(|c| *c != '\n' && *c != '\r').collect();
    let starts = |at: usize, code: &str| code.chars().enumerate().all(|(i, c)| text.get(at + i) == Some(&c));
    let hex = |at: usize, count: usize| -> Option<u32> {
        let digits = text.get(at..at + count)?;
        digits.iter().try_fold(0u32, |sum, c| Some(sum * 16 + c.to_digit(16)?))
    };
    let mut result = String::new();
    let mut at = 0;
    while at < text.len() {
        if starts(at, "''") {
            result.push('\'');
            at += 2;
        } else if starts(at, "\\\\") {
            result.push('\\');
            at += 2;
        } else if starts(at, "\\X2\\") || starts(at, "\\X4\\") {
            let count = if starts(at, "\\X2\\") { 4 } else { 8 };
            let mut units = Vec::new();
            let mut next = at + 4;
            while let Some(unit) = hex(next, count) {
                units.push(unit);
                next += count;
            }
            let letters =
                if count == 4 { from_utf16(&units) } else { units.iter().map(|&u| char::from_u32(u)).collect() };
            match letters {
                Some(letters) if starts(next, "\\X0\\") => {
                    result.push_str(&letters);
                    at = next + 4;
                }
                _ => {
                    result.push('\\');
                    at += 1;
                }
            }
        } else if let (true, Some(code)) = (starts(at, "\\X\\"), hex(at + 3, 2)) {
            result.push(code as u8 as char);
            at += 5;
        } else if let (true, Some(letter)) = (starts(at, "\\S\\"), text.get(at + 3).filter(|c| c.is_ascii())) {
            result.push((*letter as u8 | 0x80) as char);
            at += 4;
        } else if starts(at, "\\P") && starts(at + 3, "\\") {
            at += 4;
        } else {
            result.push(text[at]);
            at += 1;
        }
    }
    result
}

/// Letters from numbers of 16 bits; two numbers make a letter beyond 0xFFFF.
fn from_utf16(units: &[u32]) -> Option<String> {
    let mut result = String::new();
    let mut i = 0;
    while i < units.len() {
        let mut code = units[i];
        i += 1;
        if (0xD800..0xDC00).contains(&code) {
            let second = *units.get(i)?;
            if !(0xDC00..0xE000).contains(&second) {
                return None;
            }
            code = 0x10000 + ((code - 0xD800) << 10) + (second - 0xDC00);
            i += 1;
        }
        result.push(char::from_u32(code)?);
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_of_all_spellings() {
        for (written, meant) in [
            ("plain", "plain"),
            ("it''s", "it's"),
            ("a\\\\b", "a\\b"),
            ("\\X2\\00E90142\\X0\\!", "é\u{142}!"),
            ("\\X2\\D83DDE00\\X0\\", "😀"),
            ("\\X4\\0001F600\\X0\\", "😀"),
            ("\\X\\E9t\\X\\E9", "été"),
            ("\\S\\i", "é"),
            ("\\PA\\x", "x"),
            ("two\n lines", "two lines"),
            ("ü", "ü"),
            ("\\X2\\00E\\X0\\", "\\X2\\00E\\X0\\"),
            ("\\X2\\D83D\\X0\\", "\\X2\\D83D\\X0\\"),
        ] {
            assert_eq!(decode(written.as_bytes()), meant, "{written}");
        }
        assert_eq!(decode(b"\xfc"), "ü");
    }
}
