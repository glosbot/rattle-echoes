// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The room that a moving solid passes through, against volumes worked out by hand.

use body::{Body, Shapes, join, measure, pieces, topology};
use feature::{Axis, End, Extrude, SweepSolid, cone, cuboid, extrude, sphere, sweep_solid, torus};
use geom::{Curve, Frame, Segment, Spline};
use num::{Fault, Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().expect("two points");
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

/// An arc around an axis through `centre` along z of `frame`, from angle `start` to `end`.
fn arc(frame: Frame, radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame, radius }, start, end }
}

fn at(x: f64, y: f64, z: f64) -> Frame {
    Frame { origin: Vec3::new(x, y, z), ..Frame::WORLD }
}

fn polygon(corners: &[(f64, f64)]) -> Border {
    let count = corners.len();
    let point = |i: usize| Vec3::new(corners[i % count].0, corners[i % count].1, 0.0);
    (0..count).map(|i| (i as u32, line(point(i), point(i + 1)))).collect()
}

fn prism(shapes: &mut Shapes, borders: &[&Border], height: f64) -> Body {
    let borders: Vec<Border> = borders.iter().map(|border| (*border).clone()).collect();
    let step =
        Extrude { place: Frame::WORLD, borders: &borders, start: 0.0, end: height, taper: [0.0; 2], solid: true };
    extrude(shapes, &step).expect("a prism")
}

fn go(shapes: &mut Shapes, body: &Body, path: &[Segment], keeps_direction: bool) -> Result<Body> {
    sweep_solid(shapes, &SweepSolid { body, path, keeps_direction })
}

#[track_caller]
fn volume(shapes: &Shapes, body: &Result<Body>, expected: f64) {
    let body = body.as_ref().expect("a body");
    body.mesh.check().expect("closed");
    let found = measure(shapes, body).expect("a measure").volume;
    assert!((found - expected).abs() <= 1e-5 * expected + 1e-9, "volume {found} and not {expected}");
    assert_eq!(pieces(body).expect("pieces").len(), 1);
}

fn faces(shapes: &Shapes, body: &Result<Body>) -> usize {
    topology(shapes, body.as_ref().expect("a body")).expect("faces").faces.len()
}

#[test]
fn a_box_on_a_line() {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, &at(0.0, 0.0, 0.0), Vec3::new(4.0, 6.0, 8.0)).expect("a box");
    let along = go(&mut shapes, &body, &[line(Vec3::ZERO, Vec3::Z * 10.0)], true);
    volume(&shapes, &along, 4.0 * 6.0 * 18.0);
    assert_eq!(faces(&shapes, &along), 6);
    for turns in [false, true] {
        let aslant = go(&mut shapes, &body, &[line(Vec3::ZERO, Vec3::new(3.0, -4.0, 5.0))], !turns);
        volume(&shapes, &aslant, 192.0 + 48.0 * 3.0 + 32.0 * 4.0 + 24.0 * 5.0);
        assert_eq!(faces(&shapes, &aslant), 12);
    }
}

#[test]
fn a_path_that_comes_back() {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, &at(0.0, 0.0, 0.0), Vec3::new(2.0, 2.0, 2.0)).expect("a box");
    let there = line(Vec3::ZERO, Vec3::X * 7.0);
    let back = line(Vec3::X * 7.0, Vec3::X * 3.0);
    let swept = go(&mut shapes, &body, &[there, back], true);
    volume(&shapes, &swept, 4.0 * 9.0);
}

#[test]
fn a_cylinder_along_across_and_aslant() {
    let mut shapes = Shapes::default();
    let ends = [End { centre: Vec3::ZERO, radius: 3.0 }, End { centre: Vec3::Z * 5.0, radius: 3.0 }];
    let body = cone(&mut shapes, ends[0], ends[1]).expect("a cylinder");
    let along = go(&mut shapes, &body, &[line(Vec3::ZERO, Vec3::Z * 4.0)], true);
    volume(&shapes, &along, PI * 9.0 * 9.0);
    assert_eq!(faces(&shapes, &along), 3);
    let across = go(&mut shapes, &body, &[line(Vec3::ZERO, Vec3::new(6.0, 8.0, 0.0))], true);
    volume(&shapes, &across, PI * 9.0 * 5.0 + 6.0 * 10.0 * 5.0);
    let aslant = go(&mut shapes, &body, &[line(Vec3::ZERO, Vec3::new(10.0, 0.0, 4.0))], true);
    volume(&shapes, &aslant, PI * 9.0 * (5.0 + 4.0) + 6.0 * 10.0 * 5.0);
}

