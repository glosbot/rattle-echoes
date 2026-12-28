// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Patches in borders of any kind, against the formulas of thin plates.

use geom::patches::{Filled, Inside, Limits, Neighbour, Side, Smooth, bezier, filled, four_sided, near_points, whole};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Fault, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn line(a: Vec3, b: Vec3) -> Segment {
    Segment { curve: Curve::Line { origin: a, direction: (b - a).unit().unwrap() }, start: 0.0, end: (b - a).length() }
}

fn circle(radius: f64, z: f64) -> Segment {
    let frame = Frame { origin: v(0.0, 0.0, z), ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU }
}

fn polygon(points: &[Vec3]) -> Vec<Side> {
    (0..points.len()).map(|i| Side::free(line(points[i], points[(i + 1) % points.len()]))).collect()
}

fn corners(count: usize, radius: f64, height: impl Fn(f64, f64) -> f64) -> Vec<Vec3> {
    let corner = |i: usize| (TAU * i as f64 / count as f64).sin_cos();
    (0..count).map(corner).map(|(s, c)| v(radius * c, radius * s, height(radius * c, radius * s))).collect()
}

/// The largest difference of a patch from a height, inside of a circle.
fn off(patch: &Filled, radius: f64, height: impl Fn(f64, f64) -> f64) -> f64 {
    let mut most = 0.0f64;
    for i in 0..=8 {
        for j in 0..24 {
            let (r, a) = (radius * f64::from(i) / 8.0, TAU * f64::from(j) / 24.0);
            let p = v(r * a.cos(), r * a.sin(), height(r * a.cos(), r * a.sin()));
            most = most.max(patch.surface.nearest(p).distance.abs());
        }
    }
    most
}

#[test]
fn flat_borders_give_planes() {
    for count in [3, 5, 8] {
        let tilted = |x: f64, y: f64| 0.3 * x - 0.8 * y + 2.0;
        let patch = filled(&polygon(&corners(count, 10.0, tilted)), &Inside::default(), None, &Limits::USUAL).unwrap();
        assert!(patch.gap < 1e-9, "{}", patch.gap);
        assert!(off(&patch, 4.0, tilted) < 1e-9);
    }
}

/// A closed curve at a height over a circle, as a spline within about 1e-9 mm.
fn over_circle(radius: f64, height: impl Fn(f64) -> f64) -> Segment {
    let points: Vec<Vec3> = (0..360)
        .map(|k| TAU * f64::from(k) / 360.0)
        .map(|a| v(radius * a.cos(), radius * a.sin(), height(a)))
        .collect();
    whole(Spline::through_closed(&points).unwrap())
}

#[test]
fn a_free_plate_over_a_circle() {
    // The plate with w = cos 2a at the border and no moment there. With w = (a r² + b r⁴) cos 2a the moment w_rr has to
    // vanish at r = 1: 2a + 12b = 0 and a + b = 1.
    let border = Side::free(over_circle(10.0, |a| (2.0 * a).cos()));
    let patch = filled(&[border], &Inside::default(), None, &Limits { gap: 1e-6, ..Limits::USUAL }).unwrap();
    let height = |x: f64, y: f64| {
        let (r, a) = (x.hypot(y) / 10.0, y.atan2(x));
        (1.2 * r * r - 0.2 * r.powi(4)) * (2.0 * a).cos()
    };
    let off = off(&patch, 10.0, height);
    assert!(off < 1e-5, "{off}");
}

