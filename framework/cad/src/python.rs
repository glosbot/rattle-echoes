// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Values as Python writes them. Names, expressions and attributes that a design hands to Fusion hold such texts, letter by
//! letter as a design in Python would hand them over.

use std::fmt::Write;

/// `str(number)` of a float: always with a point or an exponent, `142.0` and `5e-05`.
pub fn text(number: f64) -> String {
    if number.is_nan() {
        return "nan".to_string();
    }
    if number.is_infinite() {
        return if number > 0.0 { "inf" } else { "-inf" }.to_string();
    }
    let size = number.abs();
    if size == 0.0 || (1e-4..1e16).contains(&size) {
        let digits = number.to_string();
        return if digits.contains('.') { digits } else { digits + ".0" };
    }
    // Python writes at least two digits of the exponent, and its sign.
    let whole = format!("{number:e}");
    let (digits, exponent) = whole.split_once('e').unwrap_or((&whole, "0"));
    let (sign, exponent) = exponent.strip_prefix('-').map_or(('+', exponent), |rest| ('-', rest));
    format!("{digits}e{sign}{exponent:0>2}")
}

/// `round(number, places)`: the float next to the decimal number that is next to the true value.
pub fn round(number: f64, places: usize) -> f64 {
    format!("{number:.places$}").parse().unwrap_or(number)
}

/// `sum(numbers)` of floats, as Python adds them from 3.12 on: what each step loses in its last digits is kept and added
/// at the end. Fusion runs Python 3.14, so a design that writes `sum(...)` gets these digits there; one that adds in a loop
/// with `+=` does not. In a tie the last digit decides which of two equal things a design takes.
pub fn sum(numbers: impl IntoIterator<Item = f64>) -> f64 {
    let (mut sum, mut lost) = (0.0_f64, 0.0_f64);
    for number in numbers {
        let next = sum + number;
        lost += if sum.abs() >= number.abs() { (sum - next) + number } else { (number - next) + sum };
        sum = next;
    }
    if lost != 0.0 && lost.is_finite() { sum + lost } else { sum }
}

/// `math.hypot(x, y)` and `math.dist`, as Python works them out from 3.12 on. The true length can lie exactly in the middle
/// between two floats, as for (1.44, 0.6), which is 0.12 times (12, 5). Then the order of the steps decides which one comes
/// out; `num::functions::hypot`, just as near to the truth, often takes the other one.
pub fn hypot(x: f64, y: f64) -> f64 {
    let longest = x.abs().max(y.abs());
    // Farther out the scale below is no float of full precision. No design has such lengths.
    if !(1e-300..1e300).contains(&longest) {
        return num::functions::hypot(x, y);
    }
    // The power of two that brings the longest side between a half and one.
    let scale = f64::from_bits((2045 - (longest.to_bits() >> 52)) << 52);
    let (mut squares, mut lost_products, mut lost_sums) = (1.0_f64, 0.0_f64, 0.0_f64);
    let mut add = |square: f64, lost: f64| {
        let before = squares;
        squares += square;
        lost_products += lost;
        lost_sums += (before - squares) + square;
        squares - 1.0 + (lost_products + lost_sums)
    };
    let square = |side: f64| (side * side, side.mul_add(side, -(side * side)));
    let (first, second) = (square(x.abs() * scale), square(y.abs() * scale));
    add(first.0, first.1);
    let root = add(second.0, second.1).sqrt();
    // One step of Newton's method with the exact square of the root.
    let back = square(root);
    (root + add(-back.0, -back.1) / (2.0 * root)) / scale
}

/// `repr(text)`: in single quotes, or in double ones if it holds a single one and no double one.
pub fn repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') { '"' } else { '\'' };
    let mut out = String::from(quote);
    for c in text.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => {
                if c == quote || c == '\\' {
                    out.push('\\');
                }
                out.push(c);
            }
        }
    }
    out.push(quote);
    out
}

/// A value of Python, for `json`.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// `None`
    None,
    /// `True` or `False`
    Bool(bool),
    /// A whole number.
    Int(i64),
    /// A number with a point.
    Float(f64),
    /// `str`
    Text(String),
    /// `list` or `tuple`
    List(Vec<Value>),
    /// `dict`, in its order.
    Map(Vec<(String, Value)>),
}

impl Value {
    /// `json.dumps(value)`, with the names of every `dict` in alphabetical order when they are to be `sorted`.
    pub fn json(&self, sorted: bool) -> String {
        match self {
            Value::None => "null".to_string(),
            Value::Bool(value) => value.to_string(),
            Value::Int(value) => value.to_string(),
            Value::Float(value) => text(*value),
            Value::Text(value) => quoted(value),
            Value::List(items) => {
                let items: Vec<String> = items.iter().map(|item| item.json(sorted)).collect();
                format!("[{}]", items.join(", "))
            }
            Value::Map(entries) => {
                let mut entries: Vec<&(String, Value)> = entries.iter().collect();
                if sorted {
                    entries.sort_by(|a, b| a.0.cmp(&b.0));
                }
                let entries: Vec<String> =
                    entries.iter().map(|(key, value)| format!("{}: {}", quoted(key), value.json(sorted))).collect();
                format!("{{{}}}", entries.join(", "))
            }
        }
    }
}

