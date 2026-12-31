// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Formulas: values worked out by hand, units, and what is refused.

use history::{Quantity, evaluate, names, renamed};
use num::{Error, Result};
use std::f64::consts::PI;

fn value(text: &str) -> Result<Quantity> {
    evaluate(text, &mut |name| match (name.step.as_deref(), name.name.as_str()) {
        (None, "long") => Ok(Quantity::length(60.0)),
        (None, "n") => Ok(Quantity::plain(4.0)),
        (None, "lean") => Ok(Quantity::angle(PI / 6.0)),
        (Some("Base plate"), "height") => Ok(Quantity::length(8.0)),
        (Some("Weigh"), "volume") => Ok(Quantity { value: 27.0, length: 3, angle: 0 }),
        _ => Err(Error::name(format!("nothing is called {name}"))),
    })
}

#[test]
fn numbers_with_units() {
    for (text, expected) in [
        ("12", Quantity::plain(12.0)),
        ("1 in", Quantity::length(25.4)),
        ("1.5 cm + 2mm", Quantity::length(17.0)),
        ("0.5 m", Quantity::length(500.0)),
        ("250 um", Quantity::length(0.25)),
        ("180 deg", Quantity::angle(PI)),
        ("90°", Quantity::angle(PI / 2.0)),
        ("2 rad", Quantity::angle(2.0)),
        ("1e2 mm", Quantity::length(100.0)),
        (".5", Quantity::plain(0.5)),
    ] {
        let found = value(text).unwrap();
        assert!(found.is_like(&expected) && (found.value - expected.value).abs() < 1e-12, "{text}: {found}");
    }
}

#[test]
fn from_weak_to_strong() {
    for (text, expected) in [
        ("1 + 2 * 3", 7.0),
        ("(1 + 2) * 3", 9.0),
        ("2 ^ 3 ^ 2", 512.0),
        ("-2 ^ 2", -4.0),
        ("2 ^ -1", 0.5),
        ("7 % 3", 1.0),
        ("-1 % 3", 2.0),
        ("8 / 4 / 2", 1.0),
        ("1 < 2 and 3 >= 3", 1.0),
        ("not 1 > 2 or no", 1.0),
        ("1 == 2 or 2 != 2", 0.0),
        ("yes and not no", 1.0),
        ("round(2.5) + floor(-0.5) + ceil(0.2)", 3.0),
        ("max(1, 5, 3) - min(4, 2)", 3.0),
        ("sqrt(16) + abs(-3)", 7.0),
        ("sin(30 deg) + cos(pi / 3)", 1.0),
        ("n * 2", 8.0),
    ] {
        let found = value(text).unwrap();
        assert!(found.is_plain() && (found.value - expected).abs() < 1e-12, "{text}: {found}");
    }
}

#[test]
fn what_measures_what() {
    for (text, length, angle, expected) in [
        ("long * long", 2, 0, 3600.0),
        ("long ^ 3", 3, 0, 216_000.0),
        ("long / 2 mm", 0, 0, 30.0),
        ("sqrt(long * 15 mm)", 1, 0, 30.0),
        ("'Base plate'.height * 2", 1, 0, 16.0),
        ("Weigh.volume / 9 mm²", 1, 0, 3.0),
        ("atan2(1 mm, 1 mm)", 0, 1, PI / 4.0),
        ("round(lean * 1.01)", 0, 1, PI / 6.0),
        ("if(n > 3, 1 mm, 2 mm)", 1, 0, 1.0),
        ("n * (long + 5 mm)", 1, 0, 260.0),
    ] {
        let found = value(text).unwrap();
        assert_eq!((found.length, found.angle), (length, angle), "{text}");
        assert!((found.value - expected).abs() < 1e-9, "{text}: {found}");
    }
    assert_eq!(value("long").unwrap().in_unit("cm").unwrap(), 6.0);
    assert!(value("long").unwrap().in_unit("deg").is_err());
}

#[test]
fn the_other_answer_of_an_if_may_divide_by_nothing() {
    assert_eq!(value("if(n > 4, long / (n - 4), 7 mm)").unwrap().value, 7.0);
    assert!(value("long / (n - 4)").is_err());
}

#[test]
fn refused() {
    for text in [
        "",
        "1 +",
        "(1",
        "1)",
        "1 2",
        "3 + 5 mm",
        "long + lean",
        "long < 3",
        "sqrt(long)",
        "sqrt(-1)",
        "sin(long)",
        "5 yard",
        "what",
        "f(1)",
        "min()",
        "long ^ 0.5",
        "long and 1",
        "1 $ 2",
        "'open",
        "1 / 0",
        "5 / (1 / 0)",
        "atan(1 / 0)",
        "asin(2)",
        "(1/0) > 5",
        "min(1 / 0, 5)",
        "(1 / 0) ^ -1",
        "1e999",
        "ln(0)",
        "0 ^ -1",
        "Base.",
        "1..2",
    ] {
        assert!(value(text).is_err(), "{text} gives {:?}", value(text));
    }
    let deep = "(".repeat(100_000) + "1";
    assert!(value(&deep).is_err());
    assert!(value(&"-".repeat(100_000)).is_err());
}

#[test]
fn other_names() {
    let text = "long*2 + 'Base plate'.height - max( long , 3 mm)  + long_one + mm";
    let new = renamed(text, &|name| {
        let mut other = name.clone();
        if name.step.is_none() && name.name == "long" {
            other.name = "size".into();
        } else if name.step.as_deref() == Some("Base plate") {
            other.step = Some("Foot".into());
        } else {
            return None;
        }
        Some(other)
    });
    assert_eq!(new.unwrap(), "size*2 + Foot.height - max( size , 3 mm)  + long_one + mm");
    let all: Vec<String> = names("a + 'B c'.d * 2 mm - sin(e) + pi").unwrap().iter().map(ToString::to_string).collect();
    assert_eq!(all, ["a", "'B c'.d", "e"]);
}
