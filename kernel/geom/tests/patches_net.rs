// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surfaces through nets of curves, against formulas.

use geom::patches::{through_net, whole};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Fault, Vec3};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn cubic(x: f64, y: f64) -> f64 {
    0.01 * x * x * x - 0.2 * x * y + 0.003 * y * y * x + 0.05 * y * y
}

/// The curve through four points at even parameters is the cubic itself.
fn exact(place: impl Fn(f64) -> Vec3) -> Segment {
    // The Bezier points of the cubic through its values at 0, 1/3, 2/3 and 1
    let p = [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0].map(place);
    let one = (p[0] * -5.0 + p[1] * 18.0 - p[2] * 9.0 + p[3] * 2.0) / 6.0;
    let two = (p[0] * 2.0 - p[1] * 9.0 + p[2] * 18.0 - p[3] * 5.0) / 6.0;
    let points = vec![p[0], one, two, p[3]];
    whole(Spline { degree: 3, knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], points, weights: Vec::new() })
}

fn along_x(y: f64) -> Segment {
    exact(|t| v(12.0 * t, y, cubic(12.0 * t, y)))
}

fn along_y(x: f64) -> Segment {
    exact(|t| v(x, 10.0 * t, cubic(x, 10.0 * t)))
}

#[test]
fn a_net_of_a_cubic_gives_the_cubic() {
    // Four or more curves each way, in any order and direction
    let us = [along_x(0.0), along_x(7.0).reversed(), along_x(10.0), along_x(3.0)];
    let vs = [along_y(5.0), along_y(0.0), along_y(12.0).reversed(), along_y(8.0), along_y(2.0)];
    let laid = through_net(&us, &vs, 1e-6).unwrap();
    assert!(laid.gap < 1e-9, "{}", laid.gap);
    for i in 0..=10 {
        for j in 0..=10 {
            let (x, y) = (1.2 * f64::from(i), f64::from(j));
            let p = laid.surface.point(x / 12.0, y / 10.0);
            assert!((p - v(x, y, cubic(x, y))).length() < 1e-8, "{p:?}");
        }
    }
}

#[test]
fn two_curves_each_way_are_a_coons_patch() {
    let laid = through_net(&[along_x(0.0), along_x(10.0)], &[along_y(0.0), along_y(12.0)], 1e-6).unwrap();
    let patch =
        geom::patches::coons(&[along_x(0.0), along_y(12.0), along_x(10.0), along_y(0.0)], geom::patches::Blend::Even)
            .unwrap();
    for i in 0..=10 {
        for j in 0..=10 {
            let (a, b) = (f64::from(i) / 10.0, f64::from(j) / 10.0);
            assert!((laid.surface.point(a, b) - patch.point(a, b)).length() < 1e-9);
        }
    }
}

#[test]
fn nets_that_jut_out_and_run_unevenly() {
    // The curves along y meet those along x at shifting shares, and reach beyond them
    let place = |x: f64, y: f64| v(x + 0.05 * y, y, cubic(x + 0.05 * y, y));
    let slanted = |x: f64| {
        let points: Vec<Vec3> = (0..=60).map(|k| place(x, -1.0 + 12.0 * f64::from(k) / 60.0)).collect();
        whole(Spline::through(&points, None, None).unwrap())
    };
    let us = [along_x(0.0), along_x(3.0), along_x(7.0), along_x(10.0)];
    let vs = [slanted(1.0), slanted(4.0), slanted(7.5), slanted(11.0)];
    let laid = through_net(&us, &vs, 1e-3).unwrap();
    assert!(laid.gap <= 1e-3, "{}", laid.gap);
    for (x, y) in [(1.5, 0.0), (8.0, 3.0), (11.2, 10.0), (4.35, 7.0)] {
        assert!(laid.surface.nearest(v(x, y, cubic(x, y))).distance.abs() < 1.01e-3);
    }
    let foot = laid.surface.nearest(v(0.0, 0.0, 0.0));
    assert!((foot.distance.abs() - 1.0).abs() < 0.1, "it ends at the outermost curve: {}", foot.distance);
}

