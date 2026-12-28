// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The curve beside a curve, against `cases/judged/curves_offset.txt`.

mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_told::{points, told, vec};
use geom::{Curve, Frame, Parabola, Segment, Spline};
use std::sync::Arc;

/// The segment of a case, walked from `ends[0]` to `ends[1]`.
fn segment(case: &judged::Case) -> num::Result<Segment> {
    let three = |name| vec(case.three(name));
    let [start, end] = case.two("ends");
    let kind = case.word("curve");
    let curve = match kind {
        "line" => Curve::Line { origin: three("origin"), direction: three("direction").unit().unwrap() },
        "spline" => {
            let mut weights = case.list("weights");
            if weights.iter().all(|&w| w == 1.0) {
                weights.clear();
            }
            let degree = case.number("degree") as usize;
            let spline = Spline { degree, knots: case.list("knots"), points: points(case, "points"), weights };
            Curve::Spline(Arc::new(spline))
        }
        _ => {
            let frame = Frame::new(three("centre"), three("z"), three("x")).unwrap();
            let sizes = case.list("sizes");
            match kind {
                "circle" => Curve::Circle { frame, radius: sizes[0] },
                "ellipse" => Curve::Ellipse { frame, major: sizes[0], minor: sizes[1] },
                "parabola" => return Parabola::new(frame, sizes[0])?.piece(start, end),
                other => panic!("{other}"),
            }
        }
    };
    Ok(Segment { curve, start, end })
}

#[test]
fn curves_offset() {
    judged::compare("curves_offset", |case| {
        // Far from the origin the rounding of the places is larger than 1e-8 mm
        let limit = 1e-7;
        let beside = segment(case)?.offset(vec(case.three("normal")), case.number("distance"), limit)?;
        told(&beside, 5)
    });
}

// OpenCascade makes these curves and lets them turn back, so only this test holds us to the refusal.
#[test]
fn further_than_the_bend_is_refused() {
    let frame = Frame::new(vec([0.0; 3]), vec([0.0, 0.0, 1.0]), vec([1.0, 0.0, 0.0])).unwrap();
    let z = frame.z;
    let circle = Segment { curve: Curve::Circle { frame, radius: 5.0 }, start: 0.0, end: 3.0 };
    // Walked with growing angle, the right side is outwards: a distance below 0 goes to the centre
    assert!(circle.offset(z, -4.999, 1e-6).is_ok());
    for distance in [-5.0, -5.001, -12.0] {
        assert!(circle.offset(z, distance, 1e-6).is_err(), "circle {distance}");
    }
    // The smallest radius of bend of this ellipse is 4 * 4 / 10
    let ellipse = Segment { curve: Curve::Ellipse { frame, major: 10.0, minor: 4.0 }, start: 0.0, end: 6.0 };
    assert!(ellipse.offset(z, -1.599, 1e-6).is_ok() && ellipse.offset(z, 30.0, 1e-6).is_ok());
    assert!(ellipse.offset(z, -1.601, 1e-6).is_err());
    // At its tip a parabola bends with the radius 2 * focal
    let parabola = Parabola::new(frame, 4.0).unwrap().piece(-10.0, 6.0).unwrap();
    // Walked with growing parameter, its inner side is the right one
    assert!(parabola.offset(z, 7.99, 1e-6).is_ok() && parabola.offset(z, -30.0, 1e-6).is_ok());
    assert!(parabola.offset(z, 8.01, 1e-6).is_err());
    for distance in [f64::NAN, f64::INFINITY] {
        assert!(circle.offset(z, distance, 1e-6).is_err());
    }
    assert!(Segment { end: 0.0, ..circle.clone() }.offset(z, 1.0, 1e-6).is_err());
    // The bend of this ellipse is over a thousand times sharper at its tip than a tenth of a round further on
    let thin = Segment { curve: Curve::Ellipse { frame, major: 100.0, minor: 1.0 }, start: -0.77, end: 1.3 };
    assert!(thin.offset(z, -0.0099, 1e-2).is_ok());
    assert!(thin.offset(z, -0.0105, 1e-2).is_err());
}
