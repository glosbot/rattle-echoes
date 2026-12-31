// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Splines without a seam, against their opened forms and against de Boor's rule written down here.

use geom::{Curve, Frame, Periodic, PeriodicSurface, Segment, Spline, SplineSurface, Surface};
use num::Vec3;
use std::f64::consts::TAU;
use std::sync::Arc;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn ring(degree: usize, knots: &[f64], weights: Option<&[f64]>) -> Periodic {
    let count = knots.len() - 1;
    let point = |i: usize| {
        let a = TAU * i as f64 / count as f64;
        v(20.0 * a.cos(), 12.0 * a.sin(), 3.0 * (2.0 * a).sin() + i as f64 * 0.1)
    };
    Periodic {
        degree,
        knots: knots.to_vec(),
        points: (0..count).map(point).collect(),
        weights: weights.map(<[f64]>::to_vec),
    }
}

fn rings() -> Vec<Periodic> {
    let weights = [1.0, 2.0, 0.5, 1.0, 3.0, 1.0, 0.7];
    let uneven = [0.0, 1.0, 1.5, 3.0, 4.0, 4.2, 6.0, 7.0];
    let mut result = Vec::new();
    for degree in [1, 2, 3, 5] {
        result.push(ring(degree, &uneven, None));
        result.push(ring(degree, &uneven, Some(&weights)));
    }
    // An inner knot twice, the knot at the seam twice, fewer points than the degree
    result.push(ring(3, &[-2.0, -1.0, -1.0, 0.0, 1.0, 2.5, 3.0], None));
    result.push(ring(3, &[-2.0, -1.0, 0.0, 1.0, 2.5, 3.0, 3.0], None));
    result.push(ring(5, &[0.1, 0.2, 0.5, 0.7], None));
    result
}

/// The point by de Boor's rule, from the definition of the knots and points in the comment of `Periodic`.
fn by_hand(ring: &Periodic, t: f64) -> Vec3 {
    let (count, p) = (ring.points.len() as isize, ring.degree as isize);
    let period = ring.knots[count as usize] - ring.knots[0];
    let knot = |i: isize| ring.knots[i.rem_euclid(count) as usize] + period * i.div_euclid(count) as f64;
    let step = (0..count).rev().find(|&i| knot(i) <= t && knot(i) < knot(i + 1)).unwrap();
    let row = |i: isize| {
        let i = i.rem_euclid(count) as usize;
        let w = ring.weights.as_ref().map_or(1.0, |weights| weights[i]);
        (ring.points[i] * w, w)
    };
    // Point i counts from knot i - p to knot i + 1: on the step from knot s these are s to s + p
    let mut net: Vec<(Vec3, f64)> = (step..=step + p).map(row).collect();
    for level in 1..=p {
        for j in (level..=p).rev() {
            let i = step + j;
            let (from, to) = (knot(i - p), knot(i + 1 - level));
            let share = (t - from) / (to - from);
            let (a, b) = (net[(j - 1) as usize], net[j as usize]);
            net[j as usize] = (a.0 * (1.0 - share) + b.0 * share, a.1 * (1.0 - share) + b.1 * share);
        }
    }
    net[p as usize].0 / net[p as usize].1
}

#[test]
fn points_agree_with_the_rule_and_with_the_opened_curve() {
    for ring in rings() {
        ring.check().unwrap();
        let (first, period) = (ring.knots[0], ring.period());
        let opened = ring.opened();
        opened.check().unwrap();
        assert!(opened.is_closed());
        assert_eq!(opened.domain(), (first, *ring.knots.last().unwrap()));
        for i in 0..200 {
            let t = first + period * f64::from(i) / 200.0;
            let own = ring.point(t);
            assert!((own - by_hand(&ring, t)).length() < 1e-12 * 20.0, "degree {} at {t}", ring.degree);
            assert!((own - opened.point(t)).length() < 1e-12 * 20.0);
            for rounds in [-2.0, 1.0] {
                assert!((own - ring.point(t + period * rounds)).length() < 1e-11);
            }
        }
    }
}