#[test]
fn a_cone_along_and_across() {
    let mut shapes = Shapes::default();
    let ends = [End { centre: Vec3::ZERO, radius: 4.0 }, End { centre: Vec3::Z * 6.0, radius: 2.0 }];
    let body = cone(&mut shapes, ends[0], ends[1]).expect("a cone");
    let own = PI * 6.0 / 3.0 * (16.0 + 8.0 + 4.0);
    let along = go(&mut shapes, &body, &[line(Vec3::ZERO, Vec3::Z * 5.0)], true);
    volume(&shapes, &along, own + PI * 16.0 * 5.0);
    // Across its axis the side view is a trapezium
    let across = go(&mut shapes, &body, &[line(Vec3::ZERO, Vec3::X * 7.0)], true);
    volume(&shapes, &across, own + 6.0 * 6.0 * 7.0);
}

#[test]
fn a_ball_on_a_line_an_arc_and_a_corner() {
    let mut shapes = Shapes::default();
    let body = sphere(&mut shapes, Vec3::ZERO, 2.0).expect("a ball");
    let ball = 4.0 / 3.0 * PI * 8.0;
    let straight = go(&mut shapes, &body, &[line(Vec3::ZERO, Vec3::new(3.0, 4.0, 12.0))], true);
    volume(&shapes, &straight, PI * 4.0 * 13.0 + ball);
    let bend = [arc(at(-10.0, 0.0, 0.0), 10.0, 0.0, FRAC_PI_2)];
    for keeps in [true, false] {
        let bent = go(&mut shapes, &body, &bend, keeps);
        volume(&shapes, &bent, PI * 4.0 * 10.0 * FRAC_PI_2 + ball);
    }
    let ring = go(&mut shapes, &body, &[arc(at(-10.0, 0.0, 0.0), 10.0, 0.0, TAU)], true);
    volume(&shapes, &ring, TAU * 10.0 * PI * 4.0);
}

#[test]
fn a_box_on_an_arc_keeping_its_direction() {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, &at(0.0, 0.0, 0.0), Vec3::new(2.0, 2.0, 3.0)).expect("a box");
    // A quarter circle in the floor of radius 10: the area that the square passes through, times the height
    let path = [arc(at(0.0, 0.0, 0.0), 10.0, 0.0, FRAC_PI_2)];
    let swept = go(&mut shapes, &body, &path, true);
    volume(&shapes, &swept, 3.0 * (4.0 + 2.0 * 10.0 + 2.0 * 10.0));
}

#[test]
fn a_box_turning_around_an_axis() {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, &at(10.0, 0.0, 0.0), Vec3::new(2.0, 2.0, 3.0)).expect("a box");
    let angle = 2.0;
    let swept = go(&mut shapes, &body, &[arc(at(0.0, 0.0, 0.0), 10.0, 0.0, angle)], false);
    // In polar coordinates: the square, the ring between its nearest and farthest places times the angle, and the piece
    // of the circle of the outer corners beyond the outer side, which the gap between its two halves adds
    let ring = angle / 2.0 * (122.0 - 81.0);
    let beyond = 122.0 * (1.0f64 / 11.0).atan() - 11.0;
    volume(&shapes, &swept, 3.0 * (4.0 + ring + beyond));
}

#[test]
fn a_bent_prism_and_a_plate_with_a_hole() {
    let mut shapes = Shapes::default();
    let corners = [(0.0, 0.0), (10.0, 0.0), (10.0, 4.0), (4.0, 4.0), (4.0, 10.0), (0.0, 10.0)];
    let body = prism(&mut shapes, &[&polygon(&corners)], 3.0);
    let swept = go(&mut shapes, &body, &[line(Vec3::ZERO, Vec3::new(2.0, 3.0, 0.0))], true);
    volume(&shapes, &swept, 3.0 * (64.0 + 50.0));

    let square = polygon(&[(-10.0, -10.0), (10.0, -10.0), (10.0, 10.0), (-10.0, 10.0)]);
    let round = vec![(9, arc(Frame::WORLD, 5.0, TAU, 0.0))];
    let body = prism(&mut shapes, &[&square, &round], 4.0);
    let along = go(&mut shapes, &body, &[line(Vec3::ZERO, Vec3::Z * 5.0)], true);
    volume(&shapes, &along, (400.0 - 25.0 * PI) * 9.0);
    // Across the hole: what stays open is where the chords of the circle are longer than the way
    let across = go(&mut shapes, &body, &[line(Vec3::ZERO, Vec3::X * 6.0)], true);
    volume(&shapes, &across, 4.0 * (26.0 * 20.0 - (50.0 * 0.8f64.asin() - 24.0)));
}

