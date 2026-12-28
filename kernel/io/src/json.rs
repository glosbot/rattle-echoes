// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! JSON: reading and writing.
//!
//! Numbers are written as ECMAScript writes them (ECMA-262, `Number::toString`), so a file has the same text as one that
//! `JSON.stringify` made. Objects keep the order of their keys.

use crate::Error;
use std::collections::BTreeSet;
use std::fmt::Write;

/// How deep lists and objects may lie in each other.
const DEEPEST: usize = 256;

/// A JSON value (RFC 8259).
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    /// `null`
    Null,
    /// `true` or `false`
    Bool(bool),
    /// Any number. Whole numbers above 2^53 lose their last digits, as in JavaScript.
    Number(f64),
    /// A text, without the marks that JSON puts into it.
    Text(String),
    /// A list, `[...]`.
    List(Vec<Json>),
    /// The keys with their values, in the order of the file. A key can be there only once when it is read; whoever makes an
    /// object takes care of that.
    Object(Vec<(String, Json)>),
}

impl Json {
    /// A text.
    pub fn text(text: impl Into<String>) -> Json {
        Json::Text(text.into())
    }

    /// A list of anything that can become a value.
    pub fn list<T: Into<Json>>(items: impl IntoIterator<Item = T>) -> Json {
        Json::List(items.into_iter().map(Into::into).collect())
    }

    /// An object with its keys in this order.
    pub fn object<'a>(entries: impl IntoIterator<Item = (&'a str, Json)>) -> Json {
        Json::Object(entries.into_iter().map(|(key, value)| (key.to_string(), value)).collect())
    }

    /// The value under a key. `None` also for what is not an object.
    pub fn get(&self, key: &str) -> Option<&Json> {
        let Json::Object(entries) = self else {
            return None;
        };
        entries.iter().find(|(name, _)| name == key).map(|(_, value)| value)
    }

    /// The number, or `None` for everything else.
    pub fn as_number(&self) -> Option<f64> {
        if let Json::Number(number) = self { Some(*number) } else { None }
    }

    /// The text, or `None` for everything else.
    pub fn as_text(&self) -> Option<&str> {
        if let Json::Text(text) = self { Some(text) } else { None }
    }

    /// The items of a list, or `None` for everything else.
    pub fn as_list(&self) -> Option<&[Json]> {
        if let Json::List(items) = self { Some(items) } else { None }
    }

    /// The text without spaces, as `JSON.stringify` writes it. JSON has no infinite numbers: they are an error.
    pub fn write(&self) -> Result<String, Error> {
        let mut out = String::new();
        self.add_to(&mut out)?;
        Ok(out)
    }

    fn add_to(&self, out: &mut String) -> Result<(), Error> {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
            Json::Number(number) if number.is_finite() => out.push_str(&number_text(*number)),
            Json::Number(number) => {
                return Err(Error::new("JSON", format!("{number} cannot be written")));
            }
            Json::Text(text) => add_text(text, out),
            Json::List(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    item.add_to(out)?;
                }
                out.push(']');
            }
            Json::Object(entries) => {
                out.push('{');
                for (i, (key, value)) in entries.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    add_text(key, out);
                    out.push(':');
                    value.add_to(out)?;
                }
                out.push('}');
            }
        }
        Ok(())
    }

    /// Reads one value. The same key twice in one object is an error, because programs disagree about which one counts.
    pub fn read(data: &[u8]) -> Result<Json, Error> {
        let text = match std::str::from_utf8(data) {
            Ok(text) => text,
            Err(error) => {
                return Err(error_at(data, error.valid_up_to(), "this is not UTF-8 text"));
            }
        };
        let mut reader = Reader { data: text.as_bytes(), text, at: 0 };
        let value = reader.value(0)?;
        reader.space();
        if reader.at < data.len() { Err(reader.error("something follows after the end")) } else { Ok(value) }
    }
}

impl From<f64> for Json {
    fn from(number: f64) -> Json {
        Json::Number(number)
    }
}

impl From<&str> for Json {
    fn from(text: &str) -> Json {
        Json::text(text)
    }
}

/// A number as JavaScript's `String(number)` writes it: the fewest digits that give the same number back.
pub fn number_text(number: f64) -> String {
    if number == 0.0 {
        return "0".to_string();
    }
    if !number.is_finite() {
        return if number.is_nan() {
            "NaN"
        } else if number > 0.0 {
            "Infinity"
        } else {
            "-Infinity"
        }
        .to_string();
    }
    let size = number.abs();
    if (1e-6..1e21).contains(&size) {
        return format!("{number}");
    }
    let text = format!("{number:e}");
    if size >= 1.0 { text.replace('e', "e+") } else { text }
}

