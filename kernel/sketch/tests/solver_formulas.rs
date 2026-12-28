// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Every expected value is worked out by hand; the comments say how.

use std::f64::consts::{E, PI};

use num::{Error, Fault};
use sketch::solver::formula::{Formulas, Quantity, Unit, evaluate, needs, text};

fn q(value: f64, unit: Unit) -> Quantity {
    Quantity { value, unit }
}

fn known() -> Vec<(String, Quantity)> {
    vec![
        ("d0".to_string(), q(20.0, Unit::LENGTH)),
        ("a0".to_string(), q(PI / 6.0, Unit::ANGLE)),
        ("n".to_string(), q(4.0, Unit::NUMBER)),
    ]
}

/// The value and unit of a formula, within rounding.
fn is(formula: &str, value: f64, unit: Unit) {
    let got = evaluate(formula, &known()).unwrap_or_else(|e| panic!("{formula}: {e}"));
    assert_eq!(got.unit, unit, "{formula}");
    assert!((got.value - value).abs() <= 1e-12 * value.abs().max(1.0), "{formula}: {} not {value}", got.value);
}

fn num(formula: &str, value: f64) {
    is(formula, value, Unit::NUMBER);
}

fn mm(formula: &str, value: f64) {
    is(formula, value, Unit::LENGTH);
}

fn deg(formula: &str, degrees: f64) {
    is(formula, degrees * PI / 180.0, Unit::ANGLE);
}

/// The formula is refused and the text has `part` in it.
fn refused(formula: &str, part: &str) {
    let e = evaluate(formula, &known()).expect_err(formula);
    assert_eq!(e.fault, Fault::Refused, "{formula}: {e}");
    assert!(e.text.contains(part), "{formula}: {e}");
}

fn has(e: Error, fault: Fault, part: &str) {
    assert_eq!(e.fault, fault, "{e}");
    assert!(e.text.contains(part), "{e}");
}

#[test]
fn precedence_and_numbers() {
    num("1 + 2 * 3", 7.0);
    num("(1 + 2) * 3", 9.0);
    num("10 - 4 - 3", 3.0);
    num("24 / 4 / 2", 3.0);
    num("7 % 4", 3.0);
    num("-7 % 4", -3.0);
    // 2^(3^2) = 2^9
    num("2^3^2", 512.0);
    num("-2^2", -4.0);
    num("(-2)^2", 4.0);
    num("2^-2", 0.25);
    num("2 * -3", -6.0);
    num("--3 + +2", 5.0);
    num(".5 + 1. + 1.5", 3.0);
    num("1e-3 * 2E+3", 2.0);
    num("PI + E", PI + E);
}

#[test]
fn units() {
    mm("2 in", 50.8);
    mm("1in", 25.4);
    mm("1 ft + 1 m + 1 cm + 1 um + 1 mm", 304.8 + 1000.0 + 10.0 + 0.001 + 1.0);
    mm("(3+4) mm", 7.0);
    deg("90 deg", 90.0);
    is("2 rad", 2.0, Unit::ANGLE);
    mm("2 * d0 + 5 mm", 45.0);
    // a bare number counts as mm beside a length, as degrees beside an angle
    mm("d0 + 5", 25.0);
    mm("5 - d0", -15.0);
    deg("a0 + 60", 90.0);
    deg("60 - a0", 30.0);
    num("d0 / 1 in * 1.27", 1.0);
    is("d0 * d0", 400.0, Unit { length: 2, angle: 0 });
    is("(10 mm)^2", 100.0, Unit { length: 2, angle: 0 });
    is("d0^-1", 0.05, Unit { length: -1, angle: 0 });
    is("d0^0", 1.0, Unit::NUMBER);
    mm("sqrt(d0 * d0)", 20.0);
    // arc of 20 mm radius over 30 degrees
    mm("d0 * (a0 / 1 rad)", 20.0 * PI / 6.0);
    refused("d0 + a0", "a length and an angle");
    refused("d0 * d0 + 1", "mm^2");
    refused("10 mm^2", "(10 mm)^2");
    refused("(2 mm) deg", "behind a length");
    refused("d0^0.5", "whole number");
    refused("2^d0", "bare number");
    refused("sqrt(d0)", "square root");
    refused("(1 mm)^1000", "too large");
}

