// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Length and nearest place of drawn curves of every kind, against numbers worked out by hand.

use geom::Segment;
use num::Vec3;
use sketch::{Curve, CurveKind, Drawing, ask};
use std::f64::consts::PI;

fn v(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

fn drawn(points: &[Vec3], make: impl Fn(Vec<u32>) -> CurveKind) -> Drawing {
    let mut drawing = Drawing::default();
    let numbers = points.iter().map(|&p| drawing.point(p)).collect();
    drawing.curves.push(Curve { kind: make(numbers), construction: false, reference: false });
    drawing
}

fn near(drawing: &Drawing, p: Vec3, place: Vec3, far: f64) {
    let found = ask::nearest(drawing, 0, p).unwrap();
    assert!((found.0 - place).length() < 1e-9 && (found.1 - far).abs() < 1e-9, "{p:?}: {found:?}");
}

#[test]
fn a_line() {
    let line = drawn(&[v(0.0, 0.0), v(30.0, 40.0)], |n| CurveKind::Line { start: n[0], end: n[1] });
    assert!((ask::length(&line, 0).unwrap() - 50.0).abs() < 1e-12);
    near(&line, v(15.0 - 4.0, 20.0 + 3.0), v(15.0, 20.0), 5.0);
    near(&line, v(33.0, 44.0), v(30.0, 40.0), 5.0);
    // Off the plane of the sketch the way to it counts too
    near(&line, Vec3::new(15.0, 20.0, 7.0), v(15.0, 20.0), 7.0);
    let (place, way) = ask::place(&line, 0, -10.0).unwrap();
    assert!((place - v(24.0, 32.0)).length() < 1e-12 && (way - v(0.6, 0.8)).length() < 1e-12);
}

#[test]
fn round_curves() {
    let circle = drawn(&[v(5.0, 5.0)], |n| CurveKind::Circle { centre: n[0], radius: 10.0 });
    assert!((ask::length(&circle, 0).unwrap() - 20.0 * PI).abs() < 1e-11);
    near(&circle, v(5.0 + 18.0, 5.0 + 24.0), v(11.0, 13.0), 20.0);
    let arc =
        drawn(&[v(0.0, 0.0), v(3.0, 0.0), v(0.0, 3.0)], |n| CurveKind::Arc { centre: n[0], start: n[1], end: n[2] });
    assert!((ask::length(&arc, 0).unwrap() - 1.5 * PI).abs() < 1e-12);
    near(&arc, v(3.0, -4.0), v(3.0, 0.0), 4.0);
    // The circumference 4 a E(e), with the complete elliptic integral of the second kind, for a = 5, b = 3: 25.526998863398
    let ellipse =
        drawn(&[v(0.0, 0.0)], |n| CurveKind::Ellipse { centre: n[0], major: v(5.0, 0.0), minor: 3.0, ends: None });
    assert!((ask::length(&ellipse, 0).unwrap() - 25.526_998_863_398_2).abs() < 1e-9);
    near(&ellipse, v(0.0, 8.0), v(0.0, 3.0), 5.0);
}

/// A control spline of degree 2 with three points is the parabola x = 2 t · 10, y = 40 t (1 - t): over x from 0 to 20 with
/// the height 10. Its length is closed: with s = 4 h / w = 2 it is w/2 · (√(1 + s²) + asinh(s) / s).
#[test]
fn a_control_spline_that_is_a_parabola() {
    let make = |n: Vec<u32>| CurveKind::Control { points: n, degree: 2, closed: false };
    let parabola = drawn(&[v(0.0, 0.0), v(10.0, 20.0), v(20.0, 0.0)], make);
    let s = 2.0f64;
    let long = 10.0 * ((1.0 + s * s).sqrt() + s.asinh() / s);
    assert!((ask::length(&parabola, 0).unwrap() - long).abs() < 1e-10);
    near(&parabola, v(10.0, 13.0), v(10.0, 10.0), 3.0);
    // y = 2 x - x²/10 has the slope 1 at x = 5, y = 7.5: from there square to it
    near(&parabola, v(5.0 - 3.0, 7.5 + 3.0), v(5.0, 7.5), 3.0 * 2.0f64.sqrt());
    near(&parabola, v(-3.0, -4.0), v(0.0, 0.0), 5.0);
    let (place, way) = ask::place(&parabola, 0, long / 2.0).unwrap();
    assert!((place - v(10.0, 10.0)).length() < 1e-9 && (way - v(1.0, 0.0)).length() < 1e-9);
}

/// A closed one of degree 1 is the polygon itself, one of degree 2 around a square touches the middles of its sides.
#[test]
fn closed_control_splines() {
    let square = [v(0.0, 0.0), v(8.0, 0.0), v(8.0, 8.0), v(0.0, 8.0)];
    let polygon = drawn(&square, |n| CurveKind::Control { points: n, degree: 1, closed: true });
    assert!((ask::length(&polygon, 0).unwrap() - 32.0).abs() < 1e-12);
    near(&polygon, v(-2.0, 3.0), v(0.0, 3.0), 2.0);
    let round = drawn(&square, |n| CurveKind::Control { points: n, degree: 2, closed: true });
    near(&round, v(4.0, -5.0), v(4.0, 0.0), 5.0);
    // Each quarter is a parabola with the legs 4 and 4: length 2 · 4 · ∫ √(t² + (1-t)²) dt = 8 · (1/2 + √2/4 · asinh 1)
    let quarter = 8.0 * (0.5 + 2.0f64.sqrt() / 4.0 * 1.0f64.asinh());
    assert!((ask::length(&round, 0).unwrap() - 4.0 * quarter).abs() < 1e-10);
}

#[test]
fn fitted_and_exact_curves() {
    let row = [v(0.0, 0.0), v(10.0, 0.0), v(30.0, 0.0)];
    let fitted = drawn(&row, |n| CurveKind::Fitted { points: n, closed: false, directions: [None, None] });
    assert!((ask::length(&fitted, 0).unwrap() - 30.0).abs() < 1e-9);
    near(&fitted, v(17.0, 2.0), v(17.0, 0.0), 2.0);
    // Walked against its parameter: the place at a length counts from where the piece begins
    let back = Segment { curve: geom::Curve::Line { origin: Vec3::ZERO, direction: Vec3::X }, start: 9.0, end: 2.0 };
    let exact =
        drawn(&[v(9.0, 0.0), v(2.0, 0.0)], |n| CurveKind::Exact { curve: back.clone(), start: n[0], end: n[1] });
    assert!((ask::length(&exact, 0).unwrap() - 7.0).abs() < 1e-12);
    assert_eq!(ask::place(&exact, 0, 1.0).unwrap(), (v(8.0, 0.0), -Vec3::X));
    near(&exact, v(0.0, 0.0), v(2.0, 0.0), 2.0);
}

#[test]
fn what_is_no_curve_has_no_answer() {
    let mut drawing = drawn(&[v(0.0, 0.0), v(3.0, 0.0)], |n| CurveKind::Line { start: n[0], end: n[1] });
    assert!(ask::nearest(&drawing, 0, v(f64::NAN, 0.0)).is_err());
    assert!(ask::place(&drawing, 0, 3.5).is_err());
    assert!(ask::length(&drawing, 1).is_err());
    drawing.curves[0].kind = CurveKind::Gone;
    let error = ask::length(&drawing, 0).unwrap_err();
    assert!(error.text.contains("erased"), "{error}");
    assert!(ask::nearest(&drawing, 0, Vec3::ZERO).is_err());
    let few = drawn(&[v(0.0, 0.0), v(3.0, 0.0)], |n| CurveKind::Control { points: n, degree: 3, closed: false });
    assert!(ask::length(&few, 0).is_err() && ask::nearest(&few, 0, Vec3::ZERO).is_err());
}
