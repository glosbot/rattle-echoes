// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves that join two others, against the conditions at their ends.

use geom::{Curve, Frame, Segment, Smooth, Spline, blend};
use num::{Fault, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

const KINDS: [Smooth; 2] = [Smooth::Direction, Smooth::Bend];

fn line(a: Vec3, b: Vec3) -> Segment {
    let way = b - a;
    Segment { curve: Curve::Line { origin: a, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

fn arc(origin: Vec3, radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame { origin, ..Frame::WORLD }, radius }, start, end }
}

fn spline(points: &[Vec3]) -> Segment {
    let spline = Spline::fitted(points, false, [None, None]).unwrap();
    Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
}

/// Place, direction and bend of a segment where it is left (or reached, turned round), by the formula
/// (C' x C'') x C' / |C'|⁴.
fn seen(segment: &Segment, at_end: bool) -> (Vec3, Vec3, Vec3) {
    let t = if at_end { segment.end } else { segment.start };
    let [point, one, two] = segment.curve.derivatives(t);
    let grows = (segment.start < segment.end) == at_end;
    let way = one.unit().unwrap();
    (point, if grows { way } else { -way }, one.cross(two).cross(one) / one.dot(one).powi(2))
}

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

#[test]
fn both_ends_agree() {
    let ends = [
        line(v(0.0, 0.0, 0.0), v(5.0, 1.0, 0.0)),
        arc(v(20.0, 10.0, 3.0), 4.0, 0.3, 2.0),
        arc(v(-20.0, 5.0, 0.0), 0.5, 2.0, -1.0),
        spline(&[v(30.0, 0.0, 0.0), v(35.0, 5.0, 4.0), v(42.0, 3.0, 9.0), v(50.0, 9.0, 5.0)]),
        spline(&[v(0.0, 60.0, 0.0), v(9.0, 62.0, 1.0), v(12.0, 70.0, -4.0)]).reversed(),
    ];
    for (i, one) in ends.iter().enumerate() {
        for other in &ends[i + 1..] {
            for sides in [(true, true), (true, false), (false, true), (false, false)] {
                for smooth in KINDS.iter().flat_map(|&a| KINDS.map(|b| [a, b])) {
                    for pull in [[1.0, 1.0], [0.4, 1.7]] {
                        let curve = blend((one, sides.0), (other, sides.1), smooth, pull).unwrap();
                        let curve =
                            Segment { start: 0.0, end: curve.domain().1, curve: Curve::Spline(Arc::new(curve)) };
                        for (k, given) in [seen(one, sides.0), seen(other, sides.1)].into_iter().enumerate() {
                            let own = seen(&curve, k == 1);
                            assert!((own.0 - given.0).length() < 1e-9);
                            assert!((own.1 + given.1).length() < 1e-9);
                            if smooth[k] == Smooth::Bend {
                                assert!((own.2 - given.2).length() < 1e-9 * (1.0 + given.2.length()));
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The curve between two pieces of one line is this line, at an even speed.
#[test]
fn in_one_line_it_is_the_line() {
    let (a, b) = (v(1.0, 2.0, 3.0), v(4.0, 6.0, 15.0));
    let on = |share: f64| a + (b - a) * share;
    for smooth in KINDS.iter().flat_map(|&a| KINDS.map(|b| [a, b])) {
        let curve = blend((&line(on(0.0), on(0.2)), true), (&line(on(0.7), on(1.0)), false), smooth, [1.0; 2]).unwrap();
        let (_, last) = curve.domain();
        for i in 0..=20 {
            let share = f64::from(i) / 20.0;
            assert!((curve.point(last * share) - on(0.2 + 0.5 * share)).length() < 1e-12);
        }
    }
}

/// A given example worked out by hand: from the end of a line along x to a line along y, 10 away in both directions.
#[test]
fn a_corner_by_hand() {
    let one = line(v(-5.0, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let other = line(v(10.0, 10.0, 0.0), v(10.0, 20.0, 0.0));
    let far = 200.0f64.sqrt();
    let curve = blend((&one, true), (&other, false), [Smooth::Direction; 2], [1.0, 2.0]).unwrap();
    let wanted = [v(0.0, 0.0, 0.0), v(far / 3.0, 0.0, 0.0), v(10.0, 10.0 - far * 2.0 / 3.0, 0.0), v(10.0, 10.0, 0.0)];
    assert!(curve.points.iter().zip(wanted).all(|(p, q)| (*p - q).length() < 1e-12));
    let curve = blend((&one, true), (&other, false), [Smooth::Bend; 2], [1.0, 1.0]).unwrap();
    let step = far / 5.0;
    let wanted = [0.0, step, 2.0 * step].map(|x| v(x, 0.0, 0.0));
    assert!(curve.points.iter().zip(wanted).all(|(p, q)| (*p - q).length() < 1e-12));
    assert_eq!(curve.points.len(), 6);
}

#[test]
fn wrong_input_is_refused() {
    let one = line(v(0.0, 0.0, 0.0), v(5.0, 0.0, 0.0));
    let next = line(v(5.0, 0.0, 0.0), v(5.0, 5.0, 0.0));
    let over = line(v(20.0, 0.0, 0.0), v(9.0, 0.0, 0.0));
    let far = line(v(9.0, 4.0, 0.0), v(12.0, 4.0, 0.0));
    let stands = Spline {
        degree: 2,
        knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        points: vec![v(0.0, 9.0, 0.0), v(3.0, 9.0, 0.0), v(3.0, 9.0, 0.0)],
        weights: Vec::new(),
    };
    let stands = Segment { curve: Curve::Spline(Arc::new(stands)), start: 0.0, end: 1.0 };
    let nothing = Segment { end: f64::NAN, ..one.clone() };
    for (one, other, pull, word) in [
        ((&one, true), (&next, false), [1.0; 2], "touch"),
        // The start of the second line is the far end: the curve would arrive from behind
        ((&one, true), (&over, false), [1.0; 2], "turn round"),
        ((&one, true), (&far, false), [0.0, 1.0], "pull"),
        ((&one, true), (&far, false), [1.0, f64::INFINITY], "pull"),
        ((&stands, true), (&far, false), [1.0; 2], "stands still"),
        ((&nothing, true), (&far, false), [1.0; 2], "not a number"),
    ] {
        let error = blend(one, other, [Smooth::Bend; 2], pull).unwrap_err();
        assert!(error.fault == Fault::Refused && error.text.contains(word), "{word}: {error}");
    }
}

/// Between two arcs of one circle a curve with the same bend comes near the circle itself.
#[test]
fn between_arcs_of_one_circle() {
    let (one, other) = (arc(Vec3::ZERO, 10.0, -1.0, 0.0), arc(Vec3::ZERO, 10.0, FRAC_PI_2, PI));
    // The speed of an even walk around the quarter, as a part of the straight way
    let pull = 10.0 * FRAC_PI_2 / 200.0f64.sqrt();
    let curve = blend((&one, true), (&other, false), [Smooth::Bend; 2], [pull; 2]).unwrap();
    let (_, last) = curve.domain();
    // Hermite's error: sixth derivative / 6! times (t (1 - t))³: 10 (π/2)⁶ / 720 / 64
    let most = 10.0 * FRAC_PI_2.powi(6) / 720.0 / 64.0;
    for i in 0..=100 {
        let gap = (curve.point(last * f64::from(i) / 100.0).length() - 10.0).abs();
        assert!(gap < most, "{gap} {most}");
    }
}
