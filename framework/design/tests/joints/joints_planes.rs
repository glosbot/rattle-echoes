// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::{near, refused, v};
use design::{axis_across, axis_of_planes, offset_plane, plane_at_angle, plane_on_path, plane_through};
use feature::Axis;
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Result, Vec3};
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI};
use std::sync::Arc;

const XZ: Frame = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3 { x: 0.0, y: 0.0, z: -1.0 }, z: Vec3::Y };
const YZ: Frame = Frame { origin: Vec3::ZERO, x: Vec3 { x: 0.0, y: 0.0, z: -1.0 }, y: Vec3::Y, z: Vec3::X };

#[track_caller]
fn same(got: Result<Frame>, origin: Vec3, x: Vec3, y: Vec3) {
    let got = got.unwrap();
    near(got.origin, origin);
    near(got.x, x);
    near(got.y, y);
    near(got.z, x.cross(y));
}

fn line(from: Vec3, to: Vec3) -> Segment {
    let way = to - from;
    Segment { curve: Curve::Line { origin: from, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

/// Around z, from the angle `start` to `end`.
fn arc(centre: Vec3, radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame { origin: centre, ..Frame::WORLD }, radius }, start, end }
}

#[test]
fn a_moved_plane_keeps_its_axes() {
    same(offset_plane(&XZ, 7.0), v(0.0, 7.0, 0.0), Vec3::X, -Vec3::Z);
    same(offset_plane(&YZ, -7.0), v(-7.0, 0.0, 0.0), -Vec3::Z, Vec3::Y);
    // Through a flat face: no distance.
    let face = Frame { origin: v(1.0, 2.0, 3.0), ..Frame::WORLD };
    assert_eq!(offset_plane(&face, 0.0).unwrap(), face);
    refused(offset_plane(&XZ, f64::NAN), "cannot be moved");
}

/// Turned by a small angle a plane keeps its axes, beyond 45 degrees they would point backwards. Only the angles in
/// `a_window_lies_beside_its_normal_as_in_fusion` are confirmed, the ones here are assumed.
#[test]
fn a_plane_turns_right_handed() {
    let z = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let half = 3f64.sqrt() / 2.0;
    same(plane_at_angle(&z, PI / 6.0, &YZ), Vec3::ZERO, -Vec3::Z, v(-0.5, half, 0.0));
    same(plane_at_angle(&z, PI / 4.0, &YZ), Vec3::ZERO, -Vec3::Z, v(-FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.0));
    same(plane_at_angle(&z, PI / 3.0, &YZ), Vec3::ZERO, Vec3::Z, v(half, -0.5, 0.0));
    same(plane_at_angle(&z, PI, &YZ), Vec3::ZERO, Vec3::Z, Vec3::Y);
    // The given plane has its y axis along -z.
    same(plane_at_angle(&z, PI / 6.0, &XZ), Vec3::ZERO, v(-half, -0.5, 0.0), Vec3::Z);
}

/// Snap windows in round parts, drawn on the plane x = 0 turned around z. A side of a window lies `beside` the normal,
/// in the direction of y, and `out` along it. Where it is `seen` was measured in meshes of Fusion, one
/// with the plane at 75 degrees and one with it at 85.
#[test]
fn a_window_lies_beside_its_normal_as_in_fusion() {
    let z = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let sides =
        [(75.0f64, 5.6, 13.97, 53.2), (75.0, 0.4, 15.045, 73.5), (85.0, 4.6, 15.16, 68.1), (85.0, 1.4, 15.79, 79.9)];
    for (degrees, beside, out, seen) in sides {
        let angle = degrees.to_radians();
        let plane = plane_at_angle(&z, angle, &YZ).unwrap();
        same(Ok(plane), Vec3::ZERO, Vec3::Z, v(angle.sin(), -angle.cos(), 0.0));
        let side = plane.point(v(0.0, beside, out));
        assert!((side.y.atan2(side.x).to_degrees() - seen).abs() < 0.1, "{side:?} is not at {seen} degrees");
    }
}

/// The plane z = 0 turned over around x, and around y. In files that Fusion wrote of such planes the texts on both read
/// from left to right along -x, with their tops towards y.
#[test]
fn a_plane_turned_over_has_the_same_axes_around_x_and_y() {
    for direction in [Vec3::X, Vec3::Y] {
        let axis = Axis { origin: v(0.0, 0.0, 2.0), direction };
        same(plane_at_angle(&axis, PI, &Frame::WORLD), v(0.0, 0.0, 2.0), -Vec3::X, Vec3::Y);
    }
}

/// A line drawn on the plane z = 4, and the plane that stands on it.
#[test]
fn a_plane_stands_on_a_line_of_a_sketch() {
    let level = Frame { origin: v(0.0, 0.0, 4.0), ..Frame::WORLD };
    let guide = Axis { origin: v(3.0, 0.0, 4.0), direction: Vec3::Y };
    // Everything 3 mm left of the line goes 3 mm above it.
    same(plane_at_angle(&guide, FRAC_PI_2, &level), v(3.0, 0.0, 7.0), -Vec3::Z, Vec3::Y);
}

#[test]
fn a_turned_plane_goes_through_its_line() {
    let edge = Axis { origin: v(0.0, 10.0, 5.0), direction: Vec3::X };
    // The plane z = 0 is lifted to the edge first.
    let lifted = v(0.0, 10.0 - 10.0 * FRAC_1_SQRT_2, 5.0 - 10.0 * FRAC_1_SQRT_2);
    same(plane_at_angle(&edge, PI / 4.0, &Frame::WORLD), lifted, Vec3::X, v(0.0, FRAC_1_SQRT_2, FRAC_1_SQRT_2));
    let z = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    refused(plane_at_angle(&z, 1.0, &Frame::WORLD), "runs along the given plane");
    refused(plane_at_angle(&z, f64::INFINITY, &XZ), "cannot be turned");
}

/// Designs make a plane that touches a cylinder from two steps: turn, then move by the radius.
#[test]
fn a_plane_that_touches_a_cylinder() {
    let z = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let cylinder = Surface::Cylinder { frame: Frame::WORLD, radius: 30.0 };
    for degrees in [0.0f64, 40.0, 90.0, 215.0, 300.0] {
        let angle = degrees.to_radians();
        let plane = offset_plane(&plane_at_angle(&z, angle, &YZ).unwrap(), 30.0).unwrap();
        near(plane.origin, v(30.0 * angle.cos(), 30.0 * angle.sin(), 0.0));
        let foot = cylinder.nearest(plane.origin);
        near(plane.z, cylinder.normal(foot.u, foot.v).unwrap());
    }
}

#[test]
fn a_plane_through_three_points() {
    let [a, b, c] = [v(1.0, 1.0, 1.0), v(1.0, 5.0, 1.0), v(1.0, 2.0, 9.0)];
    same(plane_through(a, b, c), a, Vec3::Y, Vec3::Z);
    // The other order turns the normal around.
    same(plane_through(a, c, b), a, v(0.0, 1.0, 8.0) / 65f64.sqrt(), v(0.0, 8.0, -1.0) / 65f64.sqrt());
    // With the third point below, y would point down. So x runs away from the second one.
    same(plane_through(a, b, v(1.0, 2.0, -7.0)), a, -Vec3::Y, Vec3::Z);
    refused(plane_through(a, b, a + (b - a) * 3.0), "on one line");
    refused(plane_through(a, a, c), "on one line");
    refused(plane_through(a, b, v(1.0, 2.0, 1.000001)), "on one line");
}

#[test]
fn a_plane_across_a_path() {
    // 10 mm along x, a quarter circle of radius 10 to the left, 10 mm along y.
    let path = [
        line(Vec3::ZERO, v(10.0, 0.0, 0.0)),
        arc(v(10.0, 10.0, 0.0), 10.0, -FRAC_PI_2, 0.0),
        line(v(20.0, 10.0, 0.0), v(20.0, 20.0, 0.0)),
    ];
    let whole = 20.0 + 5.0 * PI;
    let across = |place: f64| plane_on_path(&path, place).unwrap();
    for (place, point, direction) in [
        (0.0, Vec3::ZERO, Vec3::X),
        (4.0 / whole, v(4.0, 0.0, 0.0), Vec3::X),
        (10.0 / whole, v(10.0, 0.0, 0.0), Vec3::X),
        (0.5, v(10.0 + 10.0 * FRAC_1_SQRT_2, 10.0 - 10.0 * FRAC_1_SQRT_2, 0.0), v(1.0, 1.0, 0.0) * FRAC_1_SQRT_2),
        (1.0, v(20.0, 20.0, 0.0), Vec3::Y),
    ] {
        near(across(place).origin, point);
        near(across(place).z, direction);
    }
    // The same way back.
    let back: Vec<Segment> = path.iter().rev().map(Segment::reversed).collect();
    let plane = plane_on_path(&back, 1.0 - 4.0 / whole).unwrap();
    near(plane.origin, v(4.0, 0.0, 0.0));
    near(plane.z, -Vec3::X);
}

#[test]
fn a_plane_across_a_spline() {
    // The parabola (t, t²) for t from 0 to 1. Its length up to t is t √(1+4t²) / 2 + asinh(2t) / 4.
    let parabola = Spline {
        degree: 2,
        knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        points: vec![Vec3::ZERO, v(0.5, 0.0, 0.0), v(1.0, 1.0, 0.0)],
        weights: Vec::new(),
    };
    let path = [Segment { curve: Curve::Spline(Arc::new(parabola)), start: 0.0, end: 1.0 }];
    let length = |t: f64| t * (1.0 + 4.0 * t * t).sqrt() / 2.0 + (2.0 * t).asinh() / 4.0;
    for t in [0.0f64, 0.1, 0.5, 0.9, 1.0] {
        let plane = plane_on_path(&path, length(t) / length(1.0)).unwrap();
        near(plane.origin, v(t, t * t, 0.0));
        near(plane.z, v(1.0, 2.0 * t, 0.0).unit().unwrap());
    }
}

#[test]
fn a_plane_across_an_ellipse() {
    // A quarter turn is a quarter of the length, whatever the radii.
    let curve = Curve::Ellipse { frame: Frame::WORLD, major: 9.0, minor: 2.0 };
    let plane = plane_on_path(&[Segment { curve, start: 0.0, end: 2.0 * PI }], 0.25).unwrap();
    near(plane.origin, v(0.0, 2.0, 0.0));
    near(plane.z, -Vec3::X);
}

#[test]
fn paths_that_have_no_plane_across() {
    let corner = [line(Vec3::ZERO, v(10.0, 0.0, 0.0)), line(v(10.0, 0.0, 0.0), v(10.0, 10.0, 0.0))];
    refused(plane_on_path(&corner, 0.5), "corner");
    near(plane_on_path(&corner, 0.51).unwrap().z, Vec3::Y);
    refused(plane_on_path(&corner, 1.01), "between 0 and 1");
    refused(plane_on_path(&corner, f64::NAN), "between 0 and 1");
    refused(plane_on_path(&[], 0.0), "without curves");
    refused(plane_on_path(&[corner[1].clone(), corner[0].clone()], 0.0), "do not follow each other");
}

#[test]
fn the_line_of_two_planes() {
    // Two planes that stand at a right angle.
    let (a, b) = (offset_plane(&XZ, 12.5).unwrap(), offset_plane(&YZ, 30.25).unwrap());
    let axis = axis_of_planes(&a, &b).unwrap();
    near(axis.origin, v(30.25, 12.5, 0.0));
    near(axis.direction, -Vec3::Z);
    // Not at a right angle: x = 2 and x + y = 5 meet at (2, 3).
    let slanted = Frame::new(v(5.0, 0.0, 8.0), v(1.0, 1.0, 0.0), Vec3::Z).unwrap();
    let axis = axis_of_planes(&offset_plane(&YZ, 2.0).unwrap(), &slanted).unwrap();
    near(axis.origin, v(2.0, 3.0, 0.0));
    near(axis.direction, Vec3::Z);
    refused(axis_of_planes(&a, &offset_plane(&XZ, 1.0).unwrap()), "parallel");
}

#[test]
fn the_line_across_a_face() {
    let point = v(3.0, 4.0, 9.0);
    let flat = Surface::Plane { frame: Frame { origin: v(0.0, 0.0, 2.0), ..Frame::WORLD } };
    assert_eq!(axis_across(&flat, point).unwrap(), Axis { origin: point, direction: Vec3::Z });
    let round = Surface::Cylinder { frame: Frame::WORLD, radius: 5.0 };
    let axis = axis_across(&round, point).unwrap();
    near(axis.origin, point);
    near(axis.direction, v(0.6, 0.8, 0.0));
    refused(axis_across(&round, Vec3::Z), "does not lie on the curved face");
}
