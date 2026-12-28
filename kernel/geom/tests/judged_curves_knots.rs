// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Knots added and taken out, a higher and a lower degree, against `cases/judged/curves_knots.txt`.

mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_told::{list, points, told};
use geom::{Curve, Segment, Spline, SplineSurface};
use judged::{Case, Ours};
use num::{Error, Result, Vec3};
use std::sync::Arc;

fn curve(case: &Case) -> Spline {
    Spline {
        degree: case.number("degree") as usize,
        knots: case.list("knots"),
        points: points(case, "points"),
        weights: case.list("weights"),
    }
}

fn surface(case: &Case) -> SplineSurface {
    SplineSurface {
        degree_u: case.number("degree_u") as usize,
        degree_v: case.number("degree_v") as usize,
        knots_u: case.list("knots_u"),
        knots_v: case.list("knots_v"),
        points: points(case, "points"),
        weights: case.list("weights"),
    }
}

fn flat(points: &[Vec3]) -> Vec<f64> {
    points.iter().flat_map(|&p| list(p)).collect()
}

/// Weights as parts of the first one, which is all that they say.
fn parts(weights: &[f64]) -> Vec<f64> {
    weights.iter().map(|w| w / weights[0]).collect()
}

/// The largest way from a point of one curve to the point of the other one with the same parameter, by looking.
fn looked(a: &Spline, b: &Spline) -> f64 {
    let (first, last) = a.domain();
    (0..=4000)
        .map(|i| first + (last - first) * i as f64 / 4000.0)
        .fold(0.0, |most: f64, t| most.max((a.point(t) - b.point(t)).length()))
}

fn curve_case(case: &Case) -> Result<Ours> {
    let original = curve(case);
    original.check().map_err(Error::refused)?;
    let mut start = original.clone();
    for t in case.list("inserted") {
        start = start.with_knot(t, 1);
    }
    let what = case.word("what");
    let result = match what {
        "insert" => start.with_knot(case.number("t"), case.number("times") as usize),
        "remove" => start.without_knot(case.number("t"), case.number("times") as usize, case.number("tolerance"))?,
        "clean" => start.without_knots(case.number("tolerance"))?,
        "raise" => start.raised(case.number("to") as usize),
        "lower" => start.lowered(case.number("to") as usize, case.number("tolerance"))?,
        other => panic!("{other}"),
    };
    result.check().map_err(Error::refused)?;
    let (start_at, end) = result.domain();
    let whole = Segment { curve: Curve::Spline(Arc::new(result.clone())), start: start_at, end };
    let mut ours = told(&whole, 5)?;
    ours.values.push(("degree".into(), vec![result.degree as f64]));
    ours.values.push(("poles".into(), flat(&result.points)));
    ours.values.push(("knots".into(), result.knots.clone()));
    if !result.weights.is_empty() {
        ours.values.push(("weights".into(), parts(&result.weights)));
    }
    if ["remove", "clean", "lower"].contains(&what) {
        let tolerance = case.number("tolerance");
        let bound = original.most_apart(&result)?;
        let seen = looked(&original, &result);
        println!("{}: most_apart {bound:.3e}, seen {seen:.3e}, tolerance {tolerance:.1e}", case.name);
        assert!(seen <= bound + 1e-9, "{}: the bound {bound:e} is below what is seen, {seen:e}", case.name);
        ours.values.push(("within".into(), vec![f64::from(u8::from(bound <= tolerance))]));
    }
    Ok(ours)
}

/// The points at 7 x 7 even parameters, and the length and centre of the line through them in this order.
fn grid(surface: &SplineSurface) -> Vec<Vec3> {
    let ((u0, u1), (v0, v1)) = (surface.domain_u(), surface.domain_v());
    let at = |a: f64, b: f64, i: usize| a + (b - a) * i as f64 / 6.0;
    (0..49).map(|k| surface.point(at(u0, u1, k / 7), at(v0, v1, k % 7))).collect()
}

fn surface_case(case: &Case) -> Result<Ours> {
    let original = surface(case);
    original.check().map_err(Error::refused)?;
    let mut start = original.clone();
    for u in case.list("inserted_u") {
        start = start.with_knot_u(u, 1);
    }
    for v in case.list("inserted_v") {
        start = start.with_knot_v(v, 1);
    }
    let what = case.word("what");
    let result = match what {
        "insert_u" => start.with_knot_u(case.number("t"), case.number("times") as usize),
        "insert_v" => start.with_knot_v(case.number("t"), case.number("times") as usize),
        "raise" => start.raised(case.number("to_u") as usize, case.number("to_v") as usize),
        "clean" => start.without_knots(case.number("tolerance"))?,
        "lower" => {
            let to = [case.number("to_u") as usize, case.number("to_v") as usize];
            let lower = start.lowered(to[0], to[1], case.number("tolerance"))?;
            assert_eq!([lower.degree_u, lower.degree_v], to);
            lower
        }
        other => panic!("{other}"),
    };
    result.check().map_err(Error::refused)?;
    let spots = grid(&result);
    let (mut length, mut sum) = (0.0, Vec3::ZERO);
    for pair in spots.windows(2) {
        let step = (pair[1] - pair[0]).length();
        length += step;
        sum = sum + (pair[0] + pair[1]) * (step * 0.5);
    }
    let mut values = vec![
        ("length".into(), vec![length]),
        ("centre".into(), list(sum / length)),
        ("grid".into(), flat(&spots)),
        ("poles".into(), flat(&result.points)),
        ("knots_u".into(), result.knots_u.clone()),
        ("knots_v".into(), result.knots_v.clone()),
    ];
    if !result.weights.is_empty() {
        values.push(("weights".into(), parts(&result.weights)));
    }
    if what == "clean" || what == "lower" {
        // There is no proven bound for surfaces to ask: the same parameters are looked at
        let ((u0, u1), (v0, v1)) = (original.domain_u(), original.domain_v());
        let mut seen: f64 = 0.0;
        for i in 0..=60 {
            for j in 0..=60 {
                let (u, v) = (u0 + (u1 - u0) * i as f64 / 60.0, v0 + (v1 - v0) * j as f64 / 60.0);
                seen = seen.max((original.point(u, v) - result.point(u, v)).length());
            }
        }
        let tolerance = case.number("tolerance");
        println!("{}: seen {seen:.3e}, tolerance {tolerance:.1e}", case.name);
        values.push(("within".into(), vec![f64::from(u8::from(seen <= tolerance))]));
    }
    Ok(Ours { values, ..Ours::default() })
}

#[test]
fn curves_knots() {
    judged::compare("curves_knots", |case| {
        if case.word("what").starts_with("insert_") || case.name.starts_with("surface_") {
            surface_case(case)
        } else {
            curve_case(case)
        }
    });
}

/// OpenCascade has no tolerance to refuse here; ours has to be above 0.
#[test]
fn a_tolerance_that_is_none_is_refused() {
    let points = [(0.0, 0.0), (4.0, 8.0), (12.0, 0.0)].map(|(x, y)| Vec3::new(x, y, 0.0));
    let curve = Spline { degree: 2, knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], points: points.into(), weights: vec![] };
    for tolerance in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(curve.without_knots(tolerance).is_err());
        assert!(curve.without_knot(0.5, 1, tolerance).is_err());
        assert!(curve.lowered(1, tolerance).is_err());
    }
    // A knot that is not there cannot be taken out
    assert!(curve.without_knot(0.5, 1, 1.0).is_err());
    // Nor is a higher degree a lower one
    assert!(curve.lowered(3, 1.0).is_err());
}