/// Python writes everything outside ASCII as `\u` with four digits, and what is beyond them as two of these.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            _ => {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    // Writing into a text cannot fail.
                    let _ = write!(out, "\\u{unit:04x}");
                }
            }
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats_as_python_writes_them() {
        let cases = [
            (142.0, "142.0"),
            (-0.0, "-0.0"),
            (1.35, "1.35"),
            (0.1 + 0.2, "0.30000000000000004"),
            (0.0001, "0.0001"),
            (0.00005, "5e-05"),
            (0.00001234, "1.234e-05"),
            (1e15, "1000000000000000.0"),
            (1e16, "1e+16"),
            (-1.5e300, "-1.5e+300"),
            (f64::INFINITY, "inf"),
        ];
        for (number, expected) in cases {
            assert_eq!(text(number), expected);
        }
    }

    #[test]
    fn rounding_looks_at_the_true_value_and_takes_the_even_digit() {
        // 2.675 is a little less than it looks, and 0.125 is exact.
        let cases =
            [(2.675, 2, 2.67), (0.125, 2, 0.12), (0.375, 2, 0.38), (2.5, 0, 2.0), (3.5, 0, 4.0), (-1.25, 1, -1.2)];
        for (number, places, expected) in cases {
            assert_eq!(round(number, places), expected, "{number}");
        }
    }

    /// The expected values are those of Python 3.14.7. Python 3.11 has the ones on the right, as `+` gives them.
    #[test]
    fn sums_keep_what_the_steps_lose() {
        let cases: [(&[f64], f64, f64); 5] = [
            (&[0.1; 10], 1.0, 0.9999999999999999),
            (&[0.1, 0.2, 0.3], 0.6, 0.6000000000000001),
            (&[1e16, 1.0, -1e16], 1.0, 0.0),
            (&[1e308, 1e308], f64::INFINITY, f64::INFINITY),
            (&[], 0.0, 0.0),
        ];
        for (numbers, expected, plain) in cases {
            assert_eq!(sum(numbers.iter().copied()), expected, "{numbers:?}");
            assert_eq!(numbers.iter().fold(0.0, |all, number| all + number), plain, "{numbers:?}");
        }
        assert!(sum([f64::INFINITY, f64::NEG_INFINITY]).is_nan());
        assert!(sum([-0.0, -0.0]).is_sign_positive());
    }

    /// Right triangles whose sides are whole numbers of hundredths. All values are those of Python 3.14.7; the true length lies
    /// in the middle between the value on the right and its neighbour, which 3.11 or the crate `num` answers.
    #[test]
    fn lengths_between_two_floats_end_as_in_python() {
        let cases = [
            (1.44, 0.6, 1.5599999999999998, 1.56),
            (-0.3, -0.72, 0.7799999999999999, 0.78),
            (0.15, -0.36, 0.38999999999999996, 0.39),
            (2.032, -3.81, 4.318, 4.3180000000000005),
            (8.128, 15.24, 17.272, 17.272000000000002),
        ];
        for (x, y, expected, other) in cases {
            assert_eq!(hypot(x, y), expected, "{x} and {y}");
            assert_eq!(expected.max(other).to_bits() - expected.min(other).to_bits(), 1, "{x} and {y}");
        }
        assert_eq!(num::functions::hypot(2.032, -3.81), 4.3180000000000005);
        assert_eq!(
            [hypot(3.0, 4.0), hypot(0.0, -0.0), hypot(-2.0, 0.0), hypot(3e200, 4e200)],
            [5.0, 0.0, 2.0, 4.9999999999999995e200]
        );
        assert_eq!([hypot(3e-310, 0.0), hypot(f64::INFINITY, f64::NAN)], [3e-310, f64::INFINITY]);
        // 14,000 such triangles: 3.11 answers 21 of them otherwise, and `num` 104. The digits of all of them in one number.
        let sides = [(3.0, 4.0), (5.0, 12.0), (8.0, 15.0), (7.0, 24.0), (20.0, 21.0), (12.0, 35.0), (9.0, 40.0)];
        let mut all = 0_u64;
        for k in 1..=2000 {
            for (a, b) in sides {
                let length = hypot(a * 0.01 * f64::from(k), b * 0.01 * f64::from(k));
                all = all.wrapping_mul(31).wrapping_add(length.to_bits());
            }
        }
        assert_eq!(all, 0x71c3_78de_6b19_7bce);
    }

    #[test]
    fn texts_as_python_shows_them() {
        let cases =
            [("taper", "'taper'"), ("DON'T", "\"DON'T\""), ("6\" 'x'", "'6\" \\'x\\''"), ("a\\b\n", "'a\\\\b\\n'")];
        for (text, expected) in cases {
            assert_eq!(repr(text), expected);
        }
    }

    #[test]
    fn json_as_python_writes_it() {
        let value = Value::Map(vec![
            ("b".to_string(), Value::List(vec![Value::Int(4), Value::Float(4.0), Value::None])),
            ("a".to_string(), Value::Text("ä \"x\"\n😀".to_string())),
        ]);
        let expected = "{\"a\": \"\\u00e4 \\\"x\\\"\\n\\ud83d\\ude00\", \"b\": [4, 4.0, null]}";
        assert_eq!(value.json(true), expected);
        assert!(value.json(false).starts_with("{\"b\""));
    }
}