#[test]
fn a_cylinder_turning_around_a_parallel_axis() {
    let mut shapes = Shapes::default();
    let ends = [End { centre: Vec3::X * 10.0, radius: 2.0 }, End { centre: Vec3::new(10.0, 0.0, 5.0), radius: 2.0 }];
    let body = cone(&mut shapes, ends[0], ends[1]).expect("a cylinder");
    for angle in [1.0, 4.0, -4.0] {
        let swept = go(&mut shapes, &body, &[arc(Frame::WORLD, 10.0, 0.0, angle)], false);
        volume(&shapes, &swept, 5.0 * (PI * 4.0 + 4.0 * 10.0 * angle.abs()));
    }
}

#[test]
fn a_box_on_curves_that_only_go_forwards() {
    let mut shapes = Shapes::default();
    let (a, b, c) = (2.0, 3.0, 1.0);
    let body = cuboid(&mut shapes, &at(0.0, 0.0, 0.0), Vec3::new(a, b, c)).expect("a box");
    // In the x-z plane with x and z growing all the way: the area is that of the rectangle and of both ways it goes
    let spline = Spline {
        degree: 3,
        knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        points: vec![Vec3::ZERO, Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, 0.0, 8.0), Vec3::new(12.0, 0.0, 8.0)],
        weights: Vec::new(),
    };
    let path = [Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }];
    let swept = go(&mut shapes, &body, &path, true);
    volume(&shapes, &swept, b * (a * c + a * 8.0 + c * 12.0));
    // An arc upright in the x-z plane, from level to steep
    let frame = Frame::new(Vec3::new(0.0, 0.0, 6.0), -Vec3::Y, -Vec3::Z).expect("a frame");
    let swept = go(&mut shapes, &body, &[arc(frame, 6.0, 0.0, 1.2)], true);
    volume(&shapes, &swept, b * (a * c + a * 6.0 * (1.0 - 1.2f64.cos()) + c * 6.0 * 1.2f64.sin()));
}

#[test]
fn boxes_that_turn_around_an_axis_they_reach() {
    let mut shapes = Shapes::default();
    // A square around the axis: every corner is on the way of the next one, and the room is a disc
    let body = cuboid(&mut shapes, &at(0.0, 0.0, 0.0), Vec3::new(2.0, 2.0, 3.0)).expect("a box");
    for angle in [2.0, TAU] {
        let swept = go(&mut shapes, &body, &[arc(Frame::WORLD, 7.0, 0.0, angle)], false);
        volume(&shapes, &swept, 3.0 * 2.0 * PI);
    }
    // A corner on the axis
    let body = cuboid(&mut shapes, &at(2.0, 0.5, 0.0), Vec3::new(4.0, 1.0, 3.0)).expect("a box");
    let swept = go(&mut shapes, &body, &[arc(Frame::WORLD, 7.0, 0.0, 2.5)], false);
    volume(&shapes, &swept, 3.0 * (4.0 + 2.5 * 17.0 / 2.0));
    // A full turn away from the axis is the ring between the nearest and the farthest place
    let body = cuboid(&mut shapes, &at(10.0, 0.0, 0.0), Vec3::new(2.0, 2.0, 3.0)).expect("a box");
    let swept = go(&mut shapes, &body, &[arc(Frame::WORLD, 10.0, 0.0, TAU)], false);
    volume(&shapes, &swept, 3.0 * PI * (122.0 - 81.0));
}

#[test]
fn a_pointed_cone_along_and_across() {
    let mut shapes = Shapes::default();
    let ends = [End { centre: Vec3::ZERO, radius: 3.0 }, End { centre: Vec3::Z * 4.0, radius: 0.0 }];
    let body = cone(&mut shapes, ends[0], ends[1]).expect("a cone");
    let own = PI * 9.0 * 4.0 / 3.0;
    let along = go(&mut shapes, &body, &[line(Vec3::ZERO, Vec3::Z * 5.0)], true);
    volume(&shapes, &along, own + PI * 9.0 * 5.0);
    let across = go(&mut shapes, &body, &[line(Vec3::ZERO, Vec3::X * 5.0)], true);
    volume(&shapes, &across, own + 12.0 * 5.0);
}

