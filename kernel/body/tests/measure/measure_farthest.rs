// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The largest distance against closed formulas and against brute force over corners.

use crate::measure_clash::{ball, block, ring, rod};
use crate::shapes::{Random, v};
use body::measure::{Gap, Thing, Tree, farthest};
use body::{Body, Shapes, Topology, topology};
use feature::{End, cone};
use geom::{Curve, Frame, Segment};
use num::{Fault, Matrix, Vec3};
use std::f64::consts::PI;

const HERE: Matrix = Matrix::IDENTITY;

struct Whole {
    body: Body,
    topology: Topology,
    tree: Tree,
}

impl Whole {
    fn new(shapes: &Shapes, body: Body) -> Whole {
        let (topology, tree) = (topology(shapes, &body).unwrap(), Tree::new(&body.mesh).unwrap());
        Whole { body, topology, tree }
    }

    fn thing<'a>(&'a self, shapes: &'a Shapes) -> Thing<'a> {
        Thing::Body { shapes, mesh: &self.body.mesh, topology: &self.topology, tree: &self.tree }
    }
}

fn shift(by: Vec3) -> Matrix {
    Matrix { origin: by, ..HERE }
}

/// The largest distance, whichever of the two comes first, with places that are as far from each other.
fn check(one: &Thing, two: &Thing, wanted: f64, part: f64) -> Gap {
    let found = farthest(one, two, &HERE).unwrap();
    let turned = farthest(two, one, &HERE).unwrap();
    for gap in [found, turned] {
        assert!((gap.distance - wanted).abs() < part, "{gap:?} instead of {wanted}");
        assert!(((gap.points[0] - gap.points[1]).length() - gap.distance).abs() < 1e-9, "{gap:?}");
    }
    found
}

#[test]
fn a_box_across() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, v(3.0, 4.0, 12.0));
    let one = Whole::new(&shapes, body);
    let gap = check(&one.thing(&shapes), &one.thing(&shapes), 13.0, 1e-9);
    assert!((gap.points[0] - gap.points[1]).length() == gap.distance);
}

#[test]
fn a_ball_across_and_two_balls() {
    let mut shapes = Shapes::default();
    let marble = ball(&mut shapes, 7.0);
    let one = Whole::new(&shapes, marble);
    check(&one.thing(&shapes), &one.thing(&shapes), 14.0, 1e-9);
    let by = v(20.0, 5.0, -3.0);
    let gap = farthest(&one.thing(&shapes), &one.thing(&shapes), &shift(by)).unwrap();
    assert!((gap.distance - (by.length() + 14.0)).abs() < 1e-9, "{gap:?}");
    let way = by.unit().unwrap();
    assert!((gap.points[0] + way * 7.0).length() < 1e-5 && (gap.points[1] - by - way * 7.0).length() < 1e-5);
}

#[test]
fn a_cylinder_and_a_cone_across() {
    let mut shapes = Shapes::default();
    let can = rod(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 12.0), 4.5);
    let one = Whole::new(&shapes, can);
    check(&one.thing(&shapes), &one.thing(&shapes), 15.0, 1e-9);
    // A cone 10 mm high with a base of radius 3: the two ends of a diameter of its base, or base to tip.
    let spike =
        cone(&mut shapes, End { centre: Vec3::ZERO, radius: 3.0 }, End { centre: v(0.0, 0.0, 10.0), radius: 0.0 })
            .unwrap();
    let spike = Whole::new(&shapes, spike);
    check(&spike.thing(&shapes), &spike.thing(&shapes), 109f64.sqrt(), 1e-9);
}

#[test]
fn a_ring_across_and_from_a_point() {
    let mut shapes = Shapes::default();
    let body = ring(&mut shapes, Vec3::Z, 10.0, 2.0);
    let one = Whole::new(&shapes, body);
    check(&one.thing(&shapes), &one.thing(&shapes), 24.0, 1e-9);
    for p in [v(3.0, 4.0, 5.0), v(0.0, 0.0, 7.0), v(30.0, 0.0, 0.0)] {
        let rho = p.x.hypot(p.y);
        let wanted = ((rho + 10.0).powi(2) + p.z * p.z).sqrt() + 2.0;
        check(&Thing::Point(p), &one.thing(&shapes), wanted, 1e-8);
    }
}

#[test]
fn a_point_and_a_can() {
    let mut shapes = Shapes::default();
    let body = rod(&mut shapes, v(0.0, 0.0, -4.0), v(0.0, 0.0, 6.0), 5.0);
    let can = Whole::new(&shapes, body);
    for p in [v(1.0, 0.0, 0.0), v(12.0, -5.0, 2.0), v(0.0, 0.0, 40.0)] {
        let wanted = ((p.x.hypot(p.y) + 5.0).powi(2) + (p.z + 4.0).abs().max((p.z - 6.0).abs()).powi(2)).sqrt();
        check(&Thing::Point(p), &can.thing(&shapes), wanted, 1e-8);
    }
}

