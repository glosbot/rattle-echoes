// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines of every kind that reach the axis, and surface bodies. The expected numbers come from formulas.

use crate::outlines::*;
use crate::sound::sound;
use body::{Body, Shapes};
use feature::{Axis, Revolve, revolve};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Fault, Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

const UP: Axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };

fn turn(shapes: &mut Shapes, place: &Frame, borders: &[Border], ends: [f64; 2], solid: bool) -> Result<Body> {
    let axis = Axis { origin: place.point(UP.origin), direction: place.vector(UP.direction) };
    revolve(shapes, &Revolve { place: *place, borders, axis, start: ends[0], end: ends[1], solid })
}

fn oval(centre: Vec3, [major, minor]: [f64; 2], start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Ellipse { frame: Frame { origin: centre, ..Frame::WORLD }, major, minor }, start, end }
}

/// A spline without weights.
fn curve(degree: usize, knots: &[f64], points: &[Vec3]) -> Segment {
    let spline = Spline { degree, knots: knots.to_vec(), points: points.to_vec(), weights: Vec::new() };
    let (start, end) = (knots[0], knots[knots.len() - 1]);
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

fn faces(shapes: &Shapes, body: &Body) -> usize {
    body::topology(shapes, body).unwrap().faces.len()
}

/// Turns an outline all the way, a part and half of it, and compares with the volume of a turn by one radian.
fn check(borders: &[Border], volume: f64, count: usize) {
    let mut random = Random(41);
    for angle in [TAU, 0.8, PI, 5.5] {
        let (place, mut shapes) = (random.frame(), Shapes::default());
        let body = turn(&mut shapes, &place, borders, [0.3, 0.3 + angle], true).unwrap();
        let measure = sound(&shapes, &body);
        near(measure.volume, angle * volume, 1e-6 * angle * volume);
        if angle != PI {
            assert_eq!(faces(&shapes, &body), count + if angle == TAU { 0 } else { 2 }, "{angle}");
        }
        assert_eq!(body::pieces(&body).unwrap().len(), 1, "{angle}");
    }
}

/// Half an ellipse on the axis: a spheroid. Its volume is 4/3 π a² b.
#[test]
fn spheroids() {
    for [a, b] in [[5.0, 3.0], [9.0, 1.0]] {
        let half = [oval(v(0.0, 0.0), [a, b], -FRAC_PI_2, FRAC_PI_2), line(v(0.0, b), v(0.0, -b))];
        check(&[border(half.to_vec())], 2.0 / 3.0 * a * a * b, 1);
        // The other way round: the longer axis lies on the axis of the turn.
        let frame = Frame { origin: v(0.0, 0.0), x: Vec3::Y, y: -Vec3::X, z: Vec3::Z };
        let long = Segment { curve: Curve::Ellipse { frame, major: a, minor: b }, start: -PI, end: 0.0 };
        check(&[border(vec![long, line(v(0.0, a), v(0.0, -a))])], 2.0 / 3.0 * b * b * a, 1);
    }
}

/// The parabola x = 4 - y² over the height from -2 to 2 has the integral of x² / 2 of 256/15, and on the axis two tips.
#[test]
fn a_spline_from_the_axis_to_the_axis() {
    let bow = curve(2, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0], &[v(0.0, -2.0), v(8.0, 0.0), v(0.0, 2.0)]);
    check(&[border(vec![bow, line(v(0.0, 2.0), v(0.0, -2.0))])], 256.0 / 15.0, 1);
}

/// Arcs with their centre across the axis: a lemon, and the ring part of an apple.
#[test]
fn lemons_and_apples() {
    let (radius, beside): (f64, f64) = (5.0, 3.0);
    let half = (beside / radius).acos();
    let tip = radius * half.sin();
    // The integral of (r cos t ∓ c)² / 2 · r cos t over the arc.
    let whole = |c: f64, t: f64| {
        let (sin, cos) = t.sin_cos();
        radius * (radius * radius * (sin - sin.powi(3) / 3.0) + c * radius * (t + sin * cos) + c * c * sin)
    };
    let lemon = vec![arc(v(-beside, 0.0), radius, -half, half), line(v(0.0, tip), v(0.0, -tip))];
    check(&[border(lemon)], whole(-beside, half), 1);
    let wide = PI - half;
    let apple = vec![arc(v(beside, 0.0), radius, -wide, wide), line(v(0.0, tip), v(0.0, -tip))];
    check(&[border(apple)], whole(beside, wide), 1);
    // A barrel: the same arc, cut off before it reaches the axis.
    let barrel = [arc(v(-beside, 0.0), radius, -0.5, 0.5)];
    let (x, y) = (radius * 0.5f64.cos() - beside, radius * 0.5f64.sin());
    let rest = [line(v(x, y), v(0.0, y)), line(v(0.0, y), v(0.0, -y)), line(v(0.0, -y), v(x, -y))];
    check(&[border([&barrel[..], &rest].concat())], whole(-beside, 0.5), 3);
}

