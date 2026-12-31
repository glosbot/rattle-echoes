// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A DXF file as its pairs of a group code and a value: the text form and the binary form.

use super::text;
use crate::Error;

/// The first bytes of a binary file.
pub const BINARY: &[u8] = b"AutoCAD Binary DXF\r\n\x1a\0";

/// One pair.
#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    /// The group code: what the value means.
    pub code: i32,
    /// The value as text. In a binary file numbers are written out with all their digits.
    pub value: String,
    /// The line of the value in a text file, counted from 1, or its byte in a binary one.
    pub at: usize,
    /// Whether `at` counts bytes.
    pub binary: bool,
}

/// All pairs of a file, and what has to be said about its letters.
pub struct Tags {
    pub all: Vec<Tag>,
    /// The code page of the file, when its letters could not be read with it.
    pub unknown_letters: Option<String>,
}

impl Tag {
    /// The value without the blanks around it, for numbers and key words.
    pub fn word(&self) -> &str {
        self.value.trim()
    }

    /// A number with a fraction. Refused: what is no number, or endless.
    pub fn real(&self) -> Result<f64, Error> {
        let number = self.word().parse::<f64>().ok().filter(|x| x.is_finite());
        number.ok_or_else(|| self.wrong("a number"))
    }

    /// A whole number. Some programs write it with a fraction of 0.
    pub fn whole(&self) -> Result<i64, Error> {
        let word = self.word();
        if let Ok(number) = word.parse::<i64>() {
            return Ok(number);
        }
        let number = word.parse::<f64>().ok().filter(|x| x.fract() == 0.0 && x.abs() < 1e15);
        number.map(|x| x as i64).ok_or_else(|| self.wrong("a whole number"))
    }

    fn wrong(&self, wanted: &str) -> Error {
        let shown: String = self.value.chars().take(40).collect();
        Error::new(self.place(), format!("{shown:?} stands where group {} needs {wanted}", self.code))
    }

    /// The place for a message.
    pub fn place(&self) -> String {
        format!("{} {}", if self.binary { "byte" } else { "line" }, self.at)
    }
}

/// Reads the pairs of a file up to its end mark. Comments (group 999) are left out.
pub fn read(data: &[u8]) -> Result<Tags, Error> {
    if data.starts_with(BINARY) {
        return read_binary(data);
    }
    if data.starts_with(b"AC10") {
        return Err(Error::new("the start of the file", "this is a DWG file, which is another format than DXF"));
    }
    if data.contains(&0) {
        return Err(Error::new("the start of the file", "this is no DXF file: it holds bytes that no text has"));
    }
    let (text, unknown_letters) = text::decode(data);
    let mut lines = text.trim_start_matches('\u{feff}').split('\n').map(|line| line.trim_end_matches('\r'));
    let (mut all, mut at) = (Vec::new(), 0);
    loop {
        let Some(code) = lines.next() else {
            return Err(Error::new(format!("line {at}"), "the file ends without its end mark EOF"));
        };
        at += 1;
        // Empty lines at the end of a file that was cut or glued together
        let Ok(code) = code.trim().parse::<i32>() else {
            let what = if code.trim().is_empty() { "nothing".into() } else { format!("{:?}", short(code)) };
            return Err(Error::new(format!("line {at}"), format!("{what} stands where a group code is needed")));
        };
        let Some(value) = lines.next() else {
            return Err(Error::new(format!("line {at}"), "the file ends behind a group code"));
        };
        at += 1;
        if code == 0 && value.trim() == "EOF" {
            return Ok(Tags { all, unknown_letters });
        }
        if code != 999 {
            all.push(Tag { code, value: value.to_string(), at, binary: false });
        }
    }
}

fn short(text: &str) -> String {
    text.chars().take(40).collect()
}

/// What follows a group code in a binary file.
enum Kind {
    Text,
    Real,
    Byte,
    Short,
    Long,
    Longer,
    Bytes,
}

/// By the table of group code ranges in Autodesk's DXF reference.
fn kind(code: i32) -> Option<Kind> {
    Some(match code {
        0..=9 | 100..=102 | 105 | 300..=309 | 320..=369 | 390..=399 | 410..=419 | 430..=439 | 470..=481 => Kind::Text,
        999..=1003 | 1005..=1009 => Kind::Text,
        10..=59 | 110..=149 | 210..=239 | 460..=469 | 1010..=1059 => Kind::Real,
        60..=79 | 170..=179 | 270..=289 | 370..=389 | 400..=409 | 1060..=1070 => Kind::Short,
        90..=99 | 420..=429 | 440..=459 | 1071 => Kind::Long,
        160..=169 => Kind::Longer,
        290..=299 => Kind::Byte,
        310..=319 | 1004 => Kind::Bytes,
        _ => return None,
    })
}