/// Where the knot at the seam counts once, all derivatives below the degree agree there.
#[test]
fn derivatives_agree_at_the_seam() {
    for ring in rings() {
        let opened = Curve::Spline(Arc::new(ring.opened()));
        let ends = [ring.knots[0], ring.knots[ring.points.len()]];
        // Turned round, the last piece begins at the seam, and every second derivative changes its sign
        let back = Curve::Spline(Arc::new(ring.opened().reversed()));
        let (one, two) = (opened.all_derivatives(ends[0], ring.degree), back.all_derivatives(ends[0], ring.degree));
        for (order, (a, b)) in one.iter().zip(&two).enumerate().take(ring.smoothness() + 1) {
            let b = if order % 2 == 1 { -*b } else { *b };
            let size = 1.0 + a.length();
            assert!((*a - b).length() < 1e-9 * size, "degree {}, order {order}: {a:?} {b:?}", ring.degree);
        }
    }
}

fn same(a: &Periodic, b: &Periodic, near: f64) {
    assert_eq!((a.degree, &a.knots), (b.degree, &b.knots));
    for (p, q) in a.points.iter().zip(&b.points) {
        assert!((*p - *q).length() < near, "{p:?} {q:?}");
    }
    assert_eq!(a.weights.is_some(), b.weights.is_some());
}

#[test]
fn there_and_back() {
    for ring in rings() {
        let back = Periodic::closing(&ring.opened(), 1e-9);
        if ring.degree == 1 {
            assert!(back.is_none(), "corners everywhere, at the seam too");
            continue;
        }
        let back = back.unwrap();
        assert_eq!(back.smoothness(), ring.smoothness());
        same(&back, &ring, 1e-9);
    }
}

/// A closed spline through points has no seam in truth, and a point that is moved leaves none.
#[test]
fn a_moved_point_leaves_no_kink() {
    let points: Vec<Vec3> =
        (0..9).map(|i| TAU * f64::from(i) / 9.0).map(|a| v(30.0 * a.cos(), 20.0 * a.sin(), 0.0)).collect();
    for spline in [Spline::through_closed(&points).unwrap(), Spline::fitted(&points, true, [None, None]).unwrap()] {
        let mut ring = Periodic::closing(&spline, 1e-9).unwrap();
        assert_eq!(ring.smoothness(), ring.degree - 1);
        ring.points[0] = ring.points[0] + v(3.0, 1.0, 2.0);
        let last = ring.points.len() - 1;
        ring.points[last] = ring.points[last] + v(-2.0, 1.0, 0.0);
        let opened = ring.opened();
        let (first, end) = opened.domain();
        let (a, b) = (opened.derivatives(first), opened.derivatives(end));
        for order in 0..3 {
            assert!((a[order] - b[order]).length() < 1e-9 * (1.0 + a[order].length()));
        }
        // The same with the point of the opened curve breaks it
        let mut open = spline.clone();
        open.points[1] = open.points[1] + v(3.0, 1.0, 2.0);
        assert!(Periodic::closing(&open, 1e-6).is_none());
    }
}

/// A circle of rational pieces goes on smoothly, but its speed is not that of one polynomial: the knot stays double.
#[test]
fn a_circle() {
    let circle = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 5.0 }, start: 0.0, end: TAU };
    let ring = Periodic::closing(&circle.to_spline(), 1e-9).unwrap();
    assert_eq!((ring.degree, ring.smoothness()), (2, 0));
    let last = ring.period();
    for i in 0..100 {
        assert!((ring.point(ring.knots[0] + last * f64::from(i) / 100.0).length() - 5.0).abs() < 1e-12);
    }
}

