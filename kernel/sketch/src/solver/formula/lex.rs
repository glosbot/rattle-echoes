// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cuts the text of a formula into numbers, names and signs.

use num::{Error, Result};

/// One piece of a formula.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Token {
    /// A number without its unit.
    Number(f64),
    /// A name, a function, a unit, a constant or a word such as `and`.
    Name(String),
    /// An operator, a parenthesis or a separator.
    Sign(&'static str),
    /// Behind the last piece.
    End,
}

/// Longer signs first, so that `<=` is not read as `<`.
const SIGNS: [&str; 16] = ["<=", ">=", "==", "!=", "<", ">", "+", "-", "*", "/", "%", "^", "(", ")", ";", ","];

/// Whether a name may begin with this.
pub(crate) fn begins_name(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

/// Whether a name may go on with this.
pub(crate) fn continues_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The pieces of `text`, the last one `Token::End`.
pub(crate) fn tokens(text: &str) -> Result<Vec<Token>> {
    let mut out = Vec::new();
    let mut rest = text.trim_start();
    while let Some(c) = rest.chars().next() {
        let length = if c.is_ascii_digit() || (c == '.' && digit_at(rest, 1)) {
            let length = number_length(rest);
            match rest[..length].parse::<f64>() {
                Ok(v) if v.is_finite() => out.push(Token::Number(v)),
                _ => return Err(Error::refused(format!("the number {} is too large", &rest[..length]))),
            }
            length
        } else if begins_name(c) {
            let length = rest.find(|c| !continues_name(c)).unwrap_or(rest.len());
            out.push(Token::Name(rest[..length].to_string()));
            length
        } else if let Some(sign) = SIGNS.iter().find(|s| rest.starts_with(**s)) {
            out.push(Token::Sign(sign));
            sign.len()
        } else {
            return Err(Error::refused(format!("the sign '{c}' means nothing here")));
        };
        rest = rest[length..].trim_start();
    }
    out.push(Token::End);
    Ok(out)
}

/// Whether the byte at `at` is a digit.
fn digit_at(text: &str, at: usize) -> bool {
    text.as_bytes().get(at).is_some_and(u8::is_ascii_digit)
}

/// How many bytes the number at the start of `text` takes. An `e` belongs to it only when digits follow.
fn number_length(text: &str) -> usize {
    let digits = |mut at: usize| {
        while digit_at(text, at) {
            at += 1;
        }
        at
    };
    let mut end = digits(0);
    let bytes = text.as_bytes();
    if bytes.get(end) == Some(&b'.') {
        end = digits(end + 1);
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        if digit_at(text, end + 1 + sign) {
            end = digits(end + 1 + sign);
        }
    }
    end
}
