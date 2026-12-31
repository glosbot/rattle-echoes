// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The smallest ball and cylinder around bodies, against formulas.

use super::measure_smallest::{alone, askew, bar, block, surface_points, v};
use body::measure::{LeastRound, Proof, Reach, smallest_ball, smallest_cylinder};
use body::{Body, Shapes};
use feature::{Axis, End, cone, pyramid, sphere, torus};
use geom::Frame;
use num::{Error, Fault, Matrix, Vec3};
use std::f64::consts::{PI, SQRT_2};

/// The radius of the smallest ball, checked to hold the exact bodies.
fn ball(shapes: &Shapes, placed: &[(&Body, Matrix)]) -> (Vec3, f64) {
    let found = Reach::placed(shapes, placed).unwrap().smallest_ball().unwrap();
    assert!(found.radius - found.least <= 1e-6 && found.least <= found.radius, "{found:?}");
    for p in surface_points(shapes, placed) {
        assert!((p - found.centre).length() <= found.radius + 1e-8 * found.radius + 1e-9, "{p:?} {found:?}");
    }
    (found.centre, found.radius)
}

/// Radius, height and volume of the smallest cylinder, checked to hold the exact bodies.
fn rod(shapes: &Shapes, placed: &[(&Body, Matrix)], least: LeastRound) -> (f64, f64, f64, Proof, Vec3) {
    let found = Reach::placed(shapes, placed).unwrap().smallest_cylinder(least).unwrap();
    let axis = found.frame.z;
    for p in surface_points(shapes, placed) {
        let from = p - found.frame.origin;
        let (along, across) = (from.dot(axis), (from - axis * from.dot(axis)).length());
        assert!(along.abs() <= found.height / 2.0 + 1e-7 * found.height + 1e-9, "{p:?} {found:?}");
        assert!(across <= found.radius * (1.0 + 1e-7) + 1e-9, "{p:?} {found:?}");
    }
    assert!((found.volume - PI * found.radius * found.radius * found.height).abs() <= 1e-9 * found.volume);
    (found.radius, found.height, found.volume, found.proof, axis)
}

fn close(a: f64, b: f64, tolerance: f64) {
    assert!((a - b).abs() <= tolerance, "{a} instead of {b}");
}

#[test]
fn a_box_and_its_ball() {
    for size in [v(30.0, 20.0, 5.0), v(100.0, 0.01, 0.01), v(0.02, 0.01, 0.005)] {
        for shift in [v(1.0, 2.0, 3.0), v(1e5, -1e5, 1e5)] {
            let mut shapes = Shapes::default();
            let body = block(&mut shapes, Vec3::ZERO, size);
            let (centre, radius) = ball(&shapes, &[(&body, askew(shift))]);
            close(radius, size.length() / 2.0, 1e-9 * size.x + 1e-9);
            assert!((centre - shift).length() < 1e-6, "{centre:?}");
        }
    }
}

#[test]
fn regular_solids_and_their_balls() {
    // The circumscribed ball of the regular tetrahedron of edge a is a sqrt(3/8), of the octahedron a / sqrt 2.
    let a = 10.0;
    let mut shapes = Shapes::default();
    let tetra = pyramid(&mut shapes, &Frame::WORLD, 3, [a / 3.0f64.sqrt(), 0.0], a * (2.0f64 / 3.0).sqrt()).unwrap();
    close(ball(&shapes, &[(&tetra, askew(Vec3::ZERO))]).1, a * (3.0f64 / 8.0).sqrt(), 1e-8);
    let half = a / SQRT_2;
    let top = pyramid(&mut shapes, &Frame::WORLD, 4, [half, 0.0], half).unwrap();
    let down = Frame { x: Vec3::X, y: -Vec3::Y, z: -Vec3::Z, ..Frame::WORLD };
    let bottom = pyramid(&mut shapes, &down, 4, [half, 0.0], half).unwrap();
    close(ball(&shapes, &[(&top, Matrix::IDENTITY), (&bottom, Matrix::IDENTITY)]).1, half, 1e-8);
}

#[test]
fn round_bodies_and_their_balls() {
    let mut shapes = Shapes::default();
    let one = sphere(&mut shapes, v(1.0, 2.0, 3.0), 7.0).unwrap();
    let (centre, radius) = ball(&shapes, &alone(&[&one]));
    close(radius, 7.0, 1e-9);
    assert!((centre - v(1.0, 2.0, 3.0)).length() < 1e-6);
    let (r, h) = (4.0, 30.0);
    let cylinder = bar(&mut shapes, r, h);
    close(ball(&shapes, &[(&cylinder, askew(v(2.0, 0.0, 0.0)))]).1, (r * r + h * h / 4.0).sqrt(), 1e-7);
    let ring = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 20.0, 3.0).unwrap();
    close(ball(&shapes, &[(&ring, askew(Vec3::ZERO))]).1, 23.0, 1e-7);
    // A cone taller than its radius: the ball through its tip and the rim of its base.
    let (r, h) = (6.0, 10.0);
    let end = |z: f64, radius: f64| End { centre: v(0.0, 0.0, z), radius };
    let tip = cone(&mut shapes, end(0.0, r), end(h, 0.0)).unwrap();
    close(ball(&shapes, &[(&tip, askew(Vec3::ZERO))]).1, (h * h + r * r) / (2.0 * h), 1e-7);
    // A flat one: the ball of its base.
    let low = cone(&mut shapes, end(0.0, 10.0), end(2.0, 0.0)).unwrap();
    close(ball(&shapes, &alone(&[&low])).1, 10.0, 1e-7);
}

