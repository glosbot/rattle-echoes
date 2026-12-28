// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sine and the like against right values with 420 digits, and bit for bit against Rattle's library.

use num::functions::{acos, asin, atan, atan2, cbrt, cos, cosh, exp, hypot, ln, sin, sin_cos, sinh, tan};
use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;

type Function = fn(f64, f64) -> f64;

/// The name, ours, the one that the compiler brings along, and the digest of what Rattle's library gives.
const FUNCTIONS: [(&str, Function, Function, u64); 13] = [
    ("sin", |x, _| sin(x), |x, _| x.sin(), 0x721d_6a7d_849a_7b1a),
    ("cos", |x, _| cos(x), |x, _| x.cos(), 0x1e7b_7a55_f5d5_b126),
    ("tan", |x, _| tan(x), |x, _| x.tan(), 0xd409_4884_3b12_4943),
    ("asin", |x, _| asin(x), |x, _| x.asin(), 0xddb7_d8d1_9af3_334b),
    ("acos", |x, _| acos(x), |x, _| x.acos(), 0xc17c_0617_4f93_7e1d),
    ("atan", |x, _| atan(x), |x, _| x.atan(), 0x3f62_4b74_eebc_e3bf),
    ("atan2", atan2, f64::atan2, 0x781b_17c5_082c_0e50),
    ("cbrt", |x, _| cbrt(x), |x, _| x.cbrt(), 0x9ae2_b651_d7ed_a62c),
    ("hypot", hypot, f64::hypot, 0xc4b1_e934_9378_3364),
    ("exp", |x, _| exp(x), |x, _| x.exp(), 0x2b39_e0db_242d_d22c),
    ("ln", |x, _| ln(x), |x, _| x.ln(), 0xb701_50db_d634_a9ca),
    ("sinh", |x, _| sinh(x), |x, _| x.sinh(), 0x020d_fbf0_1501_f0d1),
    ("cosh", |x, _| cosh(x), |x, _| x.cosh(), 0x1d5f_53e3_51dd_7e87),
];

/// 20,000 pairs, the same in every run: half of them of ordinary size, half of all sizes that a number can have.
fn arguments(name: &str) -> Vec<(f64, f64)> {
    let mut state = 7u64;
    let mut next = || {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        state >> 11
    };
    let most = match name {
        "asin" | "acos" => 1.0,
        "exp" | "sinh" | "cosh" => 750.0,
        _ => 1000.0,
    };
    let mut pairs = Vec::new();
    for _ in 0..10_000 {
        let mut ordinary = || (next() as f64 / (1u64 << 53) as f64 - 0.5) * 2.0 * most;
        pairs.push((ordinary(), ordinary()));
        let mut any = || f64::from_bits(next() << 11 | next() >> 42);
        pairs.push((any(), any()));
    }
    pairs
}

/// The bits, and the same ones for every NaN.
fn bits(x: f64) -> u64 {
    if x.is_nan() { 0x7ff8 << 48 } else { x.to_bits() }
}

fn digest(function: Function, arguments: &[(f64, f64)]) -> u64 {
    arguments.iter().fold(0xcbf2_9ce4_8422_2325, |sum, &(x, y)| {
        (sum ^ bits(function(x, y))).wrapping_mul(0x100_0000_01b3).rotate_left(23)
    })
}

/// The digests come from the library of Rattle 3237c1496bb7. Built by Rattle (only there `target_env` is empty) the test
/// also compares each number with that library.
#[test]
fn the_same_bits_as_rattles_library() {
    let mut wrong = 0;
    for (name, ours, library, expected) in FUNCTIONS {
        let arguments = arguments(name);
        if cfg!(target_env = "") {
            for &(x, y) in &arguments {
                assert_eq!(bits(ours(x, y)), bits(library(x, y)), "{name} of {x:?}, {y:?}");
            }
        }
        let found = digest(if cfg!(target_env = "") { library } else { ours }, &arguments);
        if found != expected {
            println!("{name}: 0x{found:016x}, not 0x{expected:016x}");
            wrong += 1;
        }
    }
    assert_eq!(wrong, 0);
}

#[test]
fn sine_and_cosine_together_are_the_same_as_alone() {
    for (x, _) in arguments("sin_cos") {
        let (s, c) = sin_cos(x);
        assert_eq!((bits(s), bits(c)), (bits(sin(x)), bits(cos(x))), "{x:?}");
    }
}