/// The inner part of a ring stays a ring, and it goes together with other bodies.
#[test]
fn a_lemon_is_a_part_of_a_ring() {
    let mut shapes = Shapes::default();
    let lemon = border(vec![arc(v(-3.0, 0.0), 5.0, -(0.6f64.acos()), 0.6f64.acos()), line(v(0.0, 4.0), v(0.0, -4.0))]);
    let body = turn(&mut shapes, &Frame::WORLD, &[lemon], [0.0, TAU], true).unwrap();
    assert!(matches!(shapes.surfaces[..], [Surface::Torus { major, minor, .. }] if major == 3.0 && minor == 5.0));
    let whole = body::measure(&shapes, &body).unwrap().volume;
    let box_ =
        feature::cuboid(&mut shapes, &Frame { origin: v(5.0, 0.0), ..Frame::WORLD }, Vec3::new(10.0, 20.0, 20.0));
    let half = body::cut(&shapes, &body, &[&box_.unwrap()]).unwrap();
    near(body::measure(&shapes, &half).unwrap().volume, whole / 2.0, 1e-6 * whole);
    assert_eq!(faces(&shapes, &half), 2);
}

/// Curves that only touch the axis on their way: Pappus gives the volume.
#[test]
fn touching_the_axis_in_a_point() {
    // A circle has both halves on one ring.
    check(&[circle(v(3.0, 1.0), 3.0)], 27.0 * PI, 1);
    check(&[border(vec![arc(v(3.0, 1.0), 3.0, 1.0, 1.0 + TAU)])], 27.0 * PI, 1);
    check(&[border(vec![oval(v(4.0, 1.0), [4.0, 2.0], 0.5, 0.5 + TAU)])], 32.0 * PI, 1);
    // x = y² with a wall behind it: from the axis in one point, both ways. The integral of (4² - y⁴) / 2 from -2 to 2.
    let bow = curve(2, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0], &[v(4.0, 2.0), v(-4.0, 0.0), v(4.0, -2.0)]);
    let wall = line(v(4.0, -2.0), v(4.0, 2.0));
    let dish = border(vec![bow, wall]);
    let volume = 32.0 - 32.0 / 5.0;
    let mut shapes = Shapes::default();
    let body = turn(&mut shapes, &Frame::WORLD, &[dish], [0.0, TAU], true).unwrap();
    near(sound(&shapes, &body).volume, TAU * volume, 1e-6 * TAU * volume);
    assert_eq!(faces(&shapes, &body), 3);
}

/// Splines that are simpler than they look leave the simple surfaces.
#[test]
fn straight_splines_leave_round_surfaces() {
    let mut shapes = Shapes::default();
    let way = curve(1, &[0.0, 0.0, 1.0, 2.0, 2.0], &[v(5.0, 0.0), v(5.0, 4.0), v(2.0, 7.0)]);
    let slab = border(vec![way, line(v(2.0, 7.0), v(2.0, 0.0)), line(v(2.0, 0.0), v(5.0, 0.0))]);
    let body = turn(&mut shapes, &Frame::WORLD, &[slab], [0.0, TAU], true).unwrap();
    assert!(!shapes.surfaces.iter().any(|surface| matches!(surface, Surface::Spline(_))));
    // A tube 4 mm high, and a cone's stump from 5 to 2 on 3 mm without its core.
    let volume = PI * (21.0 * 4.0 + 3.0 / 3.0 * (25.0 + 10.0 + 4.0) - 4.0 * 3.0);
    near(sound(&shapes, &body).volume, volume, 1e-6 * volume);
    assert_eq!(faces(&shapes, &body), 4);
    let round = border(vec![oval(v(0.0, 0.0), [4.0, 4.0], -FRAC_PI_2, FRAC_PI_2), line(v(0.0, 4.0), v(0.0, -4.0))]);
    turn(&mut shapes, &Frame::WORLD, &[round], [0.0, TAU], true).unwrap();
    assert!(matches!(shapes.surfaces[shapes.surfaces.len() - 1], Surface::Sphere { .. }));
}

