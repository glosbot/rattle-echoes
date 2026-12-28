// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where a curve bends most and least and turns over, against `cases/judged/curves_special.txt`.

mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_told::{list, points, vec};
use geom::curve_tools::Special;
use geom::{Curve, Frame, Hyperbola, Parabola, Segment, Spline};
use judged::{Case, Ours};
use std::sync::Arc;

fn spline(degree: usize, knots: Vec<f64>, points: Vec<num::Vec3>, weights: Vec<f64>) -> Segment {
    let spline = Spline { degree, knots, points, weights };
    spline.check().expect("a spline");
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

fn segment(case: &Case) -> num::Result<Segment> {
    let [start, end] = case.two("ends");
    if case.word("curve") == "spline" {
        let mut weights = case.list("weights");
        if weights.iter().all(|&w| w == 1.0) {
            weights.clear();
        }
        let whole = spline(case.number("degree") as usize, case.list("knots"), points(case, "points"), weights);
        return Ok(Segment { start, end, ..whole });
    }
    let three = |name| vec(case.three(name));
    let frame = Frame::new(three("centre"), three("z"), three("x")).expect("a frame");
    let sizes = case.list("sizes");
    match case.word("curve") {
        "ellipse" => Ok(Segment { curve: Curve::Ellipse { frame, major: sizes[0], minor: sizes[1] }, start, end }),
        "parabola" => Parabola::new(frame, sizes[0])?.piece(start, end),
        "hyperbola" => Hyperbola::new(frame, sizes[0], sizes[1])?.piece(start, end),
        other => panic!("{other}"),
    }
}

#[test]
fn curves_special() {
    judged::compare("curves_special", |case| {
        let found = segment(case)?.special_places()?;
        let mut values = vec![("count".to_string(), vec![found.len() as f64])];
        for (i, place) in found.iter().enumerate() {
            let kind = match place.kind {
                Special::Most => 1.0,
                Special::Least => 2.0,
                Special::Turning => 3.0,
            };
            values.push((format!("kind{i}"), vec![kind]));
            values.push((format!("p{i}"), list(place.point)));
            values.push((format!("bend{i}"), vec![place.curvature]));
        }
        Ok::<_, num::Error>(Ours { values, ..Ours::default() })
    });
}

/// Two parabolas that meet with the same bend: y = x^2 / 2 up to 0, and beyond it a cubic whose bend falls from there on.
/// The peak at the knot is no root of a derivative. OpenCascade does not list such places, so this is no case.
#[test]
fn a_peak_at_a_knot() {
    // The curve (t, f(t)) with f'' = 1 + t before 0 and 1 - t behind it, on -0.5 to 0.5
    let f = |t: f64| t * t / 2.0 - t.abs() * t * t / 6.0;
    let slope = |t: f64| t - t.abs() * t / 2.0;
    let third = 0.5 / 3.0;
    let p = |x: f64, y: f64| vec([x, y, 0.0]);
    let (low, high) = (-0.5, 0.5);
    let curve = spline(
        3,
        vec![low, low, low, low, 0.0, 0.0, 0.0, high, high, high, high],
        vec![
            p(low, f(low)),
            p(low + third, f(low) + slope(low) * third),
            p(-third, 0.0),
            p(0.0, 0.0),
            p(third, 0.0),
            p(high - third, f(high) - slope(high) * third),
            p(high, f(high)),
        ],
        Vec::new(),
    );
    let found = curve.special_places().unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].kind, Special::Most);
    assert!(found[0].at.abs() < 1e-9 && (found[0].curvature - 1.0).abs() < 1e-9, "{found:?}");
}

/// Lines and circles bend evenly; a piece without a length and a curve that stands still are refused.
#[test]
fn none_and_refused() {
    let circle = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 3.0 }, start: 0.0, end: 4.0 };
    assert!(circle.special_places().unwrap().is_empty());
    assert!(Segment { end: 0.0, ..circle.clone() }.special_places().is_err());
    assert!(Segment { end: f64::NAN, ..circle }.special_places().is_err());
}