#[test]
fn far_away_small_steps_and_a_line_into_an_arc() {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, &at(1e5, -1e5, 1e5), Vec3::new(2.0, 2.0, 2.0)).expect("a box");
    let swept = go(&mut shapes, &body, &[line(Vec3::ZERO, Vec3::new(3.0, 4.0, 5.0))], true);
    volume(&shapes, &swept, 8.0 + 4.0 * 12.0);
    let body = cuboid(&mut shapes, &at(0.0, 0.0, 0.0), Vec3::new(100.0, 100.0, 100.0)).expect("a box");
    let swept = go(&mut shapes, &body, &[line(Vec3::ZERO, Vec3::X * 1e-3)], true);
    volume(&shapes, &swept, 1e6 + 10.0);
    // A line that goes on into an arc: the body turns with it
    let path = [line(Vec3::new(10.0, -5.0, 0.0), Vec3::new(10.0, 0.0, 0.0)), arc(Frame::WORLD, 10.0, 0.0, 2.0)];
    let placed = cuboid(&mut shapes, &at(10.0, -5.0, 0.0), Vec3::new(2.0, 2.0, 3.0)).expect("a box");
    let swept = go(&mut shapes, &placed, &path, false);
    let ring = 2.0 * (122.0 - 81.0) / 2.0;
    let beyond = 122.0 * (1.0f64 / 11.0).atan() - 11.0;
    // The straight stretch, then the turn as above: the square where they meet counts once
    volume(&shapes, &swept, 3.0 * (4.0 + 10.0 + ring + beyond));
}

#[test]
fn a_ring_along_its_axis() {
    let mut shapes = Shapes::default();
    let body = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 10.0, 3.0).expect("a ring");
    let swept = go(&mut shapes, &body, &[line(Vec3::ZERO, Vec3::Z * 8.0)], true);
    // Every line along the axis meets the tube in one stretch, over the ring between the radii 7 and 13
    volume(&shapes, &swept, 2.0 * PI * PI * 10.0 * 9.0 + 8.0 * PI * (13.0 * 13.0 - 7.0 * 7.0));
}

#[test]
fn a_concave_body_is_what_its_two_boxes_pass_through() {
    let mut shapes = Shapes::default();
    let one = cuboid(&mut shapes, &at(13.0, 2.0, 0.0), Vec3::new(10.0, 4.0, 3.0)).expect("a box");
    let two = cuboid(&mut shapes, &at(10.0, 5.0, 0.0), Vec3::new(4.0, 10.0, 3.0)).expect("a box");
    let both = join(&shapes, &[&one, &two]).expect("an L");
    let turned = arc(Frame::WORLD, 10.0, 0.0, 1.7);
    let half = arc(at(0.0, 0.0, 0.0), 30.0, 0.0, 4.0);
    for (path, keeps) in [(turned, false), (half, true)] {
        let path = [path];
        let parts = [&one, &two].map(|part| go(&mut shapes, part, &path, keeps).expect("a box swept"));
        let expected = join(&shapes, &[&parts[0], &parts[1]]).expect("joined");
        let expected = measure(&shapes, &expected).expect("a measure").volume;
        let swept = go(&mut shapes, &both, &path, keeps);
        volume(&shapes, &swept, expected);
    }
}

#[test]
fn not_written_yet() {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, &at(8.0, 0.0, 0.0), Vec3::new(2.0, 3.0, 4.0)).expect("a box");
    let fault = |result: Result<Body>| result.expect_err("an error").fault;
    let corner = [line(Vec3::ZERO, Vec3::X), line(Vec3::X, Vec3::new(1.0, 1.0, 0.0))];
    assert_eq!(fault(go(&mut shapes, &body, &corner, false)), Fault::Missing);
    // Around an axis that is parallel to no edge the walls between two faces are splines that lie on each other
    let tilted = Frame::new(Vec3::ZERO, Vec3::new(0.0, -0.6, 0.8), Vec3::X).expect("a frame");
    assert_eq!(fault(go(&mut shapes, &body, &[arc(tilted, 8.0, 0.0, FRAC_PI_2)], false)), Fault::Missing);
    let ring = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 10.0, 3.0).expect("a ring");
    assert_eq!(fault(go(&mut shapes, &ring, &[line(Vec3::ZERO, Vec3::X)], true)), Fault::Missing);
    // A ball that is wider than the bend of its way
    let ball = sphere(&mut shapes, Vec3::ZERO, 5.0).expect("a ball");
    assert_eq!(fault(go(&mut shapes, &ball, &[arc(at(-3.0, 0.0, 0.0), 3.0, 0.0, 2.0)], true)), Fault::Missing);
}

#[test]
fn refused() {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, &at(0.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0)).expect("a box");
    assert!(go(&mut shapes, &body, &[], true).is_err());
    let sheet = Body { solid: false, ..body.clone() };
    assert!(go(&mut shapes, &sheet, &[line(Vec3::ZERO, Vec3::X)], true).is_err());
    let gap = [line(Vec3::ZERO, Vec3::X), line(Vec3::Y, Vec3::Z)];
    assert!(go(&mut shapes, &body, &gap, true).is_err());
}
