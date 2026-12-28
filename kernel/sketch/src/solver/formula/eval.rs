// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Works out the tree of a formula, checking the units.

use std::collections::BTreeMap;

use num::{Error, Result};

use super::parse::{Function, Node};
use super::quantity::{Quantity, Unit};

/// Two values of a comparison closer than this, relative to the larger one or to 1, count as equal, so that rounding
/// does not tell `0.1 + 0.2` from `0.3`.
const EQUAL: f64 = 1e-12;

/// An angle in degrees this close to a whole number (relative) is that number for `floor`, `ceil` and `round`: the way
/// through radians would otherwise make `floor(30 deg)` 29.
const WHOLE_DEGREES: f64 = 1e-12;

/// The values of the names.
pub(crate) type Names = BTreeMap<String, Quantity>;

fn finite(value: f64, unit: Unit) -> Result<Quantity> {
    if value.is_finite() {
        Ok(Quantity { value, unit })
    } else {
        Err(Error::refused("a result is not a finite number"))
    }
}

fn number(value: f64) -> Result<Quantity> {
    finite(value, Unit::NUMBER)
}

/// Both values in one unit: a bare number beside a length counts as millimetres, beside an angle as degrees.
fn matched(a: Quantity, b: Quantity, what: &str) -> Result<(f64, f64, Unit)> {
    if a.unit == b.unit {
        Ok((a.value, b.value, a.unit))
    } else if a.unit == Unit::NUMBER && b.unit == Unit::LENGTH {
        Ok((a.value, b.value, b.unit))
    } else if a.unit == Unit::LENGTH && b.unit == Unit::NUMBER {
        Ok((a.value, b.value, a.unit))
    } else if a.unit == Unit::NUMBER && b.unit == Unit::ANGLE {
        Ok((a.value.to_radians(), b.value, b.unit))
    } else if a.unit == Unit::ANGLE && b.unit == Unit::NUMBER {
        Ok((a.value, b.value.to_radians(), a.unit))
    } else {
        let (a, b) = (a.unit.describe(), b.unit.describe());
        Err(Error::refused(format!("{what} cannot take {a} and {b}")))
    }
}

/// The value of a part that the parser knows to be a value.
pub(crate) fn evaluate_node(node: &Node, names: &Names) -> Result<Quantity> {
    match node {
        Node::Number(v) => number(*v),
        Node::Name(n) => match names.get(n) {
            Some(q) => finite(q.value, q.unit),
            None => Err(Error::refused(format!("unknown name {n}"))),
        },
        Node::Suffix(inner, factor, unit) => {
            let q = evaluate_node(inner, names)?;
            if q.unit != Unit::NUMBER {
                return Err(Error::refused(format!("a unit cannot be put behind {}", q.unit.describe())));
            }
            finite(q.value * factor, *unit)
        }
        Node::Negative(inner) => {
            let q = evaluate_node(inner, names)?;
            finite(-q.value, q.unit)
        }
        Node::Chain(first, rest) => {
            let mut left = evaluate_node(first, names)?;
            for (op, right) in rest {
                left = operate(op, left, evaluate_node(right, names)?)?;
            }
            Ok(left)
        }
        Node::Power(base, exponent) => power(evaluate_node(base, names)?, evaluate_node(exponent, names)?),
        Node::Call(Function::If, list) => {
            let taken = if holds(&list[0], names)? { &list[1] } else { &list[2] };
            evaluate_node(taken, names)
        }
        Node::Call(function, list) => {
            let mut values = Vec::with_capacity(list.len());
            for argument in list {
                values.push(evaluate_node(argument, names)?);
            }
            call(*function, &values)
        }
        Node::Compare(..) | Node::Not(_) | Node::All(_) | Node::Any(_) => {
            Err(Error::broken("a condition stands where the parser promised a value"))
        }
    }
}