#[test]
fn what_does_not_close_smoothly_is_none() {
    let open = Spline::fitted(&[v(0.0, 0.0, 0.0), v(5.0, 5.0, 0.0), v(9.0, 0.0, 0.0)], false, [None, None]).unwrap();
    assert!(Periodic::closing(&open, 1e-6).is_none());
    // A drop: closed, with a corner of 90 degrees
    let drop = Spline {
        degree: 3,
        knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        points: vec![v(0.0, 0.0, 0.0), v(10.0, 10.0, 0.0), v(-10.0, 10.0, 0.0), v(0.0, 0.0, 0.0)],
        weights: Vec::new(),
    };
    assert!(drop.is_closed() && Periodic::closing(&drop, 1e-6).is_none());
    // A corner of half a degree on a way of a hundredth of a millimetre moves nothing by a thousandth, and is one
    let mut small = drop.clone();
    small.points = vec![v(0.0, 0.0, 0.0), v(0.01, 0.0, 0.0), v(-0.01, 0.0001, 0.0), v(0.0, 0.0, 0.0)];
    assert!(Periodic::closing(&small, 1e-3).is_none());
    // Its ends 0.003 mm apart, and a limit below and above that
    let mut gap = ring(3, &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0], None).opened();
    gap.points[0] = gap.points[0] + v(0.0, 0.0, 0.003);
    assert!(Periodic::closing(&gap, 0.002).is_none());
    let near = Periodic::closing(&gap, 0.05).unwrap().opened();
    assert!(near.most_apart(&gap).unwrap() <= 0.05);
    for limit in [-1.0, f64::NAN] {
        assert!(Periodic::closing(&ring(3, &[0.0, 1.0, 2.0, 3.0, 4.0], None).opened(), limit).is_none());
    }
}

/// Weights that differ at both ends: the same curve with another factor in front of its last piece.
#[test]
fn unlike_weights_at_the_ends() {
    let round = ring(2, &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0], Some(&[1.0, 2.0, 1.0, 0.5, 1.0]));
    let mut opened = round.opened();
    // Points and weights times a line that goes from 1 to 3: that needs one degree more
    let old = opened.clone();
    let line = |t: f64| 1.0 + 0.4 * t;
    opened = opened.raised(3); // for its knots
    let knots = opened.knots.clone();
    let net: Vec<(Vec3, f64)> = (0..opened.points.len())
        .map(|i| {
            // The three arguments of a point of degree 3, one of them for the line, the others for the old curve
            let a = [knots[i + 1], knots[i + 2], knots[i + 3]];
            let mut sum = (Vec3::ZERO, 0.0);
            for k in 0..3 {
                let (x, y) = (a[(k + 1) % 3], a[(k + 2) % 3]);
                let (p, w) = polar(&old, x, y);
                sum = (sum.0 + p * (line(a[k]) / 3.0), sum.1 + w * line(a[k]) / 3.0);
            }
            sum
        })
        .collect();
    opened.points = net.iter().map(|(p, w)| *p / *w).collect();
    opened.weights = net.iter().map(|(_, w)| *w).collect();
    assert!((opened.point(2.3) - round.point(2.3)).length() < 1e-12);
    let back = Periodic::closing(&opened, 1e-9).unwrap();
    assert_eq!(back.degree, 4);
    for i in 0..100 {
        let t = f64::from(i) / 20.0;
        assert!((back.point(t) - round.point(t)).length() < 1e-9);
    }
}

