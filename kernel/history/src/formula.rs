// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Formulas with units: `2 * wall + 1 in`, `if(holes > 4, 5 deg, 0 deg)`, `'Base plate'.height / 2`.
//!
//! From weak to strong: `or`, `and`, `not`, comparisons, `+ -`, `* / %`, the sign, `^`. A number has its unit behind it. What
//! is added or compared has to measure the same; a plain number is never quietly taken for a length inside of a formula, only
//! a formula that gives a plain number as a whole takes the unit of its setting. Yes is 1 and no is 0.
//!
//! A division by 0 is refused, but not in the answer of an `if` that is not taken: `if(n > 1, long / (n - 1), 0 mm)`.

use crate::Quantity;
use num::{Error, Result};
use std::cell::RefCell;
use std::f64::consts::PI;

/// A formula may hold so many brackets, signs and powers in each other.
const DEEPEST: usize = 64;

/// A name in a formula: a parameter, or a setting or value of a step as `step.name`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Name {
    /// The step, where the name has a point.
    pub step: Option<String>,
    /// The parameter, setting or value.
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Number(f64),
    /// A word, or a text in single quotes.
    Word(String, bool),
    Sign(&'static str),
}

const SIGNS: [&str; 18] =
    ["<=", ">=", "==", "!=", "≤", "≥", "≠", "<", ">", "+", "-", "*", "/", "%", "^", "(", ")", ","];

/// The pieces of a formula, each with the bytes where it begins and ends.
fn tokens(text: &str) -> Result<Vec<(Token, usize, usize)>> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        if c.is_whitespace() {
            at += c.len_utf8();
            continue;
        }
        let (token, length) = if c.is_ascii_digit() || c == '.' && rest[1..].starts_with(|d: char| d.is_ascii_digit()) {
            number(rest)?
        } else if c == '\'' {
            let end = rest[1..].find('\'').ok_or_else(|| wrong(text, "a name in quotes has no end"))?;
            (Token::Word(rest[1..=end].to_string(), true), end + 2)
        } else if c.is_alphabetic() || c == '_' || c == '°' {
            let is_part = |c: char| c.is_alphanumeric() || c == '_' || c == '°';
            let end = rest.find(|c| !is_part(c)).unwrap_or(rest.len());
            (Token::Word(rest[..end].to_string(), false), end)
        } else if c == '.' {
            (Token::Sign("."), 1)
        } else if let Some(sign) = SIGNS.iter().find(|sign| rest.starts_with(**sign)) {
            (Token::Sign(sign), sign.len())
        } else {
            return Err(wrong(text, &format!("the sign {c} means nothing here")));
        };
        found.push((token, at, at + length));
        at += length;
    }
    Ok(found)
}

fn number(rest: &str) -> Result<(Token, usize)> {
    let bytes = rest.as_bytes();
    let digits = |mut at: usize| {
        while bytes.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
        }
        at
    };
    let mut end = digits(0);
    if bytes.get(end) == Some(&b'.') {
        end = digits(end + 1);
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        // `2 e` without digits behind it is no power of ten
        if bytes.get(end + 1 + sign).is_some_and(u8::is_ascii_digit) {
            end = digits(end + 1 + sign);
        }
    }
    let value: f64 = rest[..end].parse().map_err(|_| wrong(rest, "this is no number"))?;
    if value.is_finite() { Ok((Token::Number(value), end)) } else { Err(wrong(rest, "the number is too large")) }
}

fn wrong(text: &str, what: &str) -> Error {
    Error::argument(format!("formula {text}: {what}"))
}

/// The names in a formula, in their order; a name that is there twice comes twice.
pub fn names(text: &str) -> Result<Vec<Name>> {
    let found = RefCell::new(Vec::new());
    renamed(text, &|name| {
        let known = ["yes", "true", "no", "false", "pi", "π", "and", "or", "not"];
        if name.step.is_some() || !known.contains(&name.name.as_str()) {
            found.borrow_mut().push(name.clone());
        }
        None
    })?;
    Ok(found.into_inner())
}