#[test]
fn a_patch_that_leaves_its_neighbour_smoothly() {
    // The border and the slope of a paraboloid: a plate held there is that paraboloid, z = r² / 40
    let bowl = |smooth: Smooth| {
        // A neighbour that has the same height, slope and curvature: the bowl itself as a Bezier patch, z = (x² + y²) / 40
        let mut points = Vec::new();
        for i in 0..3 {
            for j in 0..3 {
                let (x, y) = (-20.0 + 20.0 * i as f64, -20.0 + 20.0 * j as f64);
                let square = |k: usize| [400.0, -400.0, 400.0][k];
                points.push(v(x, y, (square(i) + square(j)) / 40.0));
            }
        }
        Side::beside(circle(10.0, 2.5), Surface::Spline(Arc::new(bezier(&points, 3, &[]).unwrap())), smooth)
    };
    for smooth in [Smooth::Tangent, Smooth::Curved] {
        let patch = filled(&[bowl(smooth)], &Inside::default(), None, &Limits::USUAL).unwrap();
        let off = off(&patch, 10.0, |x, y| (x * x + y * y) / 40.0);
        assert!(off < 1e-5 && patch.gap < 1e-6 && patch.angle < 1e-6, "{smooth:?} {off} {} {}", patch.gap, patch.angle);
        assert!(patch.bend < 1e-5, "{}", patch.bend);
    }
}

#[test]
fn a_patch_in_a_ball() {
    // A round opening in a ball
    let ball = Surface::Sphere { frame: Frame::WORLD, radius: 20.0 };
    let height = 300f64.sqrt();
    // A plate that has the height 0 and the slope s at r = R is s (r² - R²) / 2R
    let slope = -10.0 / height;
    let side = Side::beside(circle(10.0, height), ball.clone(), Smooth::Tangent);
    let patch = filled(&[side], &Inside::default(), None, &Limits::USUAL).unwrap();
    let off = off(&patch, 10.0, |x, y| height + slope * (x * x + y * y - 100.0) / 20.0);
    assert!(off < 1e-5, "{off}");
    let side = Side::beside(circle(10.0, height), ball.clone(), Smooth::Curved);
    let patch = filled(&[side], &Inside::default(), None, &Limits::USUAL).unwrap();
    assert!(patch.angle < 1e-6 && patch.bend < 1e-5, "{} {}", patch.angle, patch.bend);
    let top = patch.surface.nearest(v(0.0, 0.0, 20.0)).distance.abs();
    assert!(top < 0.05, "with the curvature it comes near the ball: {top}");
}

#[test]
fn the_lid_of_a_tube() {
    let tube = Surface::Cylinder { frame: Frame::WORLD, radius: 10.0 };
    let mut side = Side::beside(circle(10.0, 0.0), tube, Smooth::Tangent);
    let error = filled(&[side.clone()], &Inside::default(), None, &Limits::USUAL).unwrap_err();
    assert!(error.fault == Fault::Refused && error.text.contains("towards"), "{}", error.text);
    if let Some(Neighbour { towards, .. }) = &mut side.beside {
        *towards = Some(Vec3::Z);
    }
    let patch = filled(&[side], &Inside::default(), None, &Limits::USUAL).unwrap();
    assert!(patch.gap < 1e-5 && patch.angle < 1e-3, "{} {}", patch.gap, patch.angle);
    // x = (3r - r³) / 2 and z = π/4 (1 - r²), in parts of the radius
    for k in 0..=10 {
        let r = f64::from(k) / 10.0;
        let p = v(5.0 * (3.0 * r - r * r * r), 0.0, 2.5 * std::f64::consts::PI * (1.0 - r * r));
        let away = patch.surface.nearest(p).distance.abs();
        assert!(away < 1e-4, "{r} {away}");
    }
}

#[test]
fn through_points_and_curves_inside() {
    let border = polygon(&corners(5, 10.0, |_, _| 0.0));
    let inside = Inside { points: vec![v(0.0, 0.0, 3.0), v(3.0, 1.0, 1.0)], curves: Vec::new() };
    let patch = filled(&border, &inside, None, &Limits::USUAL).unwrap();
    for &p in &inside.points {
        assert!(patch.surface.nearest(p).distance.abs() < 1e-5);
    }
    let inside = Inside { points: Vec::new(), curves: vec![line(v(-4.0, 0.0, 2.0), v(4.0, 1.0, 2.0))] };
    let patch = filled(&border, &inside, None, &Limits { gap: 1e-4, ..Limits::USUAL }).unwrap();
    for k in 0..=20 {
        let p = v(-4.0, 0.0, 2.0) + v(8.0, 1.0, 0.0) * (f64::from(k) / 20.0);
        assert!(patch.surface.nearest(p).distance.abs() < 1e-3);
    }
    let inside = Inside { points: vec![v(30.0, 0.0, 0.0)], curves: Vec::new() };
    assert!(filled(&border, &inside, None, &Limits::USUAL).unwrap_err().text.contains("outside"));
}