/// `functions.py` wrote the right values as two numbers. A result is the nearest number but where the right value lies
/// almost in the middle between two: 1/2 + 1/8 units in the last place is what Rattle's library promises.
#[test]
fn near_the_right_value() {
    for (name, ours, _, _) in FUNCTIONS {
        let file = PathBuf::from("tests/functions").join(format!("{name}.bin"));
        let bytes =
            std::fs::read(&file).unwrap_or_else(|error| panic!("{}: {error}. functions.py writes it", file.display()));
        let numbers: Vec<f64> = bytes.chunks_exact(8).map(|b| f64::from_le_bytes(b.try_into().unwrap())).collect();
        assert_eq!(numbers.len(), 800, "{} is damaged", file.display());
        let mut most = 0f64;
        for row in numbers.chunks_exact(4) {
            let (x, y, high, low) = (row[0], row[1], row[2], row[3]);
            let unit = high.abs().next_up() - high.abs();
            let error = (((ours(x, y) - high) - low) / unit).abs();
            assert!(error <= 0.625, "{name} of {x:?}, {y:?}: {:?}, not {high:?}: {error} units", ours(x, y));
            most = most.max(error);
        }
        println!("{name:6} at most {most:.4} units in the last place");
    }
}

#[test]
fn at_the_limits() {
    use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};
    let (endless, none) = (f64::INFINITY, f64::NAN);
    let same = |found: f64, expected: f64| assert_eq!(bits(found), bits(expected), "{found:?}, not {expected:?}");
    for function in [sin, cos, tan] {
        same(function(endless), none);
        same(function(none), none);
    }
    for function in [sin, tan, asin, atan, cbrt] {
        same(function(0.0), 0.0);
        same(function(-0.0), -0.0);
    }
    for function in [sin, tan, asin, atan] {
        same(function(5e-324), 5e-324);
    }
    same(cos(0.0), 1.0);
    for (x, s, c) in
        [(1.0, FRAC_PI_2, 0.0), (-1.0, -FRAC_PI_2, PI), (0.0, 0.0, FRAC_PI_2), (1.5, none, none), (none, none, none)]
    {
        same(asin(x), s);
        same(acos(x), c);
    }
    same(atan(endless), FRAC_PI_2);
    same(atan(-endless), -FRAC_PI_2);
    same(atan(1.0), FRAC_PI_4);
    // The angle of the origin follows the signs of its zeros, as with every other atan2.
    for (y, x, expected) in
        [(0.0, 0.0, 0.0), (0.0, -0.0, PI), (-0.0, -0.0, -PI), (-0.0, 0.0, -0.0), (0.0, -2.0, PI), (2.0, 0.0, FRAC_PI_2)]
    {
        same(atan2(y, x), expected);
    }
    same(atan2(endless, endless), FRAC_PI_4);
    same(atan2(3.0, endless), 0.0);
    same(atan2(none, 1.0), none);
    same(cbrt(-27.0), -3.0);
    same(cbrt(endless), endless);
    same(exp(0.0), 1.0);
    same(exp(-0.0), 1.0);
    same(exp(1.0), std::f64::consts::E);
    same(exp(endless), endless);
    same(exp(-endless), 0.0);
    same(exp(709.782712893384), 1.7976931348622732e308);
    same(exp(709.7827128933841), endless);
    same(exp(-745.1332191019411), 5e-324);
    same(exp(-745.1332191019412), 0.0);
    same(exp(none), none);
    same(ln(1.0), 0.0);
    same(ln(2.0), std::f64::consts::LN_2);
    same(ln(endless), endless);
    for x in [0.0, -0.0] {
        same(ln(x), -endless);
        same(sinh(x), x);
        same(cosh(x), 1.0);
    }
    for x in [-1.0, -endless, none] {
        same(ln(x), none);
    }
    for x in [endless, -endless, none] {
        same(sinh(x), x);
        same(cosh(x), x.abs());
    }
    same(sinh(5e-324), 5e-324);
    same(hypot(3.0, -4.0), 5.0);
    same(hypot(3e200, 4e200), 5e200);
    same(hypot(0.0, -0.0), 0.0);
    same(hypot(none, -endless), endless);
    same(hypot(f64::MAX, f64::MAX), endless);
}

/// `cargo test --release -p num --test functions -- --ignored --nocapture`
#[test]
#[ignore = "measures time"]
fn time() {
    for (name, ours, library, _) in FUNCTIONS {
        let arguments: Vec<_> = arguments(name).into_iter().step_by(2).collect();
        let nanoseconds = |function: Function| {
            let measure = |_| {
                let start = Instant::now();
                for _ in 0..20 {
                    for &(x, y) in &arguments {
                        black_box(black_box(function)(black_box(x), black_box(y)));
                    }
                }
                start.elapsed().as_nanos() as f64 / (20 * arguments.len()) as f64
            };
            (0..9).map(measure).fold(f64::INFINITY, f64::min)
        };
        println!("{name:6} {:5.1} ns, from the compiler's library {:5.1} ns", nanoseconds(ours), nanoseconds(library));
    }
}
