// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Places at a length along a piece of a curve, against `cases/judged/curves_place.txt`.

mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_told::{list, points, vec};
use geom::{Curve, Frame, Segment, Spline};
use judged::{Case, Ours};
use std::f64::consts::PI;
use std::sync::Arc;

fn curve(case: &Case) -> Curve {
    if case.word("what") == "spline" {
        let mut weights = case.list("weights");
        if weights.iter().all(|&w| w == weights[0]) {
            weights.clear();
        }
        let (degree, knots) = (case.number("degree") as usize, case.list("knots"));
        let spline = Spline { degree, knots, points: points(case, "points"), weights };
        spline.check().expect("a spline");
        return Curve::Spline(Arc::new(spline));
    }
    let frame = Frame::new(vec(case.three("origin")), vec(case.three("z")), vec(case.three("x"))).expect("a frame");
    match case.word("what") {
        "line" => Curve::Line { origin: frame.origin, direction: frame.z },
        "circle" => Curve::Circle { frame, radius: case.number("radius") },
        "ellipse" => Curve::Ellipse { frame, major: case.number("major"), minor: case.number("minor") },
        other => panic!("{other}"),
    }
}

/// How far the curve leaves the straight ways between neighbouring places, and how much it turns within one, both
/// beyond what was asked. Only points and first derivatives of the curve are used.
fn measured(segment: &Segment, places: &[f64], distance: f64, angle: f64) -> (f64, f64) {
    let (mut far, mut turned) = (0.0f64, 0.0f64);
    for pair in places.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let first = segment.curve.point(a);
        let chord = segment.curve.point(b) - first;
        let (mut turn, mut before) = (0.0, None);
        for i in 0..=400 {
            let t = a + (b - a) * (i as f64 / 400.0).clamp(1e-9, 1.0 - 1e-9);
            let [point, way, _] = segment.curve.derivatives(t);
            let out = point - first;
            let share = (out.dot(chord) / chord.dot(chord).max(1e-300)).clamp(0.0, 1.0);
            far = far.max((out - chord * share).length());
            if let Some(last) = before {
                let last: num::Vec3 = last;
                turn += last.cross(way).length().atan2(last.dot(way));
            }
            before = Some(way);
        }
        turned = turned.max(turn);
    }
    ((far - distance).max(0.0), (turned - angle).max(0.0))
}

#[test]
fn curves_place() {
    judged::compare("curves_place", |case| {
        let segment = Segment { curve: curve(case), start: case.number("start"), end: case.number("end") };
        let value = case.number("value");
        let places = match case.word("ask") {
            "at" => vec![segment.at_length(value)?],
            "evenly" => segment.evenly(value as usize)?,
            "every" => segment.every(value)?,
            "polyline" => segment.polyline(value, case.number("angle"))?,
            other => panic!("{other}"),
        };
        let mut values = vec![("length".to_string(), vec![segment.length()])];
        if case.word("ask") == "polyline" {
            let (first, last) = (places[0], places[places.len() - 1]);
            assert!((first, last) == (segment.start, segment.end), "{}: not from end to end", case.name);
            let onwards = (segment.end - segment.start).signum();
            assert!(places.windows(2).all(|p| (p[1] - p[0]) * onwards > 0.0), "{}: not in order", case.name);
            let (gap, turn) = measured(&segment, &places, value, case.number("angle"));
            values.push(("p0".into(), list(segment.curve.point(first))));
            values.push(("p1".into(), list(segment.curve.point(last))));
            values.push(("over_gap".into(), vec![gap]));
            values.push(("over_turn".into(), vec![turn]));
        } else {
            values.push(("count".into(), vec![places.len() as f64]));
            for (i, t) in places.into_iter().enumerate() {
                values.push((format!("p{i}"), list(segment.curve.point(t))));
            }
        }
        Ok::<_, num::Error>(Ours { values, ..Ours::default() })
    });
}

/// OpenCascade goes on behind the end of a piece and finds a place there; we refuse, so these are no cases of the file.
#[test]
fn beyond_the_ends() {
    let circle = Curve::Circle { frame: Frame::WORLD, radius: 10.0 };
    let half = Segment { curve: circle, start: 0.0, end: PI };
    for length in [31.42, 40.0, -31.42, f64::NAN, f64::INFINITY] {
        assert!(half.at_length(length).is_err(), "{length}");
    }
    assert_eq!(half.at_length(-10.0 * PI).unwrap(), 0.0);
    assert!(half.every(-1.0).is_err() && half.every(f64::NAN).is_err() && half.evenly(0).is_err());
    assert!(half.polyline(1.0, 0.0).is_err() && half.polyline(f64::NAN, 1.0).is_err());
    assert!(Segment { start: 1.0, end: 1.0, ..half }.evenly(3).is_err(), "a piece without a length");
}