/// Open and closed outlines as surface bodies: Pappus gives the area.
#[test]
fn surface_bodies() {
    let mut random = Random(42);
    let bow = curve(2, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0], &[v(0.0, -2.0), v(8.0, 0.0), v(0.0, 2.0)]);
    // The length of x = 4 - y² times its distance from the axis, by Simpson's rule in 2000 steps.
    let of_bow = (0..=2000).map(|i| {
        let y = -2.0 + 4.0 * i as f64 / 2000.0;
        let weight = if i == 0 || i == 2000 { 1.0 } else { 2.0 + 2.0 * (i % 2) as f64 };
        weight * (4.0 - y * y) * (1.0 + 4.0 * y * y).sqrt() * 4.0 / 6000.0
    });
    let cases: Vec<(Vec<Border>, f64, usize)> = vec![
        (vec![border(vec![line(v(3.0, 0.0), v(3.0, 5.0))])], 15.0, 1),
        (vec![border(vec![line(v(0.0, 0.0), v(3.0, 0.0)), line(v(3.0, 0.0), v(3.0, 5.0))])], 19.5, 2),
        (vec![border(vec![arc(v(0.0, 0.0), 4.0, 0.0, FRAC_PI_2)])], 16.0, 1),
        (vec![border(vec![arc(v(0.0, 0.0), 4.0, -FRAC_PI_2, FRAC_PI_2)])], 32.0, 1),
        (vec![circle(v(9.0, 0.0), 2.0)], 36.0 * PI, 1),
        (vec![border(vec![bow])], of_bow.sum(), 1),
        (vec![rectangle(v(2.0, 0.0), v(3.0, 1.0)), border(vec![line(v(7.0, 0.0), v(9.0, 0.0))])], 26.0, 5),
    ];
    for (i, (borders, area, count)) in cases.iter().enumerate() {
        for angle in [TAU, 1.0, PI] {
            let (place, mut shapes) = (random.frame(), Shapes::default());
            let body = turn(&mut shapes, &place, borders, [-0.4, angle - 0.4], false).unwrap();
            assert!(!body.solid);
            let measure = sound(&shapes, &body);
            near(measure.area, angle * area, 1e-6 * angle * area);
            assert_eq!(faces(&shapes, &body), *count, "case {i} {angle}");
        }
    }
}

/// The faces of a surface body look to the right of the way along the outline.
#[test]
fn sheets_look_to_the_right() {
    let mut shapes = Shapes::default();
    let upwards = [border(vec![line(v(3.0, 0.0), v(3.0, 5.0))])];
    for (borders, side) in [(&upwards[0], 1.0), (&reversed(&upwards[0]), -1.0)] {
        for direction in [Vec3::Y, -Vec3::Y] {
            let axis = Axis { origin: Vec3::ZERO, direction };
            let step =
                Revolve { place: Frame::WORLD, borders: &[borders.clone()], axis, start: 0.0, end: 1.0, solid: false };
            let body = revolve(&mut shapes, &step).unwrap();
            let [a, b, c] = body.mesh.triangles[0].map(|i| body.mesh.points[i as usize]);
            assert!((b - a).cross(c - a).dot(Vec3::new(a.x, 0.0, a.z)) * side > 0.0);
        }
    }
}

#[test]
fn what_leaves_no_surface_is_refused() {
    let mut shapes = Shapes::default();
    let mut try_with = |pieces: Vec<Segment>| {
        turn(&mut shapes, &Frame::WORLD, &[border(pieces)], [0.0, 1.0], false).map(|_| ()).unwrap_err()
    };
    for error in [
        try_with(vec![line(v(0.0, 0.0), v(0.0, 5.0))]),
        try_with(vec![line(v(-1.0, 0.0), v(2.0, 5.0))]),
        try_with(vec![]),
        try_with(vec![line(v(1.0, 0.0), v(2.0, 5.0)), line(v(4.0, 5.0), v(4.0, 6.0))]),
    ] {
        assert_eq!(error.fault, Fault::Refused, "{error}");
    }
}
