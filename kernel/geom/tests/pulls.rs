// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How a curve through points follows them: against differences of curves that `Spline::fitted` makes.

use geom::Spline;
use num::Vec3;

const POINTS: [(f64, f64, f64); 6] =
    [(3.0, 1.0, 0.0), (12.0, 7.0, 1.0), (15.0, 9.0, -1.0), (31.0, 4.0, 0.0), (40.0, 18.0, 2.0), (44.0, 40.0, 0.0)];

fn points() -> Vec<Vec3> {
    POINTS.map(|(x, y, z)| Vec3::new(x, y, z)).to_vec()
}

/// The value of an order from 0 to 2 at t.
fn value(points: &[Vec3], closed: bool, ends: [Option<Vec3>; 2], t: f64, order: usize) -> Vec3 {
    Spline::fitted(points, closed, ends).unwrap().derivatives(t)[order]
}

/// The slope of a function at 0, with an error of the sixth power of the step.
fn slope(step: f64, f: impl Fn(f64) -> Vec3) -> Vec3 {
    let pair = |k: f64| (f(k * step) - f(-k * step)) / step;
    pair(1.0) * 0.75 - pair(2.0) * 0.15 + pair(3.0) / 60.0
}

#[test]
fn the_curve_follows_its_points() {
    let ends = [Some(Vec3::new(1.0, 2.0, 0.0)), Some(Vec3::new(0.5, 1.0, 0.0))];
    let kinds = [
        (false, [None, None]),
        (true, [None, None]),
        (false, ends),
        (false, [None, ends[1]]),
        (false, [ends[0], None]),
    ];
    for (closed, ends) in kinds {
        let points = points();
        let follows = Spline::follows(&points, closed, ends).unwrap();
        let fitted = Spline::fitted(&points, closed, ends).unwrap();
        assert_eq!(follows.curve.knots, fitted.knots);
        for (one, two) in follows.curve.points.iter().zip(&fitted.points) {
            assert!((*one - *two).length() < 1e-10, "{:e} apart", (*one - *two).length());
        }
        for t in [0.0, 0.07, 0.31, 0.5, 0.83, 1.0] {
            for order in 0..3 {
                let pulls = follows.at(t, order);
                let size = 1.0 + value(&points, closed, ends, t, order).length();
                for i in 0..points.len() {
                    for (axis, pull) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().zip(pulls.points[i]) {
                        let expected = slope(0.02, |by| {
                            let mut moved = points.clone();
                            moved[i] = moved[i] + axis * by;
                            value(&moved, closed, ends, t, order)
                        });
                        let off = (expected - pull).length();
                        assert!(
                            off < 2e-7 * size,
                            "{closed} {ends:?} {t} {order} {i} {axis:?}: {pull:?}, not {expected:?}"
                        );
                    }
                }
                for i in 0..2 {
                    let Some(end) = ends[i] else { continue };
                    let side = Vec3::new(-end.y, end.x, 0.0).unit().unwrap();
                    let expected = slope(0.02, |turn| {
                        let mut turned = ends;
                        turned[i] = Some(end.unit().unwrap() * turn.cos() + side * turn.sin());
                        value(&points, closed, turned, t, order)
                    });
                    let off = (expected - side * pulls.ends[i]).length();
                    assert!(off < 2e-7 * size, "end {i} at {t}, {order}: {}, not {expected:?}", pulls.ends[i]);
                }
            }
        }
        for i in 0..points.len() {
            let (place, _) = follows.place(i);
            assert!((follows.curve.point(place) - points[i]).length() < 1e-9);
        }
    }
}

#[test]
fn the_third_derivative_and_the_places_follow_too() {
    let points = points();
    let follows = Spline::follows(&points, false, [None, None]).unwrap();
    let third = |points: &[Vec3], t: f64| {
        let (first, shares) = Spline::fitted(points, false, [None, None]).map(|s| (s.shares(t), s)).unwrap();
        let (from, shares) = (first.0, (first.1, shares));
        shares.0.iter().enumerate().fold(Vec3::ZERO, |sum, (j, share)| sum + shares.1.points[from + j] * share[3])
    };
    let pulls = follows.at(0.37, 3);
    for i in 0..points.len() {
        let moved = |by: f64| {
            let mut moved = points.clone();
            moved[i].x += by;
            moved
        };
        let expected = slope(0.02, |by| third(&moved(by), 0.37));
        assert!((expected - pulls.points[i][0]).length() < 1e-5 * (1.0 + expected.length()), "{i}");
        let place = |by: f64| Spline::follows(&moved(by), false, [None, None]).unwrap().place(2).0;
        let expected = slope(0.02, |by| Vec3::X * place(by)).x;
        assert!((expected - follows.place(2).1[i].x).abs() < 1e-10, "{i}");
    }
}

#[test]
fn what_has_no_curve_is_refused() {
    let one = Vec3::new(1.0, 1.0, 0.0);
    assert!(Spline::follows(&[one, one], false, [None, None]).is_err());
    assert!(Spline::follows(&[one], false, [None, None]).is_err());
    assert!(Spline::follows(&points(), true, [Some(one), None]).is_err());
}