#[test]
fn a_patch_on_a_cylinder() {
    // Four borders on a cylinder that covers 200 degrees: seen from any plane they cross or turn back
    let tube = Surface::Cylinder { frame: Frame::WORLD, radius: 10.0 };
    let half = 100f64.to_radians();
    let ring = |z: f64| {
        let frame = Frame { origin: v(0.0, 0.0, z), ..Frame::WORLD };
        Segment { curve: Curve::Circle { frame, radius: 10.0 }, start: -half, end: half }
    };
    let wall = |a: f64| line(tube.point(a, 0.0), tube.point(a, 15.0));
    let sides = [ring(0.0), wall(half), ring(15.0), wall(-half)].map(Side::free);
    let patch = filled(&sides, &Inside::default(), Some(&tube), &Limits::USUAL).unwrap();
    for (a, z) in [(0.0, 7.0), (1.5, 2.0), (-1.2, 14.0)] {
        assert!(patch.surface.nearest(tube.point(a, z)).distance.abs() < 1e-5);
    }
}

#[test]
fn what_a_patch_refuses() {
    let says = |sides: &[Side], limits: &Limits, word: &str| {
        let error = filled(sides, &Inside::default(), None, limits).unwrap_err();
        assert!(error.fault == Fault::Refused && error.text.contains(word), "{}", error.text);
    };
    let square = corners(4, 10.0, |_, _| 0.0);
    says(&[], &Limits::USUAL, "without");
    says(&polygon(&square)[..3], &Limits::USUAL, "open");
    says(&polygon(&square)[..1], &Limits::USUAL, "open");
    says(&polygon(&[square[0], square[2], square[1], square[3]]), &Limits::USUAL, "no area");
    let beside = Surface::Plane { frame: Frame { origin: v(0.0, 0.0, 1.0), ..Frame::WORLD } };
    says(&[Side::beside(circle(10.0, 0.0), beside, Smooth::Tangent)], &Limits::USUAL, "beside the surface");
    says(&polygon(&square), &Limits { gap: 0.0, ..Limits::USUAL }, "largest distance");
    // Two planes that both hold the corner, but not each other's border
    let up = |normal: Vec3, at: Vec3| Surface::Plane { frame: Frame::around(at, normal).unwrap() };
    let sides: Vec<Side> = (0..4)
        .map(|i| {
            let (a, b) = (square[i], square[(i + 1) % 4]);
            Side::beside(line(a, b), up((b - a).unit().unwrap().cross(Vec3::Z) + Vec3::Z * 3.0, a), Smooth::Tangent)
        })
        .collect();
    says(&sides, &Limits::USUAL, "fit together");
}