#[test]
fn two_balls_far_apart() {
    let mut shapes = Shapes::default();
    let a = sphere(&mut shapes, v(0.0, 0.0, 0.0), 3.0).unwrap();
    let b = sphere(&mut shapes, v(30.0, 40.0, 0.0), 5.0).unwrap();
    let (centre, radius) = ball(&shapes, &alone(&[&a, &b]));
    close(radius, (50.0 + 3.0 + 5.0) / 2.0, 1e-7);
    assert!((centre - v(0.6, 0.8, 0.0) * 26.0).length() < 1e-2, "{centre:?}");
}

#[test]
fn round_bodies_and_their_cylinders() {
    let mut shapes = Shapes::default();
    let (r, h) = (4.0, 30.0);
    let cylinder = bar(&mut shapes, r, h);
    let place = askew(v(3.0, 5.0, -2.0));
    for least in [LeastRound::Volume, LeastRound::Radius] {
        let (radius, height, _, _, axis) = rod(&shapes, &[(&cylinder, place)], least);
        close(radius, r, 1e-6);
        close(height, h, 1e-6);
        assert!(axis.cross(place.z).length() < 1e-6);
    }
    let ball = sphere(&mut shapes, Vec3::ZERO, 7.0).unwrap();
    close(rod(&shapes, &alone(&[&ball]), LeastRound::Volume).2, 2.0 * PI * 343.0, 1e-6);
    let ring = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 20.0, 3.0).unwrap();
    let (radius, height, ..) = rod(&shapes, &[(&ring, askew(Vec3::ZERO))], LeastRound::Volume);
    close(radius, 23.0, 1e-5);
    close(height, 6.0, 1e-4);
    // Capsule: a cylinder and two balls.
    let ends =
        [sphere(&mut shapes, v(0.0, 0.0, 15.0), 4.0).unwrap(), sphere(&mut shapes, v(0.0, 0.0, -15.0), 4.0).unwrap()];
    let placed: Vec<(&Body, Matrix)> = [&cylinder, &ends[0], &ends[1]].map(|b| (b, place)).into();
    let (radius, height, ..) = rod(&shapes, &placed, LeastRound::Radius);
    close(radius, 4.0, 1e-6);
    close(height, 38.0, 1e-6);
}

#[test]
fn a_box_and_its_cylinders() {
    // Around a box a x b x c the cylinder along the side c has the volume pi c (a^2 + b^2) / 4: the longest side best.
    let size = v(40.0, 6.0, 4.0);
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, size);
    let place = askew(v(7.0, 8.0, 9.0));
    let (radius, height, volume, _, axis) = rod(&shapes, &[(&body, place)], LeastRound::Volume);
    close(volume, PI * 40.0 * 52.0 / 4.0, 1e-6);
    close(radius, 52.0f64.sqrt() / 2.0, 1e-7);
    close(height, 40.0, 1e-7);
    assert!(axis.cross(place.x).length() < 1e-7);
    // The thinnest bar is one along the longest side too.
    close(rod(&shapes, &[(&body, place)], LeastRound::Radius).0, 52.0f64.sqrt() / 2.0, 1e-6);
}

#[test]
fn a_hexagon_and_its_cylinder() {
    let mut shapes = Shapes::default();
    let body = pyramid(&mut shapes, &Frame::WORLD, 6, [10.0, 10.0], 40.0).unwrap();
    let (radius, height, volume, ..) = rod(&shapes, &[(&body, askew(Vec3::ZERO))], LeastRound::Volume);
    close(radius, 10.0, 1e-7);
    close(height, 40.0, 1e-7);
    close(volume, PI * 4000.0, 1e-5);
}

#[test]
fn a_tetrahedron_and_its_thinnest_bar() {
    // Around the regular tetrahedron of edge a the thinnest cylinder that holds it lies along the line through the
    // middles of two opposite edges: its radius is a / 2 (the corners lie on a square of side a / sqrt 2, radius a/2).
    let a = 10.0;
    let mut shapes = Shapes::default();
    let tetra = pyramid(&mut shapes, &Frame::WORLD, 3, [a / 3.0f64.sqrt(), 0.0], a * (2.0f64 / 3.0).sqrt()).unwrap();
    let (radius, ..) = rod(&shapes, &[(&tetra, askew(Vec3::ZERO))], LeastRound::Radius);
    assert!(radius <= a / 2.0 * (1.0 + 1e-9), "{radius}");
}

#[test]
fn wrong_input_for_round_ones() {
    let shapes = Shapes::default();
    let empty = Body { mesh: Default::default(), solid: true };
    let fault = |r: Result<(), Error>| r.unwrap_err().fault;
    assert_eq!(fault(smallest_ball(&shapes, &[&empty]).map(|_| ())), Fault::Refused);
    assert_eq!(fault(smallest_cylinder(&shapes, &[], LeastRound::Volume).map(|_| ())), Fault::Refused);
}
