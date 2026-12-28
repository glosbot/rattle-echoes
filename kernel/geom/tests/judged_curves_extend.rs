// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves made longer, against `cases/judged/curves_extend.txt`.

mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_told::{points, told, vec};
use geom::crossing::Area;
use geom::curve_tools::Extend;
use geom::{Curve, Frame, Parabola, Segment, Spline, Surface};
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
fn curves_extend() {
    judged::compare("curves_extend", |case| {
        let old = segment(case)?;
        let (at_end, length) = (case.number("at_end") == 1.0, case.number("length"));
        let how = match case.word("how") {
            "straight" => Extend::Straight,
            "round" => Extend::Round,
            "natural" => Extend::Natural,
            other => panic!("{other}"),
        };
        let alone = case.word("result") == "new";
        let longer = if case.number("until") == 1.0 {
            let facing = vec(case.three("facing")).unit().unwrap();
            let x = facing.cross(vec([0.0, 0.0, 1.0])).unit().unwrap();
            let wall = Area::whole(Surface::Plane { frame: Frame::new(vec(case.three("wall")), facing, x).unwrap() });
            let longer = old.extended_until(at_end, length, how, &wall)?;
            assert!(!alone);
            longer
        } else if alone {
            old.extension(at_end, length, how)?
        } else {
            old.extended(at_end, length, how)?
        };
        told(&longer, 5)
    });
}

// OpenCascade trims a line or a circle to any pair of parameters, so these refusals are ours alone.
#[test]
fn what_cannot_be_made_longer() {
    let frame = Frame::new(vec([0.0; 3]), vec([0.0, 0.0, 1.0]), vec([1.0, 0.0, 0.0])).unwrap();
    let arc = Segment { curve: Curve::Circle { frame, radius: 2.0 }, start: 0.0, end: 1.0 };
    for length in [-1.0, f64::NAN, f64::INFINITY] {
        assert!(arc.extension(true, length, Extend::Straight).is_err(), "{length}");
    }
    // The circle of the bend is 4 pi long: a longer piece would run over itself
    assert!(arc.extension(true, 12.5, Extend::Round).is_ok());
    assert!(arc.extension(true, 12.6, Extend::Round).is_err());
    // On its own circle an arc may go round as often as asked
    assert!(arc.extension(true, 40.0, Extend::Natural).is_ok());
}