#[test]
fn four_sides_with_neighbours() {
    // The borders of z = x²y² / 50 with the surface itself as neighbour. A plate that holds all heights and slopes has
    // them back; the inside differs, because this height is no plate.
    let mut points = Vec::new();
    let square = [0.0, 0.0, 100.0];
    for i in 0..3 {
        for j in 0..3 {
            points.push(v(5.0 * i as f64, 5.0 * j as f64, square[i] * square[j] / 1000.0));
        }
    }
    let own = Surface::Spline(Arc::new(bezier(&points, 3, &[]).unwrap()));
    let u = |t: f64| own.line_at_u(t, (0.0, 1.0));
    let w = |t: f64| own.line_at_v(t, (0.0, 1.0)).unwrap();
    for smooth in [Smooth::Tangent, Smooth::Curved] {
        let sides = [w(0.0), u(1.0), w(1.0), u(0.0)].map(|curve| Side::beside(curve, own.clone(), smooth));
        let patch = four_sided(&sides, &Limits::USUAL).unwrap();
        let limits = Limits::USUAL;
        assert!(
            patch.gap < 1e-12 && patch.angle < limits.angle && patch.bend < limits.bend,
            "{:?}",
            (patch.gap, patch.angle, patch.bend)
        );
        for k in 0..=10 {
            let t = f64::from(k) / 10.0;
            assert!((patch.surface.point(t, 0.0) - own.point(t, 0.0)).length() < 1e-13);
            assert!((patch.surface.point(1.0, t) - own.point(1.0, t)).length() < 1e-13);
        }
        assert!((patch.surface.point(0.5, 0.5) - own.point(0.5, 0.5)).length() < 0.4);
    }
    // Arcs: a piece of a ball between four of its circles, with curvature
    let ball = Surface::Sphere { frame: Frame::WORLD, radius: 10.0 };
    let sides = [
        ball.line_at_v(-0.5, (0.0, 1.0)).unwrap(),
        ball.line_at_u(1.0, (-0.5, 0.5)),
        ball.line_at_v(0.5, (0.0, 1.0)).unwrap(),
        ball.line_at_u(0.0, (-0.5, 0.5)),
    ];
    let patch =
        four_sided(&sides.map(|curve| Side::beside(curve, ball.clone(), Smooth::Curved)), &Limits::USUAL).unwrap();
    assert!(!patch.surface.weights.is_empty() && patch.gap < 1e-12, "{}", patch.gap);
    let middle = ball.nearest(patch.surface.point(0.5, 0.5)).distance;
    assert!(middle.abs() < 0.01 && patch.angle < 1e-4 && patch.bend < 1e-3, "{middle} {} {}", patch.angle, patch.bend);
}

#[test]
fn points_without_an_order() {
    let place =
        |k: i32| ((0.5 + f64::from(k) * 0.754877666) % 1.0 * 60.0, (0.5 + f64::from(k) * 0.569840291) % 1.0 * 40.0);
    let height = |x: f64, y: f64| 4.0 * (x / 15.0).sin() * (y / 13.0).cos();
    let points: Vec<Vec3> = (0..600).map(place).map(|(x, y)| v(x, y, height(x, y))).collect();
    for within in [0.1, 1e-3] {
        let laid = near_points(&points, None, within).unwrap();
        assert!(laid.gap <= within);
        for &p in &points {
            assert!(laid.surface.nearest(p).distance.abs() <= within);
        }
        // Between the points it is about as near
        for k in 601..700 {
            let (x, y) = place(k);
            assert!(laid.surface.nearest(v(x, y, height(x, y))).distance.abs() < 5.0 * within, "{k}");
        }
    }
    // Points of a plane give the plane
    let flat: Vec<Vec3> = (0..50).map(place).map(|(x, y)| v(x, 0.2 * x - 0.4 * y, y)).collect();
    let laid = near_points(&flat, None, 1e-6).unwrap();
    for &p in &flat {
        assert!(laid.surface.nearest(p).distance.abs() < 1e-9);
    }
    // Half a tube needs a tube as its base
    let tube = Surface::Cylinder { frame: Frame::WORLD, radius: 10.0 };
    let bent: Vec<Vec3> = (0..500)
        .map(place)
        .map(|(x, y)| {
            let (sin, cos) = (x / 60.0 * 4.0).sin_cos();
            v((10.0 + 0.1 * (y / 9.0).sin()) * cos, (10.0 + 0.1 * (y / 9.0).sin()) * sin, y)
        })
        .collect();
    let laid = near_points(&bent, Some(&tube), 1e-3).unwrap();
    assert!(laid.gap <= 1e-3);
    assert!(near_points(&bent, None, 1e-3).is_err());
    // Two points above each other, too few, on a line
    let mut double = points.clone();
    double.push(points[0] + v(0.0, 0.0, 1.0));
    let error = near_points(&double, Some(&Surface::Plane { frame: Frame::WORLD }), 0.1).unwrap_err();
    assert!(error.fault == Fault::Refused && error.text.contains("above each other"), "{}", error.text);
    assert!(near_points(&points[..3], None, 0.1).is_err());
    let straight: Vec<Vec3> = (0..9).map(|k| v(1.0, 2.0, 3.0) * f64::from(k)).collect();
    assert!(near_points(&straight, None, 0.1).is_err());
}
