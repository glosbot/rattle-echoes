// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Units, and formulas like `142.0 mm - 2 * rim_width`.

use num::{Error, Result};
use std::f64::consts::PI;

/// A unit in which a number can be written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unit {
    /// As it is written after the number.
    pub name: &'static str,
    /// What it measures.
    pub kind: Kind,
    /// In millimetres or radians.
    pub size: f64,
}

/// What a unit measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A number without a unit.
    Count,
    /// Counted in millimetres.
    Length,
    /// Counted in radians.
    Angle,
}

const UNITS: [Unit; 10] = [
    Unit { name: "", kind: Kind::Count, size: 1.0 },
    Unit::MM,
    Unit::CM,
    Unit { name: "m", kind: Kind::Length, size: 1000.0 },
    Unit { name: "in", kind: Kind::Length, size: 25.4 },
    Unit { name: "inch", kind: Kind::Length, size: 25.4 },
    Unit { name: "ft", kind: Kind::Length, size: 304.8 },
    Unit { name: "micron", kind: Kind::Length, size: 0.001 },
    Unit::DEG,
    Unit { name: "rad", kind: Kind::Angle, size: 1.0 },
];

impl Unit {
    /// A millimetre.
    pub const MM: Unit = Unit { name: "mm", kind: Kind::Length, size: 1.0 };
    /// A centimetre.
    pub const CM: Unit = Unit { name: "cm", kind: Kind::Length, size: 10.0 };
    /// A degree.
    pub const DEG: Unit = Unit { name: "deg", kind: Kind::Angle, size: PI / 180.0 };

    /// One of: mm, cm, m, in, inch, ft, micron, deg, rad. The empty name stands for a count.
    pub fn named(name: &str) -> Result<Unit> {
        let unit = UNITS.iter().find(|unit| unit.name == name);
        unit.copied().ok_or_else(|| Error::refused(format!("'{name}' is not a unit")))
    }
}

/// A number of one unit in another: 1 `in` is 25.4 `mm`. An empty name stands for centimetres, as in Fusion.
pub fn convert(value: f64, from: &str, to: &str) -> Result<f64> {
    let unit = |name: &str| if name.is_empty() { Ok(Unit::CM) } else { Unit::named(name) };
    let (from, to) = (unit(from)?, unit(to)?);
    if from.kind != to.kind {
        return Err(Error::refused(format!("'{}' cannot be converted to '{}'", from.name, to.name)));
    }
    Ok(value * from.size / to.size)
}

/// The value of the parameter with this name, in millimetres or radians, and what it measures. None if there is none.
type Find<'a> = dyn Fn(&str) -> Result<Option<(f64, Kind)>> + 'a;

/// Works out a formula. The answer is in millimetres, in radians or a plain number, as `unit` says. A number without a
/// unit takes this unit where a length or an angle is needed. `find` gives the value of a parameter, if there is one.
pub(crate) fn evaluate(text: &str, unit: Unit, find: &Find) -> Result<f64> {
    let mut reader = Reader { text, rest: text, unit, find };
    let sum = reader.sum()?;
    if !reader.rest.trim_start().is_empty() {
        return Err(reader.unreadable());
    }
    let wanted = Amount::of(0.0, unit.kind);
    let value = if sum.is_plain() { sum.value * unit.size } else { sum.value };
    if !sum.is_plain() && !sum.is_like(wanted) {
        let what = match unit.kind {
            Kind::Count => "a plain number",
            Kind::Length => "a length",
            Kind::Angle => "an angle",
        };
        return Err(Error::refused(format!("the formula '{text}' does not give {what}")));
    }
    if !value.is_finite() {
        return Err(Error::refused(format!("the formula '{text}' has no value")));
    }
    Ok(value)
}

/// A number with the powers of its units: an area has length 2.
#[derive(Clone, Copy)]
struct Amount {
    value: f64,
    length: i32,
    angle: i32,
}

impl Amount {
    fn of(value: f64, kind: Kind) -> Amount {
        Amount { value, length: i32::from(kind == Kind::Length), angle: i32::from(kind == Kind::Angle) }
    }

