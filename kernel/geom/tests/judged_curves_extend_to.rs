// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves made longer up to a point, against `cases/judged/curves_extend_to.txt`.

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
    let curve = match case.word("curve") {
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
        kind => {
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
fn curves_extend_to() {
    judged::compare("curves_extend_to", |case| {
        let old = segment(case)?;
        let (at_end, order) = (case.number("at_end") == 1.0, case.number("order") as usize);
        let point = vec(case.three("point"));
        match case.word("result") {
            "new" => told(&old.extension_to(at_end, point, order)?, 5),
            _ => told(&old.extended_to(at_end, point, order)?, 5),
        }
    });
}

/// OpenCascade does nothing at all for another order, so these refusals are ours alone.
#[test]
fn what_is_refused() {
    let circle = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 2.0 }, start: 0.0, end: 1.0 };
    let point = vec([-4.0, 4.0, 0.0]);
    assert!((1..=3).all(|order| circle.extension_to(true, point, order).is_ok()));
    assert!(circle.extension_to(true, point, 0).is_err() && circle.extension_to(true, point, 4).is_err());
    assert!(circle.extension_to(true, vec([f64::NAN, 0.0, 0.0]), 1).is_err());
}
