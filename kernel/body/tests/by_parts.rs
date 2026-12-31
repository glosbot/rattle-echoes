// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves that are given place by place.

use body::by_parts;
use geom::{Curve, Spline};
use num::Vec3;

/// At the knots of a spline its bend goes on with another slope. Known as stops, they cost no pieces, and the answer
/// stays within 0.000001 mm.
#[test]
fn the_knots_of_a_spline_cost_no_pieces() {
    let points: Vec<Vec3> = (0..96).map(|i| Vec3::new(i as f64, [0.0, 1.0, 0.3, -1.0][i % 4], 0.0)).collect();
    let mut knots = vec![0.0; 4];
    knots.extend((1..93).map(f64::from));
    knots.extend([93.0; 4]);
    let drawn = Spline { degree: 3, knots, points, weights: Vec::new() };
    drawn.check().expect("a spline");
    // Around a cylinder of 50 mm
    let at = |t: f64| {
        let p = drawn.point(t);
        Some(Vec3::new(50.0 * (p.x / 50.0).cos(), 50.0 * (p.x / 50.0).sin(), p.y))
    };
    let stops: Vec<f64> = (0..=93).map(f64::from).collect();
    let count = |stops: &[f64]| {
        let found = by_parts(&at, stops).expect("a curve");
        for i in 0..=2000 {
            let p = at(93.0 * f64::from(i) / 2000.0).expect("a point");
            let off = (found.curve.point(found.nearest(p)) - p).length();
            assert!(off < 1e-6, "{off} mm at {i}");
        }
        let Curve::Spline(spline) = &found.curve else { panic!("no spline") };
        spline.points.len()
    };
    let (with, without) = (count(&stops), count(&[0.0, 93.0]));
    println!("{with} points with the stops, {without} without");
    assert!(3 * with < 2 * without, "{with} and {without}");
}
