// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves through points with a given direction and a given bend at their ends.

use geom::{Curve, CurveEnd, Frame, Segment, Spline};
use num::{Fault, Vec3};
use std::sync::Arc;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

const NONE: CurveEnd = CurveEnd { direction: None, bend: None };

/// Direction and bend by the formula (C' x C'') x C' / |C'|⁴.
fn seen(spline: &Spline, t: f64) -> CurveEnd {
    let [_, one, two] = spline.derivatives(t);
    CurveEnd { direction: one.unit(), bend: Some(one.cross(two).cross(one) / one.dot(one).powi(2)) }
}

fn rows() -> Vec<Vec<Vec3>> {
    vec![
        vec![v(0.0, 0.0, 0.0), v(30.0, 10.0, 0.0)],
        vec![v(0.0, 0.0, 0.0), v(10.0, 8.0, 0.0), v(25.0, 3.0, 0.0), v(40.0, 12.0, 0.0)],
        vec![v(5.0, 1.0, 2.0), v(9.0, 8.0, 7.0), v(20.0, 5.0, 1.0), v(22.0, -6.0, 3.0), v(35.0, 0.0, 9.0)],
        (0..40).map(|i| f64::from(i) * 0.4).map(|a| v(20.0 * a.cos(), 20.0 * a.sin(), 3.0 * a)).collect(),
        // Neighbours at distances from 0.05 to 60 mm
        vec![v(0.0, 0.0, 0.0), v(0.05, 0.0, 0.0), v(60.0, 5.0, 0.0), v(61.0, 9.0, 0.0)],
    ]
}

/// The free spline with the direction and the bend that it has there anyway is the same spline.
#[test]
fn its_own_bend_changes_nothing() {
    for points in rows() {
        let free = Spline::fitted(&points, false, [None, None]).unwrap();
        let (one, two) = (seen(&free, 0.0), seen(&free, 1.0));
        for ends in [[one, two], [one, NONE], [NONE, two], [CurveEnd { direction: None, ..one }, two]] {
            let again = Spline::fitted_with(&points, ends).unwrap();
            assert_eq!(again.knots, free.knots);
            for (p, q) in again.points.iter().zip(&free.points) {
                assert!((*p - *q).length() < 1e-9, "{:?}", *p - *q);
            }
        }
    }
}

/// The points are passed and the ends are as given, to 1e-9.
#[test]
fn points_and_ends_are_kept() {
    for points in rows() {
        for radius in [f64::INFINITY, 200.0, 30.0, -12.0, 3.0] {
            let last = points.len() - 1;
            let ends = [points[1] - points[0], points[last] - points[last - 1]].map(|way| {
                let side = v(0.3, 1.0, 0.2).cross(way).unit().unwrap();
                CurveEnd { direction: Some(way + side * way.length() * 0.2), bend: None }
            });
            let ends = ends.map(|end| {
                let way = end.direction.unwrap().unit().unwrap();
                let side = way.cross(v(0.0, 0.1, 1.0)).unit().unwrap();
                CurveEnd { bend: Some(side / radius), ..end }
            });
            for given in [ends, [ends[0], NONE], [NONE, ends[1]], [ends[0], CurveEnd { bend: None, ..ends[1] }]] {
                let curve = Spline::fitted_with(&points, given).unwrap();
                curve.check().unwrap();
                for p in &points {
                    assert!((curve.point(curve.nearest(*p)) - *p).length() < 1e-9);
                }
                for (i, end) in given.iter().enumerate() {
                    let own = seen(&curve, i as f64);
                    if let Some(way) = end.direction {
                        assert!((own.direction.unwrap() - way.unit().unwrap()).length() < 1e-9);
                    }
                    if let Some(bend) = end.bend {
                        let gap = (own.bend.unwrap() - bend).length();
                        assert!(gap < 1e-9, "{gap} of {} at {i}, {} points", bend.length(), points.len());
                    }
                }
            }
        }
    }
}

/// The integral that the curve keeps low: the squares of its first three derivatives by the parameter, with the weights
/// that `Spline::fitted` names.
fn cost(curve: &Spline) -> f64 {
    let own = Curve::Spline(Arc::new(curve.clone()));
    let count = 5_000;
    let part = |i: i32| {
        let d = own.all_derivatives((f64::from(i) + 0.5) / f64::from(count), 3);
        25.6 * d[1].dot(d[1]) + d[2].dot(d[2]) + 0.2048 * d[3].dot(d[3])
    };
    (0..count).map(part).sum::<f64>() / f64::from(count)
}