#[test]
fn a_closed_net() {
    // Circles of a ring, and four of its arcs
    let ring = Surface::Torus { frame: Frame::WORLD, major: 20.0, minor: 6.0 };
    let turn = std::f64::consts::TAU;
    let us: Vec<Segment> = [0.0, 0.5, 1.0, 1.5, 2.0].map(|w| ring.line_at_v(w, (0.0, turn)).unwrap()).to_vec();
    let vs: Vec<Segment> = (0..8).map(|k| ring.line_at_u(turn * f64::from(k) / 8.0, (0.0, 2.0))).collect();
    let laid = through_net(&us, &vs, 1e-4).unwrap();
    assert!(laid.surface.is_closed_u() && laid.gap <= 1e-4, "{}", laid.gap);
    let (a, b) = (laid.surface.derivatives(0.0, 0.3), laid.surface.derivatives(1.0, 0.3));
    assert!((a.u - b.u).length() < 1e-6 && (a.uu - b.uu).length() < 1e-3, "{a:?} {b:?}");
    for i in 0..40 {
        let p = laid.surface.point(f64::from(i) / 40.0, 0.37);
        // Eight arcs around leave a part of (2π/8)⁴ / 384 between them
        assert!(ring.nearest(p).distance.abs() < 0.03, "{}", ring.nearest(p).distance);
    }
    // Closed both ways
    let us: Vec<Segment> = (0..6).map(|k| ring.line_at_v(turn * f64::from(k) / 6.0, (0.0, turn)).unwrap()).collect();
    let vs: Vec<Segment> = (0..6).map(|k| ring.line_at_u(turn * f64::from(k) / 6.0, (0.0, turn))).collect();
    let laid = through_net(&us, &vs, 1e-4).unwrap();
    assert!(laid.surface.is_closed_u() && laid.surface.is_closed_v());
}

#[test]
fn nets_with_weights() {
    let ball = Surface::Sphere { frame: Frame::WORLD, radius: 10.0 };
    let us = [-0.4, 0.0, 0.4].map(|w| ball.line_at_v(w, (0.0, 1.2)).unwrap());
    let vs = [0.0, 0.3, 0.8, 1.2].map(|u| ball.line_at_u(u, (-0.4, 0.4)));
    let laid = through_net(&us, &vs, 1e-5).unwrap();
    assert!(laid.gap <= 1e-5 && laid.surface.weights.is_empty());
    assert!(ball.nearest(laid.surface.point(0.5, 0.25)).distance.abs() < 0.01);
}

#[test]
fn nets_that_are_refused() {
    let says = |us: &[Segment], vs: &[Segment], word: &str| {
        let error = through_net(us, vs, 1e-3).unwrap_err();
        assert!(error.fault == Fault::Refused && error.text.contains(word), "{}", error.text);
    };
    let (us, vs) = ([along_x(0.0), along_x(10.0)], [along_y(0.0), along_y(12.0)]);
    says(&us[..1], &vs, "two curves");
    let away = Segment { curve: Curve::Line { origin: v(0.0, 5.0, 40.0), direction: Vec3::X }, start: 0.0, end: 12.0 };
    says(&[us[0].clone(), away], &vs, "miss each other");
    // Lines that change places on the way
    let line = |a: Vec3, b: Vec3| exact(move |t| a + (b - a) * t);
    let across = [(0., 10.), (10., 0.), (12., 12.)].map(|(a, b)| line(v(a, 0., 0.), v(b, 10., 0.)));
    let rows = [line(v(0., 1., 0.), v(12., 1., 0.)), line(v(0., 9., 0.), v(12., 9., 0.))];
    let error = through_net(&rows, &across, 1e-3).unwrap_err();
    assert!(error.text.contains("order"), "{}", error.text);
}
