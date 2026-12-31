// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Words and numbers of files that are text, read and written quickly: such a file can have a hundred million of them.

use crate::Error;

/// The error at a place of a text, with its line.
pub(crate) fn error_at(data: &[u8], at: usize, message: impl Into<String>) -> Error {
    let line = data[..at.min(data.len())].iter().filter(|&&b| b == b'\n').count() + 1;
    Error::new(format!("line {line}"), message)
}

/// A number as files write it, with a point and maybe an exponent. `None` for anything else, and for one without an end.
pub(crate) fn number(word: &[u8]) -> Option<f64> {
    const TENS: [f64; 23] = [
        1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16, 1e17, 1e18, 1e19,
        1e20, 1e21, 1e22,
    ];
    let (negative, digits) = match word.first()? {
        b'-' => (true, &word[1..]),
        b'+' => (false, &word[1..]),
        _ => (false, word),
    };
    let (mut value, mut count, mut behind, mut point) = (0u64, 0, 0i32, false);
    let mut rest = digits.iter();
    let mut exponent = 0i32;
    while let Some(&byte) = rest.next() {
        match byte {
            b'0'..=b'9' => {
                count += 1;
                // Beyond 2^53 the quick way is not exact any more
                if value > 900_000_000_000_000 {
                    return slow(word);
                }
                value = value * 10 + u64::from(byte - b'0');
                behind += i32::from(point);
            }
            b'.' if !point => point = true,
            b'e' | b'E' if count > 0 => {
                let text = rest.as_slice();
                let text = text.strip_prefix(b"+").unwrap_or(text);
                let (down, text) = text.strip_prefix(b"-").map_or((false, text), |text| (true, text));
                if text.is_empty() || !text.iter().all(u8::is_ascii_digit) {
                    return None;
                }
                if text.len() > 4 {
                    return slow(word);
                }
                let size = text.iter().fold(0, |sum, b| sum * 10 + i32::from(b - b'0'));
                exponent = if down { -size } else { size };
                break;
            }
            _ => return None,
        }
    }
    if count == 0 {
        return None;
    }
    // A whole number below 2^53 and a power of ten up to 22 are exact, so one step rounds as the standard asks
    // (Clinger, How to read floating point numbers accurately, 1990)
    let exponent = exponent - behind;
    let size = match exponent {
        0..=22 => value as f64 * TENS[exponent as usize],
        -22..=-1 => value as f64 / TENS[-exponent as usize],
        _ => return slow(word),
    };
    Some(if negative { -size } else { size })
}

fn slow(word: &[u8]) -> Option<f64> {
    // Without this check the words "inf" and "nan" would pass
    let is_number = word.iter().all(|b| b.is_ascii_digit() || b"+-.eE".contains(b));
    std::str::from_utf8(word).ok()?.parse().ok().filter(|x: &f64| is_number && x.is_finite())
}

/// A whole number from 0 on.
pub(crate) fn whole(word: &[u8]) -> Option<usize> {
    if word.is_empty() || word.len() > 18 {
        return None;
    }
    word.iter().try_fold(0, |sum, b| b.is_ascii_digit().then(|| sum * 10 + usize::from(b - b'0')))
}

/// Writes a number with at most so many decimals, up to 9, and without zeros at their end.
pub(crate) fn decimal(out: &mut Vec<u8>, value: f64, decimals: usize) {
    const SCALE: [f64; 10] = [1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9];
    let scaled = (value * SCALE[decimals]).round();
    if !(scaled.abs() < 9e15) {
        // So large that it has no decimals that count
        out.extend_from_slice(crate::json::number_text(value).as_bytes());
        return;
    }
    let (mut left, mut decimals) = (scaled.abs() as u64, decimals);
    if scaled < 0.0 {
        out.push(b'-');
    }
    while decimals > 0 && left.is_multiple_of(10) {
        left /= 10;
        decimals -= 1;
    }
    let mut digits = [b'0'; 24];
    let mut at = digits.len();
    let mut written = 0;
    while left > 0 || written <= decimals {
        if written == decimals && decimals > 0 {
            at -= 1;
            digits[at] = b'.';
        }
        at -= 1;
        digits[at] = b'0' + (left % 10) as u8;
        left /= 10;
        written += 1;
    }
    out.extend_from_slice(&digits[at..]);
}

/// Writes a whole number.
pub(crate) fn count(out: &mut Vec<u8>, mut value: usize) {
    let mut digits = [0; 20];
    let mut at = digits.len();
    loop {
        at -= 1;
        digits[at] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    out.extend_from_slice(&digits[at..]);
}

/// Goes through a text word by word.
#[derive(Clone, Debug)]
pub(crate) struct Words<'a> {
    pub data: &'a [u8],
    pub at: usize,
}