fn add_text(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if c < ' ' => write!(out, "\\u{:04x}", c as u32).expect("a String takes everything"),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn error_at(data: &[u8], at: usize, message: &str) -> Error {
    let before = &data[..at.min(data.len())];
    let line = before.iter().filter(|&&b| b == b'\n').count() + 1;
    let column = before.iter().rev().take_while(|&&b| b != b'\n').count() + 1;
    Error::new(format!("line {line}, column {column}"), message)
}

struct Reader<'a> {
    data: &'a [u8],
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn error(&self, message: &str) -> Error {
        error_at(self.data, self.at, message)
    }

    fn next(&self) -> Option<u8> {
        self.data.get(self.at).copied()
    }

    fn space(&mut self) {
        while matches!(self.next(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.at += 1;
        }
    }

    /// Whether this character comes next; then it is passed.
    fn pass(&mut self, expected: u8) -> bool {
        let found = self.next() == Some(expected);
        self.at += usize::from(found);
        found
    }

    fn word(&mut self, word: &str, value: Json) -> Result<Json, Error> {
        if !self.data[self.at..].starts_with(word.as_bytes()) {
            return Err(self.error("this is no value"));
        }
        self.at += word.len();
        Ok(value)
    }

    fn value(&mut self, depth: usize) -> Result<Json, Error> {
        if depth > DEEPEST {
            return Err(self.error("too many lists and objects in each other"));
        }
        self.space();
        match self.next() {
            None => Err(self.error("the text ends too early")),
            Some(b'n') => self.word("null", Json::Null),
            Some(b't') => self.word("true", Json::Bool(true)),
            Some(b'f') => self.word("false", Json::Bool(false)),
            Some(b'"') => Ok(Json::Text(self.string()?)),
            Some(b'[') => self.list(depth),
            Some(b'{') => self.object(depth),
            Some(_) => self.number(),
        }
    }

    fn list(&mut self, depth: usize) -> Result<Json, Error> {
        self.at += 1;
        let mut items = Vec::new();
        self.space();
        if self.pass(b']') {
            return Ok(Json::List(items));
        }
        loop {
            items.push(self.value(depth + 1)?);
            self.space();
            if self.pass(b']') {
                return Ok(Json::List(items));
            }
            if !self.pass(b',') {
                return Err(self.error("a comma or ] should be here"));
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Json, Error> {
        self.at += 1;
        let mut entries = Vec::new();
        let mut keys = BTreeSet::new();
        self.space();
        if self.pass(b'}') {
            return Ok(Json::Object(entries));
        }
        loop {
            self.space();
            if self.next() != Some(b'"') {
                return Err(self.error("a key in quotes should be here"));
            }
            let start = self.at;
            let key = self.string()?;
            if !keys.insert(key.clone()) {
                return Err(error_at(self.data, start, "this key is there twice"));
            }
            self.space();
            if !self.pass(b':') {
                return Err(self.error("a colon should be here"));
            }
            entries.push((key, self.value(depth + 1)?));
            self.space();
            if self.pass(b'}') {
                return Ok(Json::Object(entries));
            }
            if !self.pass(b',') {
                return Err(self.error("a comma or } should be here"));
            }
        }
    }

    fn digits(&mut self) -> Result<(), Error> {
        let start = self.at;
        while matches!(self.next(), Some(b'0'..=b'9')) {
            self.at += 1;
        }
        if self.at == start { Err(self.error("this is no value")) } else { Ok(()) }
    }

    fn number(&mut self) -> Result<Json, Error> {
        let start = self.at;
        self.pass(b'-');
        if !self.pass(b'0') {
            self.digits()?;
        }
        if self.pass(b'.') {
            self.digits()?;
        }
        if self.pass(b'e') || self.pass(b'E') {
            if !self.pass(b'+') {
                self.pass(b'-');
            }
            self.digits()?;
        }
        match self.text[start..self.at].parse::<f64>() {
            Ok(number) if number.is_finite() => Ok(Json::Number(number)),
            _ => Err(error_at(self.data, start, "this number is too large")),
        }
    }

    fn string(&mut self) -> Result<String, Error> {
        self.at += 1;
        let mut result = String::new();
        loop {
            let start = self.at;
            while !matches!(self.next(), None | Some(b'"' | b'\\' | 0..=31)) {
                self.at += 1;
            }
            result.push_str(&self.text[start..self.at]);
            match self.next() {
                Some(b'"') => {
                    self.at += 1;
                    return Ok(result);
                }
                Some(b'\\') => result.push(self.escape()?),
                Some(_) => return Err(self.error("this character must be written as \\u")),
                None => return Err(self.error("a text without its end")),
            }
        }
    }

    fn escape(&mut self) -> Result<char, Error> {
        let start = self.at;
        self.at += 2;
        Ok(match self.data.get(start + 1) {
            Some(b'"') => '"',
            Some(b'\\') => '\\',
            Some(b'/') => '/',
            Some(b'b') => '\u{8}',
            Some(b'f') => '\u{c}',
            Some(b'n') => '\n',
            Some(b'r') => '\r',
            Some(b't') => '\t',
            Some(b'u') => {
                let mut code = self.unit(start)?;
                // Characters beyond 65535 are written as two halves
                if (0xd800..0xdc00).contains(&code) && self.pass(b'\\') && self.pass(b'u') {
                    let low = self.unit(start)?;
                    if (0xdc00..0xe000).contains(&low) {
                        code = 0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00);
                    }
                }
                char::from_u32(code).ok_or_else(|| error_at(self.data, start, "half of a character"))?
            }
            _ => {
                return Err(error_at(self.data, start, "this is not a character that JSON knows"));
            }
        })
    }

    /// Four hexadecimal digits.
    fn unit(&mut self, start: usize) -> Result<u32, Error> {
        let mut code = 0;
        for _ in 0..4 {
            let digit = self.next().and_then(|b| (b as char).to_digit(16));
            code =
                code * 16 + digit.ok_or_else(|| error_at(self.data, start, "four digits should follow after \\u"))?;
            self.at += 1;
        }
        Ok(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fault(text: &str) -> String {
        Json::read(text.as_bytes()).unwrap_err().to_string()
    }

    /// The expected texts come from `String(x)` in Node.
    #[test]
    fn numbers_as_in_javascript() {
        let table = [
            (0.1 + 0.2, "0.30000000000000004"),
            (-0.0, "0"),
            (1e21, "1e+21"),
            (123456789012345680000.0, "123456789012345680000"),
            (1e-6, "0.000001"),
            (1.5e-7, "1.5e-7"),
            (-2.5e-300, "-2.5e-300"),
            (f64::MAX, "1.7976931348623157e+308"),
            (5e-324, "5e-324"),
            (100.0, "100"),
        ];
        for (number, text) in table {
            assert_eq!(number_text(number), text);
            assert_eq!(Json::read(text.as_bytes()).unwrap(), Json::Number(number));
        }
    }

    #[test]
    fn writes_what_it_reads() {
        let text = r#"{"b":[1,-2.5,true,false,null,[],{}],"a":"ä \"\\\n\u0001😀","":{"x":"/"}}"#;
        let value = Json::read(text.as_bytes()).unwrap();
        assert_eq!(value.write().unwrap(), text);
        assert_eq!(value.get("b").and_then(Json::as_list).map(<[Json]>::len), Some(7));
        assert_eq!(value.get("").and_then(|v| v.get("x")).and_then(Json::as_text), Some("/"));
        assert_eq!(Json::read(br#" [ "\ud83d\ude00\u00e4\/" ] "#).unwrap(), Json::list(["😀ä/"]));
        let made = Json::object([("n", 1.5.into()), ("t", "x".into())]);
        assert_eq!(made.write().unwrap(), r#"{"n":1.5,"t":"x"}"#);
        assert!(Json::Number(f64::NAN).write().is_err());
    }

    #[test]
    fn says_what_is_wrong_and_where() {
        for (text, message) in [
            ("", "line 1, column 1: the text ends too early"),
            ("{\"a\": 1,\n \"a\": 2}", "line 2, column 2: this key is there twice"),
            ("[1 2]", "line 1, column 4: a comma or ] should be here"),
            ("[1,]", "line 1, column 4: this is no value"),
            ("{\"a\" 1}", "line 1, column 6: a colon should be here"),
            ("{a:1}", "line 1, column 2: a key in quotes should be here"),
            ("01", "line 1, column 2: something follows after the end"),
            ("1.", "line 1, column 3: this is no value"),
            ("1e999", "line 1, column 1: this number is too large"),
            ("nul", "line 1, column 1: this is no value"),
            ("\"abc", "line 1, column 5: a text without its end"),
            ("\"a\tb\"", "line 1, column 3: this character must be written as \\u"),
            ("\"\\ud800x\"", "line 1, column 2: half of a character"),
            ("\"\\u12", "line 1, column 2: four digits should follow after \\u"),
            ("\"\\x\"", "line 1, column 2: this is not a character that JSON knows"),
        ] {
            assert_eq!(fault(text), message, "{text}");
        }
        assert!(fault(&"[".repeat(1_000_000)).ends_with("too many lists and objects in each other"));
        assert_eq!(Json::read(b"\"\xff\"").unwrap_err().to_string(), "line 1, column 2: this is not UTF-8 text");
    }
}