#[test]
fn curves_points_and_faces() {
    let circle =
        Thing::Edge(Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 5.0 }, start: 0.0, end: PI });
    // The half circle from 0 to π: farthest from a point below is the top, from one above an end.
    check(&circle, &Thing::Point(v(0.0, -10.0, 0.0)), 15.0, 1e-9);
    check(&circle, &Thing::Point(v(0.0, 10.0, 0.0)), 125f64.sqrt(), 1e-9);
    check(&circle, &circle, 10.0, 1e-9);
    check(&Thing::Point(v(1.0, 1.0, 1.0)), &Thing::Point(v(4.0, 5.0, 13.0)), 13.0, 1e-9);
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, v(10.0, 10.0, 10.0));
    let cube = Whole::new(&shapes, body);
    let top = cube.topology.faces.iter().position(|f| f.centre.z > 9.9).unwrap();
    let face = Thing::Face { shapes: &shapes, mesh: &cube.body.mesh, topology: &cube.topology, face: top };
    check(&face, &Thing::Point(Vec3::ZERO), 300f64.sqrt(), 1e-9);
    check(&face, &face, 200f64.sqrt(), 1e-9);
}

#[test]
fn far_from_the_origin_and_turned() {
    let mut shapes = Shapes::default();
    let body = rod(&mut shapes, v(0.0, 0.0, -2.0), v(0.0, 0.0, 2.0), 1.5);
    let can = Whole::new(&shapes, body);
    let turned = Matrix { x: Vec3::Z, y: Vec3::X, z: Vec3::Y, origin: v(1e5, -1e5, 2e5) };
    let p = turned.point(v(9.0, 0.0, 1.0));
    let wanted = (10.5f64.powi(2) + 9.0).sqrt();
    let gap = farthest(&Thing::Point(p), &can.thing(&shapes), &turned).unwrap();
    assert!((gap.distance - wanted).abs() < 1e-8, "{gap:?} {wanted}");
}

#[test]
fn tiny_on_huge() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::ZERO, v(5000.0, 5000.0, 1.0));
    let marble = ball(&mut shapes, 0.05);
    let [plate, marble] = [plate, marble].map(|b| Whole::new(&shapes, b));
    let gap = farthest(&marble.thing(&shapes), &plate.thing(&shapes), &HERE).unwrap();
    let wanted = v(5000.0, 5000.0, 1.0).length() + 0.05;
    assert!((gap.distance - wanted).abs() < 1e-7, "{gap:?} {wanted}");
}

/// Boxes at random have their farthest places at corners: brute force over the corners says which.
#[test]
fn boxes_at_random_against_their_corners() {
    let mut random = Random(5);
    let mut shapes = Shapes::default();
    for _ in 0..30 {
        let size = |r: &mut Random| v(0.5 + 5.0 * r.next(), 0.5 + 5.0 * r.next(), 0.5 + 5.0 * r.next());
        let (a, b) = (size(&mut random), size(&mut random));
        let at = random.point(20.0);
        let [one, two] = [a, b].map(|s| {
            let body = block(&mut shapes, Vec3::ZERO, s);
            Whole::new(&shapes, body)
        });
        let corners = |s: Vec3, at: Vec3| {
            (0..8).map(move |k| {
                let bit = |b: u32, side: f64| if k >> b & 1 == 1 { side } else { 0.0 };
                v(bit(0, s.x), bit(1, s.y), bit(2, s.z)) + at
            })
        };
        let wanted =
            corners(a, Vec3::ZERO).flat_map(|p| corners(b, at).map(move |q| (p - q).length())).fold(0.0f64, f64::max);
        let gap = farthest(&one.thing(&shapes), &two.thing(&shapes), &shift(at)).unwrap();
        assert!((gap.distance - wanted).abs() < 1e-9, "{gap:?} {wanted}");
    }
}

#[test]
fn wrong_input_is_refused() {
    let mut shapes = Shapes::default();
    let body = ball(&mut shapes, 1.0);
    let marble = Whole::new(&shapes, body);
    let axis = Thing::Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let fault = |one: &Thing, two: &Thing, place: &Matrix| farthest(one, two, place).unwrap_err().fault;
    assert_eq!(fault(&axis, &marble.thing(&shapes), &HERE), Fault::Refused);
    assert_eq!(fault(&marble.thing(&shapes), &axis, &HERE), Fault::Refused);
    let larger = Matrix { x: Vec3::X * 2.0, y: Vec3::Y * 2.0, z: Vec3::Z * 2.0, origin: Vec3::ZERO };
    assert_eq!(fault(&marble.thing(&shapes), &marble.thing(&shapes), &larger), Fault::Refused);
    let lost = Thing::Point(v(f64::NAN, 0.0, 0.0));
    assert_eq!(fault(&marble.thing(&shapes), &lost, &HERE), Fault::Argument);
    assert_eq!(
        fault(&marble.thing(&shapes), &marble.thing(&shapes), &shift(v(f64::INFINITY, 0.0, 0.0))),
        Fault::Refused
    );
}

/// Round bodies have very many corners that are almost equally far apart. Run with `--release --ignored` for the times.
#[test]
#[ignore = "a measure of speed, under a second with --release"]
fn large_round_bodies_across() {
    let mut shapes = Shapes::default();
    let marble = ball(&mut shapes, 200.0);
    let hoop = ring(&mut shapes, Vec3::Z, 300.0, 40.0);
    for (body, wanted) in [(marble, 400.0), (hoop, 680.0)] {
        let whole = Whole::new(&shapes, body);
        let began = std::time::Instant::now();
        check(&whole.thing(&shapes), &whole.thing(&shapes), wanted, 1e-8);
        println!("{} triangles: {:?} for two searches", whole.body.mesh.triangles.len(), began.elapsed());
    }
}