#[test]
fn functions() {
    num("sin(30)", 0.5);
    num("sin(a0)", 0.5);
    num("cos(PI * 1 rad)", -1.0);
    num("tan(45 deg)", 1.0);
    deg("asin(0.5)", 30.0);
    deg("acos(0.5)", 60.0);
    deg("atan(1)", 45.0);
    deg("atan2(1; -1)", 135.0);
    deg("atan2(d0, 20)", 45.0);
    num("sqrt(16)", 4.0);
    mm("abs(-d0)", 20.0);
    num("sign(-d0) + sign(0) + sign(3) * 10", 9.0);
    mm("floor(d0 / 3)", 6.0);
    mm("ceil(d0 / 3)", 7.0);
    mm("round(2.5 mm) + round(-2.5 mm)", 0.0);
    num("round(2.5)", 3.0);
    deg("floor(a0)", 30.0);
    deg("ceil(a0)", 30.0);
    deg("round(30.4 deg)", 30.0);
    mm("min(d0; 3; 7 mm)", 3.0);
    mm("max(3, d0)", 20.0);
    deg("max(10; a0)", 30.0);
    num("min(2)", 2.0);
    num("hypot(3; 4)", 5.0);
    mm("hypot(2 mm; 3; 6)", 7.0);
    num("exp(1)", E);
    num("ln(E^2)", 2.0);
    num("log(1000)", 3.0);
    refused("sin(d0)", "an angle is needed");
    refused("asin(2)", "-1 to 1");
    refused("atan(d0)", "a number is needed");
    refused("atan2(0; 0)", "two zeros");
    refused("min(d0; a0)", "a length and an angle");
    refused("exp(d0)", "a number is needed");
    refused("ln(0)", "above zero");
    refused("log(-1)", "above zero");
    refused("sin(1; 2)", "takes 1 arguments, not 2");
    refused("atan2(1)", "takes 2 arguments, not 1");
    refused("max()", "at least 1");
    refused("foo(1)", "no function called foo");
}

#[test]
fn conditions() {
    mm("if(d0 > 10; 1 mm; 2 mm)", 1.0);
    mm("if(d0 < 10; 1 mm; 2 mm)", 2.0);
    num("if(n >= 4 and n <= 4; 1; 0)", 1.0);
    num("if(n > 4 or n != 4; 1; 0)", 0.0);
    num("if(not (n == 5) and (n > 1 or 1/0 > 0); 1; 0)", 1.0);
    // rounding does not make 0.1 + 0.2 differ from 0.3
    num("if(0.1 + 0.2 == 0.3; 1; 0)", 1.0);
    num("if(0.1 + 0.2 > 0.3; 1; 0)", 0.0);
    num("if(d0 == 20; 1; 0)", 1.0);
    // the other branch is not worked out
    num("if(n != 0; 1; 1/0)", 1.0);
    num("if(n == 0 and 1/0 > 1; 1; 2)", 2.0);
    refused("if(n; 1; 2)", "condition");
    refused("n > 1", "a value is needed");
    refused("1 + (n > 1)", "a value is needed");
    refused("if(1 < 2 < 3; 1; 2)", "chained");
    refused("if(d0 > a0; 1; 2)", "a comparison");
}

#[test]
fn what_cannot_be_read_or_worked_out() {
    refused("", "the end");
    refused("1 +", "a value is needed, not the end");
    refused("(1", "')'");
    refused("1)", "the end of the formula");
    refused("2 n", "the end of the formula");
    refused("n mm", "the end of the formula");
    refused("1 $ 2", "'$'");
    refused("sin + 1", "a function");
    refused("mm + 1", "a unit");
    refused("1e999", "too large");
    refused("1/0", "division by zero");
    refused("1 % 0", "division by zero");
    refused("0^-1", "division by zero");
    refused("sqrt(-1)", "negative");
    refused("(-8)^(1/3)", "no real value");
    refused("exp(1000)", "finite");
    refused("1e308 * 10", "finite");
    let deep = format!("{}1{}", "(".repeat(100_000), ")".repeat(100_000));
    refused(&deep, "deep");
    refused(&format!("{}1", "-".repeat(100_000)), "deep");
    refused(&format!("{}1", "2^".repeat(100_000)), "deep");
    refused(&format!("if({}1<2; 1; 2)", "not ".repeat(100_000)), "deep");
    num(&format!("{}1{}", "(".repeat(150), ")".repeat(150)), 1.0);
    // a long sum is not deep
    num(&format!("0{}", " + 1".repeat(100_000)), 100_000.0);
    has(evaluate("x + 1", &[]).unwrap_err(), Fault::Refused, "unknown name x in formula \"x + 1\"");
    let twice = [known(), known()].concat();
    has(evaluate("1", &twice).unwrap_err(), Fault::Refused, "twice");
}

#[test]
fn as_dimensions() {
    let five = q(5.0, Unit::NUMBER);
    assert_eq!(five.length(), Ok(5.0));
    assert_eq!(five.angle(), Ok(5.0 * PI / 180.0));
    assert_eq!(five.number(), Ok(5.0));
    assert_eq!(q(2.0, Unit::LENGTH).length(), Ok(2.0));
    assert_eq!(q(2.0, Unit::ANGLE).angle(), Ok(2.0));
    has(q(1.0, Unit::ANGLE).length().unwrap_err(), Fault::Refused, "a length is needed, not an angle");
    has(q(1.0, Unit::LENGTH).angle().unwrap_err(), Fault::Refused, "an angle is needed, not a length");
    has(q(1.0, Unit::LENGTH).number().unwrap_err(), Fault::Refused, "a number is needed");
}

