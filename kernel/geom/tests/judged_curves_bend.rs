// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How curves bend and all their derivatives, against `cases/judged/curves_bend.txt`.

mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_told::{list, points, vec};
use geom::{Curve, Frame, Helix, Hyperbola, Parabola, Spline};
use judged::{Case, Ours};
use std::sync::Arc;

fn frame(case: &Case) -> Frame {
    Frame::new(vec(case.three("origin")), vec(case.three("z")), vec(case.three("x"))).expect("a frame")
}

fn spline(case: &Case) -> Curve {
    let mut weights = case.list("weights");
    if weights.iter().all(|&w| w == weights[0]) {
        weights.clear();
    }
    let spline = Spline {
        degree: case.number("degree") as usize,
        knots: case.list("knots"),
        points: points(case, "points"),
        weights,
    };
    spline.check().expect("a spline");
    Curve::Spline(Arc::new(spline))
}

/// The curve of a case and the parameter on it that means the place of the case. The third value is how much of the
/// parameter of the case one of ours is, for the derivatives.
fn curve(case: &Case) -> num::Result<(Curve, f64)> {
    let t = case.number("t");
    Ok(match case.word("what") {
        "line" => {
            let at = frame(case);
            (Curve::Line { origin: at.origin, direction: at.z }, t)
        }
        "circle" => (Curve::Circle { frame: frame(case), radius: case.number("radius") }, t),
        "ellipse" => {
            let (major, minor) = (case.number("major"), case.number("minor"));
            (Curve::Ellipse { frame: frame(case), major, minor }, t)
        }
        "parabola" => {
            // A piece of it is exactly a spline with the same parameter
            let piece = Parabola::new(frame(case), case.number("focal"))?.piece(t - 3.0, t + 2.0)?;
            (piece.curve, t)
        }
        "hyperbola" => {
            // The piece is a spline with weights whose parameter is only nearly t: the place is found by the point
            let whole = Hyperbola::new(frame(case), case.number("major"), case.number("minor"))?;
            let piece = whole.piece(t - 0.7, t + 0.9)?;
            let near = piece.curve.nearest(whole.point(t));
            (piece.curve, near)
        }
        "helix" => {
            let mut helix =
                Helix::cylinder(frame(case), case.number("radius"), case.number("pitch"), case.number("turns"))?;
            if case.word("left") == "1" {
                helix = helix.other_hand();
            }
            (helix.segment(1e-9)?.curve, t)
        }
        "spline" => (spline(case), t),
        other => panic!("{other}"),
    })
}

#[test]
fn curves_bend() {
    judged::compare("curves_bend", |case| {
        let (curve, t) = curve(case)?;
        let bend = curve.bend(t)?;
        let mut values = vec![
            ("point".to_string(), list(bend.point)),
            ("tangent".into(), list(bend.tangent)),
            ("curvature".into(), vec![bend.curvature]),
            ("bent".into(), vec![f64::from(u8::from(bend.normal.is_some()))]),
        ];
        if let (Some(normal), Some(centre), Some(twist)) = (bend.normal, bend.centre(), bend.twist) {
            values.push(("normal".into(), list(normal)));
            values.push(("bend_centre".into(), list(centre)));
            values.push(("radius".into(), vec![1.0 / bend.curvature]));
            values.push(("twist".into(), vec![twist]));
        }
        // The pieces of a hyperbola and the helix do not run as the case does: their derivatives are others
        if !matches!(case.word("what"), "hyperbola") {
            let order = case.number("order") as usize;
            for (k, derived) in curve.all_derivatives(t, order).into_iter().enumerate().skip(1) {
                values.push((format!("d{k}"), list(derived)));
            }
        }
        Ok::<_, num::Error>(Ours { values, ..Ours::default() })
    });
}

/// Where the first two points of a spline are one, it stands still at its start. OpenCascade takes the direction
/// from the second derivative there; we refuse, so this is no case of the file.
#[test]
fn stands_still_at_its_start() {
    let spline = Spline {
        degree: 3,
        knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        points: vec![vec([0.0; 3]), vec([0.0; 3]), vec([10.0, 5.0, 0.0]), vec([20.0, 0.0, 0.0])],
        weights: Vec::new(),
    };
    assert!(Curve::Spline(Arc::new(spline)).bend(0.0).is_err());
}