fn read_binary(data: &[u8]) -> Result<Tags, Error> {
    let mut at = BINARY.len();
    // Before release 13 a group code has one byte. Every file begins with group 0, "SECTION"
    let narrow = data.get(at + 1) == Some(&b'S');
    // A number is written out; the letters of a text are read when all of them are there
    type Raw<'a> = (i32, Result<String, &'a [u8]>, usize);
    let mut raw: Vec<Raw> = Vec::new();
    loop {
        let ends = || Error::new(format!("byte {at}"), "the file ends without its end mark EOF");
        let bytes =
            |from: usize, count: usize| from.checked_add(count).and_then(|end| data.get(from..end)).ok_or_else(ends);
        let (code, from) = if !narrow {
            (i32::from(i16::from_le_bytes(array(bytes(at, 2)?))), at + 2)
        } else if bytes(at, 1)?[0] == 255 {
            (i32::from(i16::from_le_bytes(array(bytes(at + 1, 2)?))), at + 3)
        } else {
            (i32::from(bytes(at, 1)?[0]), at + 1)
        };
        let Some(kind) = kind(code) else {
            return Err(Error::new(format!("byte {at}"), format!("no value belongs to the group code {code}")));
        };
        let (value, next) = match kind {
            Kind::Text => {
                let rest = data.get(from..).ok_or_else(ends)?;
                let length = rest.iter().position(|&byte| byte == 0).ok_or_else(ends)?;
                (Err(&rest[..length]), from + length + 1)
            }
            Kind::Real => (Ok(f64::from_le_bytes(array(bytes(from, 8)?)).to_string()), from + 8),
            Kind::Byte => (Ok(bytes(from, 1)?[0].to_string()), from + 1),
            Kind::Short => (Ok(i16::from_le_bytes(array(bytes(from, 2)?)).to_string()), from + 2),
            Kind::Long => (Ok(i32::from_le_bytes(array(bytes(from, 4)?)).to_string()), from + 4),
            Kind::Longer => (Ok(i64::from_le_bytes(array(bytes(from, 8)?)).to_string()), from + 8),
            Kind::Bytes => {
                let length = usize::from(bytes(from, 1)?[0]);
                let hex = bytes(from + 1, length)?.iter().map(|byte| format!("{byte:02X}")).collect();
                (Ok(hex), from + 1 + length)
            }
        };
        if code == 0 && value == Err(b"EOF".as_slice()) {
            break;
        }
        if code != 999 {
            raw.push((code, value, from));
        }
        at = next;
    }
    // The letters of all texts together say how they are to be read
    let texts: Vec<&[u8]> = raw.iter().filter_map(|(_, value, _)| value.as_ref().err().copied()).collect();
    let (text, unknown_letters) = text::decode(&texts.join(&b'\n'));
    let mut texts = text.split('\n');
    let mut tag = |(code, value, at): (i32, Result<String, &[u8]>, usize)| {
        let mut value = value.unwrap_or_else(|bytes| {
            // A text of several lines took several parts of the whole
            let count = 1 + bytes.iter().filter(|&&byte| byte == b'\n').count();
            texts.by_ref().take(count).collect::<Vec<_>>().join("\n")
        });
        value.truncate(value.trim_end_matches(['\r', '\n']).len());
        Tag { code, value, at, binary: true }
    };
    let all = raw.into_iter().map(&mut tag).collect();
    Ok(Tags { all, unknown_letters })
}

/// The bytes as an array. The caller has cut out exactly so many.
fn array<const N: usize>(bytes: &[u8]) -> [u8; N] {
    std::array::from_fn(|i| bytes.get(i).copied().unwrap_or(0))
}

/// Pairs on their way out.
pub struct Sink {
    pub out: Vec<u8>,
    binary: bool,
    handle: u32,
}

impl Sink {
    pub fn new(binary: bool) -> Sink {
        Sink { out: if binary { BINARY.to_vec() } else { Vec::new() }, binary, handle: 0x10 }
    }

    /// A text or a key word, as it is to stand in the file.
    pub fn text(&mut self, code: i32, value: &str) {
        // A line break would begin a new pair
        let value = value.replace(['\r', '\n', '\0'], " ");
        if self.binary {
            self.code(code);
            self.out.extend(value.as_bytes());
            self.out.push(0);
        } else {
            self.out.extend(format!("{code:>3}\n{value}\n").as_bytes());
        }
    }

    /// A number with a fraction, with all its digits.
    pub fn real(&mut self, code: i32, value: f64) {
        if self.binary {
            self.code(code);
            self.out.extend(value.to_le_bytes());
        } else {
            let value = if value == 0.0 { 0.0 } else { value };
            let number = crate::json::number_text(value);
            // Some readers take a number without a point for a whole one
            let point = if number.contains(['.', 'e', 'E']) { "" } else { ".0" };
            self.out.extend(format!("{code:>3}\n{number}{point}\n").as_bytes());
        }
    }

    /// A whole number.
    pub fn whole(&mut self, code: i32, value: i64) {
        if !self.binary {
            self.out.extend(format!("{code:>3}\n{value}\n").as_bytes());
            return;
        }
        self.code(code);
        match kind(code) {
            Some(Kind::Byte) => self.out.push(value as u8),
            Some(Kind::Long) => self.out.extend((value as i32).to_le_bytes()),
            Some(Kind::Longer) => self.out.extend(value.to_le_bytes()),
            _ => self.out.extend((value as i16).to_le_bytes()),
        }
    }

    /// The three codes of a point are 10 apart.
    pub fn point(&mut self, code: i32, p: num::Vec3) {
        self.flat(code, num::Vec2::new(p.x, p.y));
        self.real(code + 20, p.z);
    }

    /// A point without its height.
    pub fn flat(&mut self, code: i32, p: num::Vec2) {
        self.real(code, p.x);
        self.real(code + 10, p.y);
    }

    /// Several texts.
    pub fn texts(&mut self, list: &[(i32, &str)]) {
        list.iter().for_each(|&(code, value)| self.text(code, value));
    }

    /// Several whole numbers.
    pub fn wholes(&mut self, list: &[(i32, i64)]) {
        list.iter().for_each(|&(code, value)| self.whole(code, value));
    }

    /// A handle that nothing else in the file has.
    pub fn handle(&mut self) -> String {
        self.handle += 1;
        format!("{:X}", self.handle)
    }

    fn code(&mut self, code: i32) {
        self.out.extend((code as i16).to_le_bytes());
    }
}