/// A spline of degree 2 with two arguments: what a point between two knots is made of.
fn polar(spline: &Spline, x: f64, y: f64) -> (Vec3, f64) {
    let knots = &spline.knots;
    let middle = (x + y) / 2.0;
    let last = spline.points.len();
    let s = (2..last).find(|&s| knots[s] < knots[s + 1] && middle <= knots[s + 1]).unwrap();
    let row = |i: usize| (spline.points[i] * spline.weights[i], spline.weights[i]);
    let mix = |a: (Vec3, f64), b: (Vec3, f64), share: f64| {
        (a.0 * (1.0 - share) + b.0 * share, a.1 * (1.0 - share) + b.1 * share)
    };
    let share = |t: f64, i: usize, j: usize| (t - knots[i]) / (knots[j] - knots[i]);
    let one = mix(row(s - 2), row(s - 1), share(x, s - 1, s + 1));
    let two = mix(row(s - 1), row(s), share(x, s, s + 2));
    mix(one, two, share(y, s, s + 1))
}

#[test]
fn it_may_begin_anywhere() {
    for ring in rings() {
        let (first, period) = (ring.knots[0], ring.period());
        for share in [0.0, 0.25, 0.5, 1.0 / 7.0, 0.99, 1.0, 1.3, -0.2] {
            let begin = first + period * share;
            let turned = ring.beginning_at(begin).unwrap();
            turned.check().unwrap();
            assert!((turned.knots[0] - begin).abs() < 1e-12 && (turned.period() - period).abs() < 1e-12);
            assert!(turned.points.len() <= ring.points.len() + 1);
            for i in 0..50 {
                let t = begin + period * f64::from(i) / 50.0;
                assert!((turned.point(t) - ring.point(t)).length() < 1e-10, "degree {} at {share}", ring.degree);
            }
        }
        // At a knot nothing is added
        assert_eq!(ring.beginning_at(ring.knots[2]).unwrap().points.len(), ring.points.len());
    }
    assert!(rings()[0].beginning_at(f64::NAN).is_err());
}

#[test]
fn wrong_numbers_are_refused() {
    let good = ring(2, &[0.0, 1.0, 2.0, 3.0], None);
    let wrong: [fn(&mut Periodic); 9] = [
        |r| r.degree = 0,
        |r| r.degree = 26,
        |r| r.knots.truncate(3),
        |r| r.knots[1] = 5.0,
        |r| r.knots[1] = f64::NAN,
        |r| r.points[1] = Vec3::new(f64::INFINITY, 0.0, 0.0),
        |r| r.weights = Some(vec![1.0, 1.0]),
        |r| r.weights = Some(vec![1.0, 0.0, 1.0]),
        // Three knots in one place for the degree 2
        |r| r.knots = vec![0.0, 3.0, 3.0, 3.0],
    ];
    good.check().unwrap();
    for change in wrong {
        let mut ring = good.clone();
        change(&mut ring);
        assert!(ring.check().is_err(), "{ring:?}");
    }
}

/// A ring surface: round in both directions.
fn torus() -> PeriodicSurface {
    let (across, along) = (7, 6);
    let mut points = Vec::new();
    for i in 0..across {
        for j in 0..along {
            let (a, b) = (TAU * i as f64 / across as f64, TAU * j as f64 / along as f64);
            let r = 20.0 + 6.0 * b.cos();
            points.push(v(r * a.cos(), r * a.sin(), 6.0 * b.sin() + (i % 2) as f64));
        }
    }
    let even = |count: usize| (0..=count).map(|i| i as f64).collect::<Vec<_>>();
    PeriodicSurface {
        degree_u: 3,
        degree_v: 2,
        closed_u: true,
        closed_v: true,
        knots_u: even(across),
        knots_v: even(along),
        weights: Some((0..across * along).map(|i| 1.0 + (i % 3) as f64 * 0.5).collect()),
        points,
    }
}