    fn plain(value: f64) -> Amount {
        Amount::of(value, Kind::Count)
    }

    fn is_like(self, other: Amount) -> bool {
        (self.length, self.angle) == (other.length, other.angle)
    }

    fn is_plain(self) -> bool {
        self.is_like(Amount::plain(0.0))
    }
}

struct Reader<'a> {
    text: &'a str,
    /// What is still to be read.
    rest: &'a str,
    unit: Unit,
    find: &'a Find<'a>,
}

impl<'a> Reader<'a> {
    fn unreadable(&self) -> Error {
        Error::refused(format!("the formula '{}' cannot be read", self.text))
    }

    fn mixed(&self) -> Error {
        Error::refused(format!("the formula '{}' mixes units that do not fit together", self.text))
    }

    /// Steps over this sign if it comes next.
    fn next_is(&mut self, sign: &str) -> bool {
        match self.rest.trim_start().strip_prefix(sign) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    /// Takes the start of the rest as long as the characters are wanted.
    fn take(&mut self, wanted: impl Fn(char) -> bool) -> &'a str {
        let (taken, rest) = self.rest.split_at(self.rest.find(|c: char| !wanted(c)).unwrap_or(self.rest.len()));
        self.rest = rest;
        taken
    }

    fn word(&mut self) -> &'a str {
        self.rest = self.rest.trim_start();
        if self.rest.starts_with(|c: char| c.is_ascii_digit()) {
            return "";
        }
        self.take(|c| c.is_alphanumeric() || c == '_')
    }

    /// Both as the same kind: a plain number beside a length is one in the unit of the formula.
    fn alike(&self, a: Amount, b: Amount) -> Result<(Amount, Amount)> {
        let lift = |plain: Amount, other: Amount| {
            let own = Amount::of(plain.value * self.unit.size, self.unit.kind);
            if plain.is_plain() && own.is_like(other) { own } else { plain }
        };
        let (a, b) = (lift(a, b), lift(b, a));
        if a.is_like(b) { Ok((a, b)) } else { Err(self.mixed()) }
    }

    fn sum(&mut self) -> Result<Amount> {
        let mut left = self.product()?;
        loop {
            let sign = if self.next_is("+") {
                1.0
            } else if self.next_is("-") {
                -1.0
            } else {
                return Ok(left);
            };
            let right = self.product()?;
            let (a, b) = self.alike(left, right)?;
            left = Amount { value: a.value + sign * b.value, ..a };
        }
    }

    fn product(&mut self) -> Result<Amount> {
        let mut left = self.signed()?;
        loop {
            if self.next_is("*") {
                let right = self.signed()?;
                left = Amount {
                    value: left.value * right.value,
                    length: left.length + right.length,
                    angle: left.angle + right.angle,
                };
            } else if self.next_is("/") {
                let right = self.signed()?;
                left = Amount {
                    value: left.value / right.value,
                    length: left.length - right.length,
                    angle: left.angle - right.angle,
                };
            } else if self.next_is("%") {
                let right = self.signed()?;
                let (a, b) = self.alike(left, right)?;
                left = Amount { value: a.value - b.value * (a.value / b.value).floor(), ..a };
            } else {
                return Ok(left);
            }
        }
    }

    /// A sign binds less than a power: `-2^2` is -4.
    fn signed(&mut self) -> Result<Amount> {
        if self.next_is("-") {
            let amount = self.signed()?;
            return Ok(Amount { value: -amount.value, ..amount });
        }
        if self.next_is("+") {
            return self.signed();
        }
        let base = self.atom()?;
        if self.next_is("**") || self.next_is("^") {
            let power = self.signed()?;
            return self.power(base, power);
        }
        Ok(base)
    }

    fn power(&self, base: Amount, power: Amount) -> Result<Amount> {
        if !power.is_plain() || (!base.is_plain() && power.value.abs() > 100.0) {
            return Err(self.mixed());
        }
        let raised = |unit: i32| {
            let exact = f64::from(unit) * power.value;
            if exact == exact.round() { Ok(exact as i32) } else { Err(self.mixed()) }
        };
        Ok(Amount { value: base.value.powf(power.value), length: raised(base.length)?, angle: raised(base.angle)? })
    }

    fn atom(&mut self) -> Result<Amount> {
        if self.next_is("(") {
            let inside = self.sum()?;
            return if self.next_is(")") { Ok(inside) } else { Err(self.unreadable()) };
        }
        let name = self.word();
        if name.is_empty() {
            return self.number();
        }
        if self.next_is("(") {
            let mut inputs = vec![self.sum()?];
            while self.next_is(";") || self.next_is(",") {
                inputs.push(self.sum()?);
            }
            return if self.next_is(")") { self.function(name, &inputs) } else { Err(self.unreadable()) };
        }
        if let Some((value, kind)) = (self.find)(name)? {
            return Ok(Amount::of(value, kind));
        }
        if name.eq_ignore_ascii_case("pi") {
            return Ok(Amount::plain(PI));
        }
        Err(Error::refused(format!("'{name}' is not a parameter")))
    }

    fn number(&mut self) -> Result<Amount> {
        let start = self.rest;
        self.take(|c| c.is_ascii_digit());
        if self.rest.starts_with('.') {
            self.rest = &self.rest[1..];
            self.take(|c| c.is_ascii_digit());
        }
        // An `e` belongs to the number only when digits follow it.
        if let Some(rest) = self.rest.strip_prefix(['e', 'E']) {
            let digits = rest.strip_prefix(['+', '-']).unwrap_or(rest);
            if digits.starts_with(|c: char| c.is_ascii_digit()) {
                self.rest = digits;
                self.take(|c| c.is_ascii_digit());
            }
        }
        let number = &start[..start.len() - self.rest.len()];
        let value = number.parse::<f64>().map_err(|_| self.unreadable())?;
        let unit = self.word();
        match Unit::named(unit) {
            Ok(unit) => Ok(Amount::of(value * unit.size, unit.kind)),
            Err(_) => Err(self.unreadable()),
        }
    }

    fn function(&self, name: &str, inputs: &[Amount]) -> Result<Amount> {
        if let ("max" | "min", [first, others @ ..]) = (name, inputs) {
            let mut best = *first;
            for other in others {
                let (a, b) = self.alike(best, *other)?;
                best = if (b.value > a.value) == (name == "max") { b } else { a };
            }
            return Ok(best);
        }
        if let ("pow", [base, power]) = (name, inputs) {
            return self.power(*base, *power);
        }
        let [input] = inputs else {
            return Err(self.unreadable());
        };
        let x = input.value;
        // The number of a length depends on its unit, so only a plain number can be rounded or be a power.
        let plain = |value: f64| if input.is_plain() { Ok(Amount::plain(value)) } else { Err(self.mixed()) };
        let turn = |value: f64| match (input.length, input.angle) {
            (0, 0 | 1) => Ok(Amount::plain(value)),
            _ => Err(self.mixed()),
        };
        let angle = |value: f64| plain(value).map(|amount| Amount { angle: 1, ..amount });
        match name {
            "sin" => turn(x.sin()),
            "cos" => turn(x.cos()),
            "tan" => turn(x.tan()),
            "asin" => angle(x.asin()),
            "acos" => angle(x.acos()),
            "atan" => angle(x.atan()),
            "abs" => Ok(Amount { value: x.abs(), ..*input }),
            "sign" => Ok(Amount::plain(if x == 0.0 { 0.0 } else { x.signum() })),
            "sqrt" => self.power(*input, Amount::plain(0.5)),
            "floor" => plain(x.floor()),
            "ceil" => plain(x.ceil()),
            "round" => plain(x.round()),
            "exp" => plain(x.exp()),
            "ln" => plain(x.ln()),
            "log" => plain(x.log10()),
            _ => Err(Error::refused(format!("'{name}' is not a function for formulas"))),
        }
    }
}