/// Whether a condition holds. `and` and `or` stop as soon as the answer is known.
fn holds(node: &Node, names: &Names) -> Result<bool> {
    match node {
        Node::Compare(op, a, b) => {
            let (a, b, _) = matched(evaluate_node(a, names)?, evaluate_node(b, names)?, "a comparison")?;
            let equal = (a - b).abs() <= EQUAL * a.abs().max(b.abs()).max(1.0);
            Ok(match *op {
                "<" => a < b && !equal,
                "<=" => a < b || equal,
                ">" => a > b && !equal,
                ">=" => a > b || equal,
                "==" => equal,
                _ => !equal,
            })
        }
        Node::Not(inner) => Ok(!holds(inner, names)?),
        Node::All(list) => {
            for part in list {
                if !holds(part, names)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        Node::Any(list) => {
            for part in list {
                if holds(part, names)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        _ => Err(Error::broken("a value stands where the parser promised a condition")),
    }
}

fn operate(op: &str, a: Quantity, b: Quantity) -> Result<Quantity> {
    if matches!(op, "/" | "%") && b.value == 0.0 {
        return Err(Error::refused("division by zero"));
    }
    match op {
        "*" => finite(a.value * b.value, a.unit.combine(1, b.unit, 1)?),
        "/" => finite(a.value / b.value, a.unit.combine(1, b.unit, -1)?),
        _ => {
            let (x, y, unit) = matched(a, b, &format!("'{op}'"))?;
            let value = match op {
                "+" => x + y,
                "-" => x - y,
                _ => x % y,
            };
            finite(value, unit)
        }
    }
}

fn power(base: Quantity, exponent: Quantity) -> Result<Quantity> {
    let e = exponent.number().map_err(|_| Error::refused("an exponent has to be a bare number"))?;
    let unit = if base.unit == Unit::NUMBER {
        Unit::NUMBER
    } else if e.fract() == 0.0 && e.abs() <= f64::from(i16::MAX) {
        base.unit.combine(e as i32, Unit::NUMBER, 0)?
    } else {
        return Err(Error::refused("a value with a unit takes only a whole number as exponent"));
    };
    if base.value == 0.0 && e < 0.0 {
        return Err(Error::refused("division by zero: zero to a negative power"));
    }
    if base.value < 0.0 && e.fract() != 0.0 {
        return Err(Error::refused("a negative number to a broken power has no real value"));
    }
    finite(base.value.powf(e), unit)
}

/// A function other than `if`, with as many arguments as the parser has checked.
fn call(function: Function, list: &[Quantity]) -> Result<Quantity> {
    let a = list[0];
    match function {
        Function::Sin => number(a.angle()?.sin()),
        Function::Cos => number(a.angle()?.cos()),
        Function::Tan => number(a.angle()?.tan()),
        Function::Asin | Function::Acos => {
            let x = a.number()?;
            if !(-1.0..=1.0).contains(&x) {
                return Err(Error::refused(format!("asin and acos need a number from -1 to 1, not {x}")));
            }
            finite(if function == Function::Asin { x.asin() } else { x.acos() }, Unit::ANGLE)
        }
        Function::Atan => finite(a.number()?.atan(), Unit::ANGLE),
        Function::Atan2 => {
            let (y, x, _) = matched(a, list[1], "atan2")?;
            if x == 0.0 && y == 0.0 {
                return Err(Error::refused("atan2 of two zeros has no direction"));
            }
            finite(y.atan2(x), Unit::ANGLE)
        }
        Function::Sqrt => {
            if a.unit.length % 2 != 0 || a.unit.angle % 2 != 0 {
                return Err(Error::refused(format!("there is no square root of {}", a.unit.describe())));
            }
            if a.value < 0.0 {
                return Err(Error::refused("the square root of a negative value"));
            }
            finite(a.value.sqrt(), Unit { length: a.unit.length / 2, angle: a.unit.angle / 2 })
        }
        Function::Abs => finite(a.value.abs(), a.unit),
        Function::Sign => number(if a.value == 0.0 { 0.0 } else { a.value.signum() }),
        Function::Floor => whole(a, f64::floor),
        Function::Ceil => whole(a, f64::ceil),
        Function::Round => whole(a, f64::round),
        Function::Min | Function::Max | Function::Hypot => several(function, list),
        Function::Exp => number(a.number()?.exp()),
        Function::Ln | Function::Log => {
            let x = a.number()?;
            if !(x > 0.0) {
                return Err(Error::refused(format!("a logarithm needs a number above zero, not {x}")));
            }
            number(if function == Function::Ln { x.ln() } else { x.log10() })
        }
        Function::If => Err(Error::broken("if is worked out before its arguments")),
    }
}

/// Rounds in millimetres and degrees.
fn whole(a: Quantity, round: fn(f64) -> f64) -> Result<Quantity> {
    if a.unit.angle == 0 {
        return finite(round(a.value), a.unit);
    }
    let mut shown = a.shown();
    if (shown - shown.round()).abs() <= WHOLE_DEGREES * shown.abs().max(1.0) {
        shown = shown.round();
    }
    finite(round(shown) * (std::f64::consts::PI / 180.0).powi(a.unit.angle), a.unit)
}

/// `min`, `max` and `hypot`: all arguments in one unit.
fn several(function: Function, list: &[Quantity]) -> Result<Quantity> {
    // The first argument that has a unit decides it for all the bare numbers.
    let unit = list.iter().map(|q| q.unit).find(|u| *u != Unit::NUMBER).unwrap_or(Unit::NUMBER);
    let zero = Quantity { value: 0.0, unit };
    let mut result: Option<f64> = None;
    for q in list {
        let (_, value, _) = matched(zero, *q, "min, max or hypot")?;
        result = Some(match (result, function) {
            (None, Function::Hypot) => value.abs(),
            (None, _) => value,
            (Some(r), Function::Min) => r.min(value),
            (Some(r), Function::Max) => r.max(value),
            (Some(r), _) => r.hypot(value),
        });
    }
    finite(result.unwrap_or(0.0), unit)
}
