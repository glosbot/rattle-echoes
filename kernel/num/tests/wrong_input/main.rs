// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Wrong input to the numbers: a harmless answer, never a panic and never a call without end.

use num::{Error, Fault, Matrix, Vec2, Vec3, functions, root, root_of_system, solve};

const NAN: f64 = f64::NAN;
const INF: f64 = f64::INFINITY;
const NUMBERS: [f64; 12] = [NAN, INF, -INF, 0.0, -0.0, 1.0, -1.0, 1e300, -1e300, f64::MAX, 1e-300, 5e-324];

#[test]
fn vectors_without_a_direction() {
    for x in [NAN, INF, -INF, 0.0] {
        assert_eq!(Vec3::new(x, 0.0, 0.0).unit(), None, "{x}");
        assert_eq!(Vec2::new(0.0, x).unit(), None, "{x}");
    }
    // The longest and the shortest ones still have one
    for x in [1e300, -1e300, 1e-300] {
        let unit = Vec3::new(x, x, 0.0).unit().expect("a direction");
        assert!((unit.length() - 1.0).abs() < 1e-15, "{x}: {unit:?}");
        let unit = Vec2::new(x, x).unit().expect("a direction");
        assert!((unit.length() - 1.0).abs() < 1e-15, "{x}: {unit:?}");
    }
    assert!(!Vec3::new(0.0, NAN, 0.0).is_finite() && !Vec3::new(0.0, 0.0, INF).is_finite());
}

#[test]
fn matrices_that_keep_no_shape() {
    for x in [NAN, INF, -INF, 0.0] {
        let matrix = Matrix { x: Vec3::new(x, 0.0, 0.0), ..Matrix::IDENTITY };
        assert_eq!(matrix.even_scale(), None, "{x}");
    }
    let huge = Matrix { x: Vec3::X * 1e300, y: Vec3::Y * 1e300, z: Vec3::Z * 1e300, origin: Vec3::ZERO };
    assert_eq!(huge.even_scale(), Some(1e300));
}

/// Rows: what is wrong, the function, its range.
#[test]
fn searches_end() {
    let step = |x: f64| (if x < 0.0 { -1.0 } else { 1.0 }, 0.0);
    for (name, low, high) in
        [("no end", -INF, INF), ("no first end", -INF, 1.0), ("no last end", -1.0, INF), ("not a number", NAN, 1.0)]
    {
        assert_eq!(root(step, low, high), None, "{name}");
    }
    // A range whose width no number holds
    let found = root(step, -f64::MAX, f64::MAX).expect("a step at 0");
    assert!(found.abs() < 1e-300, "{found:e}");
    for x in NUMBERS {
        // A value that is no number, or whatever it is: it ends, and a place lies in the range
        for (name, function) in [("value", (x, 1.0)), ("slope", (1.0, x))] {
            if let Some(place) = root(|t| if t < 0.5 { (-function.0, function.1) } else { function }, 0.0, 1.0) {
                assert!((0.0..=1.0).contains(&place), "{name} {x}: {place}");
            }
        }
        let system = |p: [f64; 2]| ([p[0] + x, p[1] - 1.0], [[1.0, 0.0], [0.0, x]]);
        if let Some(p) = root_of_system(system, [0.0, 0.0], [(-1.0, 1.0); 2], 1e-9) {
            assert!(p.iter().all(|v| (-1.0..=1.0).contains(v)), "{x}: {p:?}");
        }
        if let Some(found) = solve([[x, 0.0], [0.0, 1.0]], [1.0, 1.0]) {
            assert!(found.iter().all(|v| v.is_finite()), "{x}: {found:?}");
        }
        if let Some(found) = solve([[1.0, 0.0], [0.0, 1.0]], [x, 1.0]) {
            assert!(found.iter().all(|v| v.is_finite()), "{x}: {found:?}");
        }
    }
    assert_eq!(solve([[0.0; 3]; 3], [1.0; 3]), None);
}

/// The same kind of answer as the computer's own functions, or a number very near theirs.
#[test]
fn functions_at_special_places() {
    let alike = |name: &str, x: f64, ours: f64, theirs: f64| {
        let same = if theirs.is_nan() {
            ours.is_nan()
        } else if theirs.is_infinite() || theirs == 0.0 {
            ours == theirs
        } else {
            (ours - theirs).abs() <= 1e-12 * theirs.abs()
        };
        assert!(same, "{name}({x:e}) = {ours:e}, not {theirs:e}");
    };
    for x in NUMBERS {
        alike("sin", x, functions::sin(x), x.sin());
        alike("cos", x, functions::cos(x), x.cos());
        alike("tan", x, functions::tan(x), x.tan());
        alike("asin", x, functions::asin(x), x.asin());
        alike("acos", x, functions::acos(x), x.acos());
        alike("atan", x, functions::atan(x), x.atan());
        alike("exp", x, functions::exp(x), x.exp());
        alike("sinh", x, functions::sinh(x), x.sinh());
        alike("cosh", x, functions::cosh(x), x.cosh());
        alike("ln", x, functions::ln(x), x.ln());
        alike("cbrt", x, functions::cbrt(x), x.cbrt());
        for y in NUMBERS {
            alike("atan2", x, functions::atan2(y, x), y.atan2(x));
            alike("hypot", x, functions::hypot(x, y), x.hypot(y));
        }
    }
}

#[test]
fn errors_say_what_is_wrong() {
    for (error, fault, word) in [
        (Error::argument("a radius of -1"), Fault::Argument, "radius"),
        (Error::refused("two points in one place"), Fault::Refused, "points"),
        (Error::missing("cut", "form"), Fault::Missing, "form"),
    ] {
        assert_eq!(error.fault, fault);
        assert!(error.to_string().contains(word), "{error}");
    }
}