/// A number with at most ten digits and without zeros at its end.
pub(crate) fn short(value: f64) -> String {
    let text = format!("{value:.9e}");
    let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
    let power = power.parse::<i32>().unwrap_or(0);
    let clean = |text: &str| match text.contains('.') {
        true => text.trim_end_matches('0').trim_end_matches('.').to_string(),
        false => text.to_string(),
    };
    if (-4..10).contains(&power) {
        return clean(&format!("{value:.*}", (9 - power) as usize));
    }
    format!("{}e{power}", clean(digits))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(text: &str, unit: &str) -> Result<f64> {
        let find = |name: &str| {
            Ok(match name {
                "wall" => Some((2.0, Kind::Length)),
                "lean" => Some((PI / 4.0, Kind::Angle)),
                "count" => Some((3.0, Kind::Count)),
                _ => None,
            })
        };
        evaluate(text, Unit::named(unit)?, &find)
    }

    #[test]
    fn numbers_take_the_unit_that_is_asked_for() {
        assert_eq!(value("5", "mm"), Ok(5.0));
        assert_eq!(value("5", "cm"), Ok(50.0));
        assert_eq!(value("1.35 mm", "cm"), Ok(1.35));
        assert_eq!(value("2in", "mm"), Ok(50.8));
        assert_eq!(value(" .5e1 mm ", "mm"), Ok(5.0));
        assert_eq!(value("180 deg", "rad"), Ok(PI));
        assert_eq!(value("180", "deg"), Ok(PI));
        assert_eq!(value("7", ""), Ok(7.0));
        assert_eq!(value("2 * wall + 1", "cm"), Ok(14.0));
    }

    #[test]
    fn arithmetic_has_the_usual_order() {
        for (text, wanted) in [
            ("142.0 mm - 2 * wall", 138.0),
            ("1 + 2 * 3 ^ 2", 19.0),
            ("-2 ^ 2", -4.0),
            ("2 ** 3 ** 2", 512.0),
            ("2 ^ -1", 0.5),
            ("10 - 4 - 3", 3.0),
            ("(10 - 4) / 3 * wall", 4.0),
            ("-7 % 4", 1.0),
            ("wall * tan(lean)", 2.0),
            ("sqrt(wall * wall + 0 mm * 1 mm)", 2.0),
            ("max(1 mm; wall, 0.1 cm)", 2.0),
            ("min(4 mm; wall)", 2.0),
            ("wall * floor(count / 2)", 2.0),
            ("abs(-wall) * sign(-3) * -1", 2.0),
            ("pow(wall; 2) / 1 mm", 4.0),
            ("wall * PI / pi", 2.0),
        ] {
            assert!((value(text, "mm").unwrap() - wanted).abs() < 1e-12, "{text}: {:?}", value(text, "mm"));
        }
        assert!((value("asin(1)", "deg").unwrap() - PI / 2.0).abs() < 1e-15);
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        for text in [
            "",
            "1 +",
            "(1",
            "1)",
            "2 wall",
            "wall * wall",
            "wall + lean",
            "lean",
            "floor(wall)",
            "1 / 0",
            "ln(-1)",
            "nothing",
            "nothing(1)",
            "sin()",
            "sin(1; 2)",
            "wall ^ 0.5",
            "2 ^ wall",
            "1 mm 2 mm",
            "5 parsec",
            "2..3",
        ] {
            assert!(value(text, "mm").is_err(), "{text}: {:?}", value(text, "mm"));
        }
        assert!(value("wall", "").is_err());
    }

    #[test]
    fn units_are_converted() {
        assert_eq!(convert(1.0, "in", "mm"), Ok(25.4));
        assert_eq!(convert(2.5, "", "mm"), Ok(25.0));
        assert!((convert(PI, "rad", "deg").unwrap() - 180.0).abs() < 1e-12);
        assert!(convert(1.0, "mm", "deg").is_err());
        assert!(convert(1.0, "", "deg").is_err());
        assert!(convert(1.0, "mile", "mm").is_err());
    }

    #[test]
    fn numbers_are_written_shortly() {
        let cases = [
            (1.35, "1.35"),
            (100.0, "100"),
            (0.0, "0"),
            (-0.1 - 0.2, "-0.3"),
            (1.0 / 3.0, "0.3333333333"),
            (1234567890.4, "1234567890"),
            (12345678901.0, "1.23456789e10"),
            (0.00001, "1e-5"),
        ];
        for (value, wanted) in cases {
            assert_eq!(short(value), wanted);
        }
    }
}