impl<'a> Words<'a> {
    pub fn new(data: &'a [u8]) -> Words<'a> {
        Words { data, at: 0 }
    }

    /// The next word on any line.
    pub fn next(&mut self) -> Option<&'a [u8]> {
        while self.data.get(self.at)?.is_ascii_whitespace() {
            self.at += 1;
        }
        self.end_of_word()
    }

    /// The next word on this line.
    pub fn next_here(&mut self) -> Option<&'a [u8]> {
        while matches!(self.data.get(self.at)?, b' ' | b'\t' | b'\r' | b'\x0b' | b'\x0c') {
            self.at += 1;
        }
        if self.data[self.at] == b'\n' { None } else { self.end_of_word() }
    }

    fn end_of_word(&mut self) -> Option<&'a [u8]> {
        let start = self.at;
        while self.data.get(self.at).is_some_and(|b| !b.is_ascii_whitespace()) {
            self.at += 1;
        }
        Some(&self.data[start..self.at])
    }

    /// What is left of this line, without spaces around it. The next line begins behind it.
    pub fn line(&mut self) -> &'a [u8] {
        let start = self.at;
        let rest = &self.data[start..];
        let length = rest.iter().position(|&b| b == b'\n').unwrap_or(rest.len());
        self.at = (start + length + 1).min(self.data.len());
        rest[..length].trim_ascii()
    }

    pub fn number(&mut self) -> Option<f64> {
        number(self.next()?)
    }

    pub fn error(&self, message: impl Into<String>) -> Error {
        error_at(self.data, self.at, message)
    }
}

/// Bytes as text. What is not UTF-8 counts as Latin 1, as old programs write it.
pub(crate) fn text(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    }
}

/// A name for one line of a text file: without breaks, and without spaces at its ends.
pub(crate) fn one_line(name: &str) -> String {
    let text: String = name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    text.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The standard library reads the same.
    #[test]
    fn numbers_are_read_to_the_last_bit() {
        for text in [
            "0",
            "-0",
            "1",
            "-1.5",
            "+2.25",
            ".5",
            "5.",
            "1e3",
            "1E-3",
            "123456789012345678",
            "0.1",
            "0.30000000000000004",
            "1.7976931348623157e308",
            "5e-324",
            "1e22",
            "1e23",
            "8.5e-22",
            "9007199254740993",
            "3.14159265358979323846",
            "0000000000000000000000001.5",
            "1e-400",
            "-123.456e+2",
            "899999999999999.9",
            "9e00001",
        ] {
            let wanted: f64 = text.parse().unwrap();
            assert_eq!(number(text.as_bytes()).unwrap().to_bits(), wanted.to_bits(), "{text}");
        }
        let mut state = 1u64;
        for _ in 0..20_000 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let value = (state >> 40) as f64 / 1000.0 - 4000.0;
            for text in
                [format!("{value}"), format!("{value:e}"), format!("{:.6}", value / 7.0), format!("{}", value / 7.0)]
            {
                assert_eq!(number(text.as_bytes()), text.parse().ok(), "{text}");
            }
        }
        for text in ["", "-", ".", "e5", "1e", "1e+", "1,5", "nan", "inf", "1e999", "0x10", "1.2.3", "--1", "1-2"] {
            assert_eq!(number(text.as_bytes()), None, "{text}");
        }
        assert_eq!(
            [whole(b"0"), whole(b"0042"), whole(b"-1"), whole(b""), whole(b"1.0")],
            [Some(0), Some(42), None, None, None]
        );
    }

    #[test]
    fn numbers_are_written_short() {
        for (value, decimals, wanted) in [
            (0.0, 6, "0"),
            (-0.0, 6, "0"),
            (1.0, 6, "1"),
            (-1.5, 6, "-1.5"),
            (0.000001, 6, "0.000001"),
            (1e-7, 6, "0"),
            (-1e-7, 6, "0"),
            (100.0, 6, "100"),
            (0.05, 6, "0.05"),
            (12.3456789, 3, "12.346"),
            (1e16, 6, "10000000000000000"),
            (7.0, 0, "7"),
            (0.999_999_9, 6, "1"),
            (1234.000_1, 9, "1234.0001"),
        ] {
            let mut out = Vec::new();
            decimal(&mut out, value, decimals);
            assert_eq!(std::str::from_utf8(&out).unwrap(), wanted);
        }
        let mut out = Vec::new();
        [0, 7, 10, 1234567890].into_iter().for_each(|n| count(&mut out, n));
        assert_eq!(out, b"07101234567890");
    }

    #[test]
    fn words_and_lines() {
        let mut words = Words::new(b" a  bc\r\n d e \n\nlast");
        assert_eq!(words.next(), Some(&b"a"[..]));
        assert_eq!((words.next_here(), words.next_here()), (Some(&b"bc"[..]), None));
        assert_eq!(words.line(), b"");
        assert_eq!(
            (words.line(), words.line(), words.line(), words.line()),
            (&b"d e"[..], &b""[..], &b"last"[..], &b""[..])
        );
        assert_eq!(words.next(), None);
    }
}