/// Among the curves through the same points with this end it is the calmest one: what other curves with the same end
/// differ by makes it worse, added or taken away, and equally so, because the integral is level there.
#[test]
fn it_bends_least_of_all_with_this_end() {
    let points = rows()[1].clone();
    let end = CurveEnd { direction: Some(v(1.0, 2.0, 0.0)), bend: Some(v(-0.06, 0.03, 0.0)) };
    let curve = Spline::fitted_with(&points, [end, NONE]).unwrap();
    let own = cost(&curve);
    for (angle, bend) in [(0.3f64, 0.05), (-0.4, 0.0), (0.0, -0.1)] {
        let far = CurveEnd {
            direction: Some(v(angle.cos(), angle.sin(), 0.0)),
            bend: Some(v(-angle.sin(), angle.cos(), 0.0) * bend),
        };
        let other = Spline::fitted_with(&points, [end, far]).unwrap();
        let mixed = |share: f64| {
            let mut mixed = curve.clone();
            for (point, other) in mixed.points.iter_mut().zip(&other.points) {
                *point = *point + (*other - *point) * share;
            }
            cost(&mixed)
        };
        let (more, less) = (mixed(0.1) - own, mixed(-0.1) - own);
        assert!(more > 0.0 && less > 0.0, "{more} {less}");
        assert!((more - less).abs() < 1e-4 * more, "{more} {less}");
    }
}

/// The way out of a segment, by hand: a circle, a line, both ways round.
#[test]
fn how_a_piece_goes_on() {
    let circle = Curve::Circle { frame: Frame::WORLD, radius: 4.0 };
    let quarter = Segment { curve: circle, start: 0.0, end: std::f64::consts::FRAC_PI_2 };
    let near = |a: Option<Vec3>, b: Vec3| (a.unwrap() - b).length() < 1e-14;
    let end = quarter.beyond(true).unwrap();
    assert!(near(end.direction, v(-1.0, 0.0, 0.0)) && near(end.bend, v(0.0, -0.25, 0.0)));
    let start = quarter.beyond(false).unwrap();
    assert!(near(start.direction, v(0.0, -1.0, 0.0)) && near(start.bend, v(-0.25, 0.0, 0.0)));
    assert_eq!(quarter.reversed().beyond(true).unwrap(), start);
    assert_eq!(start.reversed().direction, start.direction.map(|way| -way));
    let line = Segment { curve: Curve::Line { origin: Vec3::ZERO, direction: Vec3::Y }, start: 1.0, end: 5.0 };
    assert_eq!(line.beyond(true).unwrap(), CurveEnd { direction: Some(Vec3::Y), bend: Some(Vec3::ZERO) });
}

/// Without a bend it is `Spline::fitted`, to the last bit.
#[test]
fn without_a_bend_it_is_the_old_curve() {
    let points = rows()[2].clone();
    let way = v(1.0, 1.0, 0.0);
    let end = CurveEnd { direction: Some(way), bend: None };
    let old = Spline::fitted(&points, false, [Some(way.unit().unwrap()), None]).unwrap();
    assert_eq!(Spline::fitted_with(&points, [end, NONE]).unwrap(), old);
}

#[test]
fn wrong_input_is_refused() {
    let points = rows()[1].clone();
    let end = |direction, bend| CurveEnd { direction, bend };
    let along = Spline::fitted(&points, false, [None, None]).unwrap().derivatives(0.0)[1];
    for (points, first, word) in [
        (&points[..], end(Some(v(1.0, 0.0, 0.0)), Some(v(0.01, 0.1, 0.0))), "square"),
        (&points[..], end(Some(Vec3::ZERO), Some(v(0.0, 0.1, 0.0))), "no length"),
        (&points[..], end(Some(v(1.0, 0.0, 0.0)), Some(v(0.0, f64::NAN, 0.0))), "not a number"),
        (&points[..], end(None, Some(along)), "along the bend"),
        (&points[..1], end(None, Some(v(0.0, 0.1, 0.0))), "too few"),
        (&[points[0], points[0]][..], end(None, Some(v(0.0, 0.1, 0.0))), "on one another"),
    ] {
        let error = Spline::fitted_with(points, [first, NONE]).unwrap_err();
        assert!(error.fault == Fault::Refused && error.text.contains(word), "{word}: {error}");
    }
}