#[test]
fn surfaces_closed_in_both_directions() {
    let ring = torus();
    ring.check().unwrap();
    let opened = ring.opened();
    opened.check().unwrap();
    assert!(opened.is_closed_u() && opened.is_closed_v());
    let surface = Surface::Spline(Arc::new(opened.clone()));
    for i in 0..15 {
        for j in 0..13 {
            let (u, v) = (f64::from(i) * 7.0 / 15.0, f64::from(j) * 6.0 / 13.0);
            assert!((ring.point(u, v) - surface.point(u, v)).length() < 1e-12 * 30.0);
            assert!((ring.point(u + 7.0, v - 12.0) - surface.point(u, v)).length() < 1e-10);
        }
    }
    let back = PeriodicSurface::closing(&opened, 1e-9).unwrap();
    assert_eq!((back.closed_u, back.closed_v), (true, true));
    assert_eq!((&back.knots_u, &back.knots_v), (&ring.knots_u, &ring.knots_v));
    for (p, q) in back.points.iter().zip(&ring.points) {
        assert!((*p - *q).length() < 1e-9);
    }
}

#[test]
fn surfaces_closed_in_one_direction() {
    let points: Vec<Vec3> =
        (0..8).map(|i| TAU * f64::from(i) / 8.0).map(|a| v(15.0 * a.cos(), 9.0 * a.sin(), 0.0)).collect();
    let line = Spline::through_closed(&points).unwrap();
    let tube = SplineSurface::extruded(&line, v(0.0, 3.0, 25.0));
    for (surface, swapped) in [(tube.clone(), false), (tube.swapped(), true)] {
        let ring = PeriodicSurface::closing(&surface, 1e-9).unwrap();
        assert_eq!((ring.closed_u, ring.closed_v), (!swapped, swapped));
        ring.check().unwrap();
        assert_eq!(ring.points.len(), 16);
        let again = ring.opened();
        for i in 0..=20 {
            let (a, b) = (f64::from(i) / 20.0, 0.3);
            let (first, last) = if swapped { surface.domain_v() } else { surface.domain_u() };
            let (one, two) = if swapped { surface.domain_u() } else { surface.domain_v() };
            let (t, s) = (first + (last - first) * a, one + (two - one) * b);
            let (u, w) = if swapped { (s, t) } else { (t, s) };
            let there = Surface::Spline(Arc::new(surface.clone())).point(u, w);
            assert!((again.line_at_u(u).point(w) - there).length() < 1e-9);
            assert!((ring.point(u, w) - there).length() < 1e-9);
        }
    }
    // A flat patch is closed nowhere, a tube with a crease neither
    let flat = SplineSurface::extruded(&Spline::fitted(&points[..4], false, [None, None]).unwrap(), v(0.0, 0.0, 9.0));
    assert!(PeriodicSurface::closing(&flat, 1e-6).is_none());
    let mut corners = points[..4].to_vec();
    corners.push(points[0]);
    let creased = SplineSurface::extruded(&Spline::through(&corners, None, None).unwrap(), v(0.0, 0.0, 9.0));
    assert!(creased.is_closed_u() && PeriodicSurface::closing(&creased, 1e-6).is_none());
}

/// A ball as a turned half circle: rational around, and with a pole at both ends.
#[test]
fn a_ball_goes_around_past_its_poles() {
    let half = Segment {
        curve: Curve::Circle { frame: Frame::new(Vec3::ZERO, Vec3::Y, Vec3::Z).unwrap(), radius: 5.0 },
        start: 0.0,
        end: TAU / 2.0,
    };
    let ball = SplineSurface::revolved(&half.to_spline(), &Frame::WORLD, 0.0, TAU);
    let ring = PeriodicSurface::closing(&ball, 1e-9).unwrap();
    assert!(ring.closed_u != ring.closed_v);
    ring.check().unwrap();
    let opened = Surface::Spline(Arc::new(ring.opened()));
    let Surface::Spline(spline) = &opened else { return };
    let (u, v) = (spline.domain_u(), spline.domain_v());
    for i in 0..=12 {
        for j in 0..=12 {
            let at = |(a, b): (f64, f64), i: i32| a + (b - a) * f64::from(i) / 12.0;
            assert!((opened.point(at(u, i), at(v, j)).length() - 5.0).abs() < 1e-9);
        }
    }
}
