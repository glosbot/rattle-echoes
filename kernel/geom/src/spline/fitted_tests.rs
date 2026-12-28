// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The curve through the points of a sketch, against numbers of a second program and against its own rule.

use super::tests::{Dice, near};
use crate::Spline;
use num::Vec3;

const FIVE: [(f64, f64); 5] = [(0.0, 0.0), (10.0, 0.0), (14.0, 6.0), (20.0, 7.0), (30.0, 0.0)];

fn flat(points: &[(f64, f64)]) -> Vec<Vec3> {
    points.iter().map(|&(x, y)| Vec3::new(x, y, 0.0)).collect()
}

/// The parameters that the rule gives to the points.
fn parameters(points: &[Vec3], around: bool) -> Vec<f64> {
    let next = points.iter().skip(1).chain(if around { points.first() } else { None });
    let lengths: Vec<f64> = points.iter().zip(next).map(|(a, b)| (*b - *a).length()).collect();
    let roots: Vec<f64> = lengths.iter().map(|length| (length + 2.2 / lengths.len() as f64).sqrt()).collect();
    let sum: f64 = roots.iter().sum();
    (0..=roots.len()).map(|i| roots[..i].iter().sum::<f64>() / sum).collect()
}

/// The numbers come from a program in another language that solves the same rule in another way.
#[test]
fn it_is_the_curve_of_a_second_program() {
    let open = [
        (4.8695233983, -1.5190975062),
        (10.6560044803, 0.8022620561),
        (14.0974480228, 6.0913128068),
        (19.7713501054, 7.0630585808),
        (26.6513933506, 3.2314220746),
    ];
    let closed = [
        (4.1143378153, -0.754347747),
        (13.5323849174, 4.4148808574),
        (21.1160868978, 6.6333003984),
        (29.4881709083, -0.2876443305),
        (6.4138806368, -0.1101740465),
    ];
    for (around, places) in [(false, open), (true, closed)] {
        let curve = Spline::fitted(&flat(&FIVE), around, [None, None]).unwrap();
        for (i, place) in flat(&places).into_iter().enumerate() {
            near(curve.point(0.1 + 0.2 * i as f64), place, 1e-9);
        }
    }
}

#[test]
fn it_passes_its_points_and_is_smooth() {
    let mut dice = Dice::new(11);
    for (count, around) in
        [(2, false), (3, false), (3, true), (4, true), (7, false), (7, true), (90, false), (90, true)]
    {
        // Far from the origin, in space, with long and short ways.
        let base = Vec3::new(4000.0, -7000.0, 300.0);
        let points: Vec<Vec3> = (0..count)
            .map(|i| base + Vec3::new((i * i) as f64 * 0.3, 5.0 * (i % 2) as f64, 0.0) + dice.point(3.0))
            .collect();
        let curve = Spline::fitted(&points, around, [None, None]).unwrap();
        curve.check().unwrap();
        let pieces = if around { count } else { count - 1 };
        assert_eq!((curve.degree, curve.points.len(), curve.domain()), (5, 5 * pieces + 5, (0.0, 1.0)));
        for (point, t) in points.iter().zip(parameters(&points, around)) {
            near(curve.point(t), *point, 1e-9);
        }
        near(curve.point(1.0), points[if around { 0 } else { count - 1 }], 1e-11);
        // Every knot inside counts once, and there the first four derivatives of a curve of degree 5 agree.
        assert!(curve.knots[5..curve.knots.len() - 5].windows(2).all(|pair| pair[0] < pair[1]));
        if around {
            let [start, end] = [0.0, 1.0].map(|t| curve.derivatives(t));
            for k in 0..3 {
                near(start[k], end[k], 1e-9 * (5 * pieces).pow(k as u32) as f64);
            }
        }
    }
}

/// Five points in a row that lie closer together than the steps of the curve still settle it.
#[test]
fn short_and_long_ways_mix() {
    let points = flat(&[(0.0, 0.0), (0.01, 0.0), (0.02, 0.001), (0.03, 0.0), (0.04, 0.0), (90.0, 5.0), (90.0, 300.0)]);
    let curve = Spline::fitted(&points, false, [None, None]).unwrap();
    for (point, t) in points.iter().zip(parameters(&points, false)) {
        near(curve.point(t), *point, 1e-9);
    }
}

#[test]
fn a_larger_drawing_has_another_curve() {
    let small = Spline::fitted(&flat(&FIVE), false, [None, None]).unwrap();
    let large = Spline::fitted(&FIVE.map(|(x, y)| Vec3::new(10.0 * x, 10.0 * y, 0.0)), false, [None, None]).unwrap();
    let apart = (0..=100).map(|i| (large.point(i as f64 / 100.0) - small.point(i as f64 / 100.0) * 10.0).length());
    assert!(apart.fold(0.0, f64::max) > 0.1);
}

#[test]
fn two_points_give_the_straight_line_run_through_evenly() {
    let line = Spline::fitted(&flat(&[(1.0, 2.0), (4.0, 6.0)]), false, [None, None]).unwrap();
    near(line.point(0.25), Vec3::new(1.75, 3.0, 0.0), 1e-12);
    near(line.point(0.5), Vec3::new(2.5, 4.0, 0.0), 1e-12);
}

#[test]
fn an_end_heads_where_it_is_told() {
    let points = flat(&FIVE);
    let free = Spline::fitted(&points, false, [None, None]).unwrap();
    let ways = [Vec3::new(1.0, 1.0, 0.0), Vec3::new(3.0, 0.0, 4.0)];
    let bound = Spline::fitted(&points, false, [Some(ways[0]), Some(ways[1])]).unwrap();
    for (t, way) in [(0.0, ways[0]), (1.0, ways[1])] {
        let speed = free.derivatives(t)[1].length() * 1.0308;
        near(bound.derivatives(t)[1], way.unit().unwrap() * speed, 1e-7);
    }
    for (point, t) in points.iter().zip(parameters(&points, false)) {
        near(bound.point(t), *point, 1e-9);
    }
}

#[test]
fn it_says_what_it_cannot_do() {
    let points = flat(&FIVE);
    assert!(Spline::fitted(&points[..1], false, [None, None]).is_err());
    assert!(Spline::fitted(&points[..2], true, [None, None]).is_err());
    assert!(Spline::fitted(&[points[0], points[0], points[1]], false, [None, None]).is_err());
    assert!(Spline::fitted(&points, true, [Some(Vec3::X), None]).is_err());
    assert!(Spline::fitted(&points, false, [Some(Vec3::ZERO), None]).is_err());
    assert!(Spline::fitted(&[points[0], Vec3::new(f64::NAN, 0.0, 0.0)], false, [None, None]).is_err());
    // A hundred points on a hundredth of a millimetre and a hundred on ten metres: more points than the even steps can
    // tell apart.
    let uneven: Vec<Vec3> = (0..200)
        .map(|i| {
            if i < 100 {
                Vec3::new(i as f64 * 1e-4, (i % 2) as f64 * 1e-4, 0.0)
            } else {
                Vec3::X * (100.0 * (i - 99) as f64)
            }
        })
        .collect();
    assert!(Spline::fitted(&uneven, false, [None, None]).is_err());
}