/// The formula with other names. `change` gives the new name, or `None` where it stays. Everything else stays letter by
/// letter.
pub fn renamed(text: &str, change: &dyn Fn(&Name) -> Option<Name>) -> Result<String> {
    let all = tokens(text)?;
    let mut out = String::new();
    let (mut done, mut i) = (0, 0);
    while i < all.len() {
        let Token::Word(first, quoted) = &all[i].0 else {
            i += 1;
            continue;
        };
        let pointed = match (all.get(i + 1), all.get(i + 2)) {
            (Some((Token::Sign("."), ..)), Some((Token::Word(second, _), ..))) => Some(second),
            _ => None,
        };
        let last = if pointed.is_some() { i + 2 } else { i };
        let is_call = matches!(all.get(last + 1), Some((Token::Sign("("), ..)));
        let is_unit = i > 0 && matches!(all[i - 1].0, Token::Number(_));
        let name = match pointed {
            Some(second) => Name { step: Some(first.clone()), name: second.clone() },
            None => Name { step: None, name: first.clone() },
        };
        if (*quoted || !(is_call || is_unit))
            && let Some(new) = change(&name)
        {
            out.push_str(&text[done..all[i].1]);
            out.push_str(&new.to_string());
            done = all[last].2;
        }
        i = last + 1;
    }
    out.push_str(&text[done..]);
    Ok(out)
}

impl std::fmt::Display for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let quoted = |f: &mut std::fmt::Formatter<'_>, name: &str| {
            let plain = is_word(name) && !["and", "or", "not"].contains(&name);
            if plain { f.write_str(name) } else { write!(f, "'{name}'") }
        };
        if let Some(step) = &self.step {
            quoted(f, step)?;
            f.write_str(".")?;
        }
        quoted(f, &self.name)
    }
}

/// Whether a name can stand in a formula without quotes: letters, digits and `_`, with no digit at the beginning.
pub fn is_word(name: &str) -> bool {
    name.starts_with(|c: char| c.is_alphabetic() || c == '_') && name.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// The value of a formula. `find` gives the value of a name, or says that there is none.
pub fn evaluate(text: &str, find: &mut dyn FnMut(&Name) -> Result<Quantity>) -> Result<Quantity> {
    let tokens = tokens(text)?;
    if tokens.is_empty() {
        return Err(Error::argument("a formula is empty"));
    }
    let mut reader = Reader { text, tokens, at: 0, deep: 0, find };
    let value = reader.either()?;
    if reader.at < reader.tokens.len() {
        let rest = &text[reader.tokens[reader.at].1..];
        return Err(wrong(text, &format!("nothing fits before {rest}")));
    }
    if value.value.is_finite() { Ok(value) } else { Err(no_number(text)) }
}

/// A division by 0 gives no number, and nothing that is computed with it does, until an `if` leaves it aside.
fn no_number(text: &str) -> Error {
    Error::refused(format!("formula {text}: it gives no number, such as after a division by 0"))
}

struct Reader<'a> {
    text: &'a str,
    tokens: Vec<(Token, usize, usize)>,
    at: usize,
    deep: usize,
    find: &'a mut dyn FnMut(&Name) -> Result<Quantity>,
}