#[test]
fn names_needed() {
    assert_eq!(needs("2 * b + a - b + PI + sin(c)").unwrap(), ["b", "a", "c"]);
    assert_eq!(needs("if(x > 1; y; z)").unwrap(), ["x", "y", "z"]);
    assert_eq!(needs("2 mm").unwrap(), Vec::<String>::new());
    has(needs("2 +").unwrap_err(), Fault::Refused, "2 +");
}

#[test]
fn formulas_in_order_of_need() {
    let mut f = Formulas::default();
    f.set("width", "2 * height + 5 mm").unwrap();
    f.set("höhe_2", "width / 3").unwrap();
    f.set("height", "d0 / 2").unwrap();
    assert_eq!(f.names(), ["width", "höhe_2", "height"]);
    // height = 10, width = 25, höhe_2 = 25/3
    let v = f.values(&known()).unwrap();
    assert_eq!(v[0], ("height".to_string(), q(10.0, Unit::LENGTH)));
    assert_eq!(v[1], ("width".to_string(), q(25.0, Unit::LENGTH)));
    assert_eq!(v[2], ("höhe_2".to_string(), q(25.0 / 3.0, Unit::LENGTH)));
    // replacing keeps the place
    f.set("height", "1 in").unwrap();
    assert_eq!(f.names(), ["width", "höhe_2", "height"]);
    assert_eq!(f.values(&[]).unwrap()[1].1, q(2.0 * 25.4 + 5.0, Unit::LENGTH));
    assert!(f.remove("höhe_2"));
    assert!(!f.remove("höhe_2"));
    assert_eq!(f.names(), ["width", "height"]);
}

#[test]
fn formulas_that_cannot_be() {
    let mut f = Formulas::default();
    for bad in ["", "2x", "a b", "a-b", "sin", "mm", "in", "PI", "E", "if", "and", "not"] {
        has(f.set(bad, "1").unwrap_err(), Fault::Refused, "name");
    }
    has(f.set("a", "1 +").unwrap_err(), Fault::Refused, "a: a value is needed");
    assert!(f.names().is_empty());
    f.set("_x1", "1").unwrap();
    f.set("a", "b + 1").unwrap();
    has(f.values(&[]).unwrap_err(), Fault::Refused, "unknown name b in a = \"b + 1\"");
    f.set("b", "c").unwrap();
    f.set("c", "if(1 < 2; 1; a)").unwrap();
    assert_eq!(f.values(&[]).unwrap_err().text, "a needs b, b needs c, c needs a");
    f.set("c", "c").unwrap();
    assert_eq!(f.values(&[]).unwrap_err().text, "c needs c");
    f.set("c", "1/0").unwrap();
    has(f.values(&[]).unwrap_err(), Fault::Refused, "c: division by zero");
    f.set("c", "1").unwrap();
    has(f.values(&[("a".to_string(), q(1.0, Unit::NUMBER))]).unwrap_err(), Fault::Refused, "also given");
}

#[test]
fn a_long_row_of_formulas() {
    let mut f = Formulas::default();
    for i in 0..3000 {
        f.set(&format!("v{i}"), &format!("v{} + 1", i + 1)).unwrap();
    }
    f.set("v3000", "0").unwrap();
    let v = f.values(&[]).unwrap();
    assert_eq!((v[3000].0.as_str(), v[3000].1.value), ("v0", 3000.0));
}

#[test]
fn texts() {
    let k = known();
    let t = |template: &str| text(template, &k).unwrap_or_else(|e| panic!("{template}: {e}"));
    assert_eq!(t("Width {d0:.2} mm"), "Width 20.00 mm");
    assert_eq!(t("{d0 / 3} and {d0 / 2}"), "6.666667 and 10");
    assert_eq!(t("{a0}° {a0:.1:rad}"), "30° 0.5");
    // 20 / 25.4 = 0.787...
    assert_eq!(t("{d0:.1:in} in"), "0.8 in");
    assert_eq!(t("{d0:cm}"), "2");
    assert_eq!(t("{90:rad}"), "1.570796");
    assert_eq!(t("{{n}} = {n:.0}; {max(n; 9)}"), "{n} = 4; 9");
    assert_eq!(t("{-0.0000001} {-0.001:.1} {-2.5:.1}"), "0 0.0 -2.5");
    assert_eq!(t("{d0 * d0}"), "400");
    assert_eq!(t("{1/3:.15}"), "0.333333333333333");
    assert_eq!(t(""), "");
    for (bad, part) in [
        ("{n", "not closed"),
        ("{n{n}", "not closed"),
        ("n}", "without"),
        ("{}", "the end"),
        ("{n:.16}", "decimals"),
        ("{n:.x}", "decimals"),
        ("{n:yd}", "no unit"),
        ("{n:.1:mm:2}", "too many"),
        ("{a0:mm}", "a length is needed"),
    ] {
        has(text(bad, &k).unwrap_err(), Fault::Refused, part);
    }
    has(text("{zz}", &k).unwrap_err(), Fault::Refused, "zz");
}