impl Reader<'_> {
    fn wrong(&self, what: impl AsRef<str>) -> Error {
        wrong(self.text, what.as_ref())
    }

    fn takes(&mut self, signs: &[&'static str]) -> Option<&'static str> {
        let Some((Token::Sign(sign), ..)) = self.tokens.get(self.at) else { return None };
        let found = signs.iter().find(|other| *other == sign)?;
        self.at += 1;
        Some(found)
    }

    fn takes_word(&mut self, word: &str) -> bool {
        let is = matches!(self.tokens.get(self.at), Some((Token::Word(found, false), ..)) if found == word);
        self.at += usize::from(is);
        is
    }

    fn deeper(&mut self, read: impl FnOnce(&mut Self) -> Result<Quantity>) -> Result<Quantity> {
        self.deep += 1;
        if self.deep > DEEPEST {
            return Err(self.wrong(format!("more than {DEEPEST} brackets and signs in each other")));
        }
        let value = read(self);
        self.deep -= 1;
        value
    }

    fn either(&mut self) -> Result<Quantity> {
        let mut value = self.both()?;
        while self.takes_word("or") {
            let other = self.both()?;
            value = truth(self.is_yes(value)? | self.is_yes(other)?);
        }
        Ok(value)
    }

    fn both(&mut self) -> Result<Quantity> {
        let mut value = self.opposite()?;
        while self.takes_word("and") {
            let other = self.opposite()?;
            value = truth(self.is_yes(value)? & self.is_yes(other)?);
        }
        Ok(value)
    }

    fn opposite(&mut self) -> Result<Quantity> {
        if self.takes_word("not") {
            let value = self.deeper(Self::opposite)?;
            return Ok(truth(!self.is_yes(value)?));
        }
        self.compared()
    }

    fn is_yes(&self, value: Quantity) -> Result<bool> {
        if value.is_plain() { Ok(value.value != 0.0) } else { Err(self.wrong("a size is neither yes nor no")) }
    }

    fn compared(&mut self) -> Result<Quantity> {
        let one = self.sum()?;
        let Some(sign) = self.takes(&["<=", ">=", "==", "!=", "≤", "≥", "≠", "<", ">"]) else { return Ok(one) };
        let two = self.sum()?;
        self.alike(one, two, "compared")?;
        self.numbers(&[one, two])?;
        let (a, b) = (one.value, two.value);
        Ok(truth(match sign {
            "<" => a < b,
            ">" => a > b,
            "<=" | "≤" => a <= b,
            ">=" | "≥" => a >= b,
            "==" => a == b,
            _ => a != b,
        }))
    }

    fn alike(&self, one: Quantity, two: Quantity, what: &str) -> Result<()> {
        if one.is_like(&two) {
            return Ok(());
        }
        Err(self.wrong(format!("{} and {} cannot be {what}", one.kind(), two.kind())))
    }

    fn numbers(&self, given: &[Quantity]) -> Result<()> {
        if given.iter().all(|one| one.value.is_finite()) { Ok(()) } else { Err(no_number(self.text)) }
    }

    fn sum(&mut self) -> Result<Quantity> {
        let mut value = self.product()?;
        while let Some(sign) = self.takes(&["+", "-"]) {
            let other = self.product()?;
            self.alike(value, other, "added")?;
            value.value += if sign == "+" { other.value } else { -other.value };
        }
        Ok(value)
    }

    fn product(&mut self) -> Result<Quantity> {
        let mut value = self.signed()?;
        while let Some(sign) = self.takes(&["*", "/", "%"]) {
            let other = self.signed()?;
            value = match sign {
                "*" => Quantity {
                    value: value.value * other.value,
                    length: value.length + other.length,
                    angle: value.angle + other.angle,
                },
                "/" => Quantity {
                    value: value.value / other.value,
                    length: value.length - other.length,
                    angle: value.angle - other.angle,
                },
                _ => {
                    self.alike(value, other, "divided with a rest")?;
                    // The rest has the sign of the divisor, so that angles count around
                    let rest = value.value - other.value * (value.value / other.value).floor();
                    Quantity { value: rest, ..value }
                }
            };
            if !other.value.is_finite() || sign != "*" && other.value == 0.0 {
                value.value = f64::NAN;
            }
        }
        Ok(value)
    }

    fn signed(&mut self) -> Result<Quantity> {
        match self.takes(&["-", "+"]) {
            Some(sign) => {
                let value = self.deeper(Self::signed)?;
                Ok(if sign == "-" { Quantity { value: -value.value, ..value } } else { value })
            }
            None => self.power(),
        }
    }

    fn power(&mut self) -> Result<Quantity> {
        let base = self.single()?;
        if self.takes(&["^"]).is_none() {
            return Ok(base);
        }
        let power = self.deeper(Self::signed)?;
        if !power.is_plain() {
            return Err(self.wrong("a power is a plain number"));
        }
        if !(base.value.is_finite() && power.value.is_finite()) {
            return Ok(Quantity { value: f64::NAN, ..base });
        }
        if base.is_plain() {
            return Ok(Quantity::plain(base.value.powf(power.value)));
        }
        let whole = power.value.round();
        if whole != power.value || whole.abs() > 16.0 {
            return Err(self.wrong("the power of a size is a whole number up to 16"));
        }
        let n = whole as i32;
        let value = (0..n.abs()).fold(1.0, |all, _| all * base.value);
        let value = if n < 0 { 1.0 / value } else { value };
        Ok(Quantity { value, length: base.length * n, angle: base.angle * n })
    }

    fn single(&mut self) -> Result<Quantity> {
        let Some((token, ..)) = self.tokens.get(self.at).cloned() else {
            return Err(self.wrong("something is missing at its end"));
        };
        self.at += 1;
        match token {
            Token::Number(value) => {
                if let Some((Token::Word(unit, false), ..)) = self.tokens.get(self.at)
                    && !["and", "or"].contains(&unit.as_str())
                {
                    let unit = unit.clone();
                    self.at += 1;
                    return Quantity::of(value, &unit).ok_or_else(|| self.wrong(format!("there is no unit {unit}")));
                }
                Ok(Quantity::plain(value))
            }
            Token::Sign("(") => {
                let value = self.deeper(Self::either)?;
                self.closed()?;
                Ok(value)
            }
            Token::Sign(sign) => Err(self.wrong(format!("nothing stands before {sign}"))),
            Token::Word(word, quoted) => {
                if self.takes(&["."]).is_some() {
                    let Some((Token::Word(name, _), ..)) = self.tokens.get(self.at).cloned() else {
                        return Err(self.wrong(format!("{word}. needs a name behind the point")));
                    };
                    self.at += 1;
                    return (self.find)(&Name { step: Some(word), name });
                }
                if !quoted && self.takes(&["("]).is_some() {
                    return self.call(&word);
                }
                match word.as_str() {
                    "yes" | "true" if !quoted => Ok(truth(true)),
                    "no" | "false" if !quoted => Ok(truth(false)),
                    "pi" | "π" if !quoted => Ok(Quantity::plain(PI)),
                    _ => (self.find)(&Name { step: None, name: word }),
                }
            }
        }
    }

    fn closed(&mut self) -> Result<()> {
        self.takes(&[")"]).map(|_| ()).ok_or_else(|| self.wrong("a bracket is not closed"))
    }

    fn call(&mut self, name: &str) -> Result<Quantity> {
        let mut given = Vec::new();
        loop {
            given.push(self.deeper(Self::either)?);
            if self.takes(&[","]).is_none() {
                break;
            }
        }
        self.closed()?;
        self.function(name, &given)
    }

    fn function(&self, name: &str, given: &[Quantity]) -> Result<Quantity> {
        // Angles in radians, and a plain number is one, too: sin(pi / 6)
        let turned = |x: Quantity| {
            if x.is_plain() || x.is_like(&Quantity::angle(0.0)) {
                Ok(x.value)
            } else {
                Err(self.wrong(format!("{name} of {}", x.kind())))
            }
        };
        let plain =
            |x: Quantity| if x.is_plain() { Ok(x.value) } else { Err(self.wrong(format!("{name} of {}", x.kind()))) };
        let first = given[0];
        self.numbers(if name == "if" { &given[..1] } else { given })?;
        let same = |value: f64| Ok(Quantity { value, ..first });
        match (name, given.len()) {
            ("if", 3) => {
                self.alike(given[1], given[2], "the two answers of one if")?;
                Ok(if self.is_yes(first)? { given[1] } else { given[2] })
            }
            ("min" | "max", _) => {
                let mut best = first;
                for other in &given[1..] {
                    self.alike(first, *other, "compared")?;
                    if (other.value < best.value) == (name == "min") && other.value != best.value {
                        best = *other;
                    }
                }
                Ok(best)
            }
            ("abs", 1) => same(first.value.abs()),
            // To whole millimetres, whole degrees and whole numbers
            ("round" | "floor" | "ceil", 1) => {
                let one = if first.is_like(&Quantity::angle(0.0)) { PI / 180.0 } else { 1.0 };
                let count = first.value / one;
                same(
                    match name {
                        "round" => count.round(),
                        "floor" => count.floor(),
                        _ => count.ceil(),
                    } * one,
                )
            }
            ("sqrt", 1) => {
                if first.length % 2 != 0 || first.angle % 2 != 0 {
                    return Err(self.wrong(format!("the root of {} measures nothing", first.kind())));
                }
                Ok(Quantity { value: first.value.sqrt(), length: first.length / 2, angle: first.angle / 2 })
            }
            ("sin", 1) => Ok(Quantity::plain(turned(first)?.sin())),
            ("cos", 1) => Ok(Quantity::plain(turned(first)?.cos())),
            ("tan", 1) => Ok(Quantity::plain(turned(first)?.tan())),
            ("asin", 1) => Ok(Quantity::angle(plain(first)?.asin())),
            ("acos", 1) => Ok(Quantity::angle(plain(first)?.acos())),
            ("atan", 1) => Ok(Quantity::angle(plain(first)?.atan())),
            ("atan2", 2) => {
                self.alike(first, given[1], "one direction")?;
                Ok(Quantity::angle(first.value.atan2(given[1].value)))
            }
            ("exp", 1) => Ok(Quantity::plain(plain(first)?.exp())),
            ("ln", 1) => Ok(Quantity::plain(plain(first)?.ln())),
            _ => Err(self.wrong(format!("there is no function {name} of {}", given.len()))),
        }
    }
}

fn truth(is: bool) -> Quantity {
    Quantity::plain(f64::from(u8::from(is)))
}
