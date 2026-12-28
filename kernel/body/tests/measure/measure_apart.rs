// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The smallest distance between things with exact surfaces. Every distance here is one that facets get wrong.

use crate::measure_spline::{round_side, spline};
use crate::models::*;
use crate::shapes::{Random, block, circle, together, turn, v};
use body::Topology;
use body::measure::{Gap, Thing, Tree, apart};
use geom::{Curve, Frame, Segment};
use num::{Fault, Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// A body with everything that is needed to measure from it.
pub struct Whole {
    pub model: Model,
    pub topology: Topology,
    pub tree: Tree,
}

impl Whole {
    pub fn new(model: Model) -> Whole {
        let (topology, tree) = (model.topology(), Tree::new(&model.body.mesh).unwrap());
        Whole { model, topology, tree }
    }

    fn at(&self, by: &Matrix) -> Whole {
        Whole::new(self.model.at_place(by))
    }

    pub fn body(&self) -> Thing<'_> {
        let Whole { model, topology, tree } = self;
        Thing::Body { shapes: &model.shapes, mesh: &model.body.mesh, topology, tree }
    }

    pub fn face(&self, surface: u32) -> Thing<'_> {
        let Whole { model, topology, .. } = self;
        let face = face_on(topology, surface) as usize;
        Thing::Face { shapes: &model.shapes, mesh: &model.body.mesh, topology, face }
    }
}

fn axis(origin: Vec3, direction: Vec3) -> Thing<'static> {
    Thing::Axis { origin, direction: direction.unit().unwrap() }
}

fn shift(by: Vec3) -> Matrix {
    Matrix { origin: by, ..Matrix::IDENTITY }
}

/// Goes back where a matrix came from that only moves and turns.
fn back(m: &Matrix) -> Matrix {
    let turn =
        Matrix { x: v(m.x.x, m.y.x, m.z.x), y: v(m.x.y, m.y.y, m.z.y), z: v(m.x.z, m.y.z, m.z.z), origin: Vec3::ZERO };
    Matrix { origin: -turn.vector(m.origin), ..turn }
}

/// The distance must be the wanted one to 1e-9 mm, whichever of the two comes first and wherever they stand together,
/// and the two places must be as far from each other.
fn check(one: &Thing, two: &Thing, place: &Matrix, wanted: f64) -> Gap {
    let found = apart(one, two, place).unwrap();
    let turned = apart(two, one, &back(place)).unwrap();
    for gap in [found, turned] {
        assert!((gap.distance - wanted).abs() < 1e-9, "{gap:?} instead of {wanted}");
        assert!(((gap.points[0] - gap.points[1]).length() - gap.distance).abs() < 1e-12, "{gap:?}");
    }
    found
}

fn close_to(have: Vec3, want: Vec3) {
    assert!((have - want).length() < 1e-6, "{have:?} instead of {want:?}");
}

/// The bore of a ring is measured from its axis: the facets of a hole stand up to 0.002 mm inside of it.
#[test]
fn a_hole_and_its_axis() {
    let block = Whole::new(drilled_block(12.0, 10.0, -3.0, 3.0));
    for place in places() {
        let there = block.at(&place);
        let seen = axis(place.point(v(0.0, 0.0, 900.0)), place.vector(-Vec3::Z));
        let gap = check(&there.body(), &seen, &Matrix::IDENTITY, 10.0);
        let foot = back(&place).point(gap.points[1]);
        assert!(foot.x.hypot(foot.y) < 1e-9 && foot.z.abs() < 3.0 + 1e-9, "{foot:?}");
        // The same with the axis in coordinates of its own.
        check(&there.body(), &axis(Vec3::ZERO, Vec3::Z), &place, 10.0);
        // Half a millimetre beside the middle, parallel to it, and slanted: nearest at the rim then.
        check(&there.body(), &axis(v(0.3, -0.4, 0.0), Vec3::Z), &place, 9.5);
        check(&there.body(), &axis(Vec3::ZERO, v(0.6, 0.0, 0.8)), &place, (10.0 - 3.0 * 0.75) * 0.8);
        // Through the material.
        check(&there.body(), &axis(v(11.0, 0.0, 0.0), Vec3::Z), &place, 0.0);
    }
}

/// The same as a hole in a spline surface, and one that is narrowest in its middle.
#[test]
fn a_hole_of_splines() {
    let mut model = drilled_block(12.0, 10.0, -3.0, 3.0);
    model.shapes.surfaces[4] = spline(round_side(10.0, -4.0, 4.0, 0.3));
    let block = Whole::new(model);
    check(&block.body(), &axis(Vec3::ZERO, Vec3::Z), &Matrix::IDENTITY, 10.0);
    check(&block.body(), &Thing::Point(v(3.0, 4.0, 1.0)), &Matrix::IDENTITY, 5.0);
    let ring = Whole::new(ring(12.0, 2.0));
    let gap = check(&ring.body(), &axis(Vec3::ZERO, Vec3::Z), &Matrix::IDENTITY, 10.0);
    assert!(gap.points[0].z.abs() < 1e-5, "{gap:?}");
    check(&ring.body(), &axis(v(3.0, 0.0, 5.0), Vec3::Z), &Matrix::IDENTITY, 7.0);
    // Along x above the ring, and through its hole.
    check(&ring.body(), &axis(v(0.0, 0.0, 2.25), Vec3::X), &Matrix::IDENTITY, 0.25);
}

#[test]
fn balls_in_any_direction() {
    let (large, small) = (Whole::new(zones(3.0, &[-1.0, 1.5])), Whole::new(zones(2.0, &[])));
    let mut random = Random(5);
    // The last three are nearer to each other than their facets, or deeper inside of each other than these can tell.
    for (apart, wanted) in
        [(40.0, 40.0), (0.25, 0.25), (1e-3, 1e-3), (1e-5, 1e-5), (0.0, 0.0), (-1e-3, 0.0), (-1.0, 0.0)]
    {
        for _ in 0..4 {
            let way = random.point(1.0).unit().unwrap();
            let place = Matrix { origin: way * (5.0 + apart), ..random.place(1.0) };
            let gap = check(&large.body(), &small.body(), &place, wanted);
            if apart > 1e-4 {
                close_to(gap.points[0], way * 3.0);
                close_to(gap.points[1], way * (3.0 + apart));
            }
        }
    }
}

/// A pin in a hole: the facets of the two cross although the pin is thinner, by less than they lie inside.
#[test]
fn a_pin_in_a_hole() {
    let block = Whole::new(drilled_block(12.0, 5.0, 0.0, 10.0));
    for (radius, wanted) in [(4.0, 1.0), (4.999, 0.001), (5.0, 0.0), (5.001, 0.0), (6.0, 0.0)] {
        let pin = Whole::new(round_bar(radius, 2.0, 30.0));
        check(&block.body(), &pin.body(), &turn(Vec3::Z, 0.01), wanted);
    }
    // Moved to the side, it is nearest there.
    let pin = Whole::new(round_bar(4.0, 2.0, 30.0));
    let gap = check(&block.body(), &pin.body(), &shift(v(0.0, -0.7, 0.0)), 0.3);
    assert!(gap.points[0].x.abs() < 1e-3 && (gap.points[0].y + 5.0).abs() < 1e-6, "{gap:?}");
}

#[test]
fn bars_that_cross_in_the_air() {
    let (one, two) = (Whole::new(round_bar(2.0, -20.0, 20.0)), Whole::new(round_bar(3.0, -20.0, 20.0)));
    for (tilt, distance) in [(FRAC_PI_2, 0.5), (0.3, 0.5), (0.01, 1e-3), (FRAC_PI_2, 0.0)] {
        let place = Matrix { origin: v(0.0, 5.0 + distance, 1.0), ..turn(Vec3::Y, tilt) };
        let gap = check(&one.body(), &two.body(), &place, distance);
        if tilt > 0.1 && distance > 0.0 {
            close_to(gap.points[0], v(0.0, 2.0, 1.0));
        }
    }
}

/// The faces of a solid are thin: a place inside of it is as far from them as from outside.
#[test]
fn faces_edges_corners_and_points() {
    let bar = Whole::new(round_bar(5.0, 0.0, 10.0));
    let point = |x: f64, y: f64, z: f64| Thing::Point(v(x, y, z));
    for place in places() {
        let bar = bar.at(&place);
        let measure = |thing: &Thing, other: &Thing, wanted| check(thing, other, &place, wanted);
        measure(&bar.body(), &point(1.0, 0.0, 4.0), 0.0);
        measure(&bar.face(0), &point(1.0, 0.0, 4.0), 4.0);
        measure(&bar.face(1), &point(1.0, 0.0, 4.0), 4.0);
        measure(&bar.face(2), &point(8.0, 0.0, 14.0), 5.0);
        measure(&bar.body(), &point(0.0, -8.0, 14.0), 5.0);
        measure(&bar.body(), &point(-7.0, 0.0, 3.0), 2.0);
        // Between a facet and the surface, above and below it.
        let middle = PI / sides(5.0) as f64;
        measure(&bar.body(), &point(5.0005 * middle.cos(), 5.0005 * middle.sin(), 3.0), 0.0005);
        measure(&bar.body(), &point(4.9995 * middle.cos(), 4.9995 * middle.sin(), 3.0), 0.0);
        measure(&bar.face(0), &axis(v(0.0, 9.0, 5.0), Vec3::X), 4.0);
        let rim = Curve::Circle { frame: Frame { origin: v(0.0, 0.0, 14.0), ..Frame::WORLD }, radius: 5.0 };
        let rim = |start, end| Thing::Edge(Segment { curve: rim.clone(), start, end });
        measure(&bar.body(), &rim(0.0, TAU), 4.0);
        // The end of an arc, walked backwards.
        measure(&bar.body(), &rim(1.0, 0.5), 4.0);
    }
    let none = &Matrix::IDENTITY;
    check(&point(1.0, 2.0, 3.0), &point(3.0, 5.0, 9.0), none, 7.0);
    check(&point(1.0, 2.0, 3.0), &axis(v(0.0, 5.0, -7.0), Vec3::X), none, 109f64.sqrt());
    let circle = Curve::Circle { frame: Frame::WORLD, radius: 5.0 };
    let arc = |start, end| Thing::Edge(Segment { curve: circle.clone(), start, end });
    check(&arc(0.0, TAU), &point(8.0, 0.0, 4.0), none, 5.0);
    check(&arc(FRAC_PI_2, PI), &point(8.0, 5.0, 0.0), none, 8.0);
    check(&arc(0.0, TAU), &axis(v(0.0, 7.5, 0.0), v(1.0, 0.0, 0.1)), none, {
        // Against many places of the circle, each with its distance from the line.
        let along = v(1.0, 0.0, 0.1).unit().unwrap();
        let from = |t: f64| (v(5.0 * t.cos(), 5.0 * t.sin() - 7.5, 0.0)).cross(along).length();
        (0..2_000_000).map(|i| from(PI * i as f64 / 2e6)).fold(f64::INFINITY, f64::min)
    });
}

/// The nearest place of the facets lies on another face than that of the exact surfaces, across a smooth border.
#[test]
fn over_the_border_of_a_face() {
    let bar = Whole::new(rounded_bar(8.0, 10.0, 3.0, 0.0));
    // Straight above the border between the flat top and the rounding, and a little to both sides of it.
    for out in [4.9, 4.9999, 5.0, 5.0001] {
        check(
            &bar.body(),
            &Thing::Point(v(0.0, out, 11.0)),
            &Matrix::IDENTITY,
            1.0 + 0.0_f64.max(out - 5.0).powi(2) / 8.0,
        );
    }
    let ball = Whole::new(zones(2.0, &[0.1]));
    check(&bar.body(), &ball.body(), &shift(v(4.99, 0.0, 12.5)), 0.5);
}

#[test]
fn flat_bodies_and_tips() {
    let one = Whole::new(box_model(v(0.0, 0.0, 0.0), v(4.0, 4.0, 4.0)));
    let gap = check(&one.body(), &one.body(), &shift(v(4.0 + 1.0, 4.0 + 2.0, 4.0 + 2.0)), 3.0);
    assert_eq!(gap.points, [v(4.0, 4.0, 4.0), v(5.0, 6.0, 6.0)]);
    check(&one.body(), &one.body(), &shift(v(4.0, 0.0, 0.0)), 0.0);
    check(&one.body(), &one.body(), &shift(v(4.5, 1.0, 1.0)), 0.5);
    let tip = Whole::new(cone(3.0, 0.0, 4.0));
    check(&one.body(), &tip.body(), &shift(v(2.0, 2.0, -4.25)), 0.25);
    // Beside its slanted side, whose sine is 0.6.
    check(&tip.body(), &Thing::Point(v(1.5 + 0.8, 0.0, 2.0 + 0.6)), &Matrix::IDENTITY, 1.0);
    // Inside of a hollow, near to nothing.
    let inside = Whole::new(box_model(v(1.0, 1.0, 1.0), v(2.0, 2.0, 2.0)));
    check(&one.body(), &inside.body(), &Matrix::IDENTITY, 0.0);
    let mut shell = box_model(v(0.0, 0.0, 0.0), v(4.0, 4.0, 4.0)).open();
    shell.body.mesh = block(v(0.0, 0.0, 0.0), v(4.0, 4.0, 4.0));
    shell.body.mesh.triangles.truncate(10);
    shell.body.mesh.surfaces.truncate(10);
    check(&Whole::new(shell).body(), &inside.body(), &Matrix::IDENTITY, 1.0);
}

/// A pin between two walls is 1 mm away from the left one and 0.999 mm from the right one. The facets say the opposite: a
/// corner of theirs looks to the left, and the middle of a facet, 0.002 mm behind the pin's surface, to the right.
#[test]
fn the_nearer_of_two_places_that_are_almost_as_near() {
    let sides = 111;
    let pin = turned(&[(0.0, 0.0), (5.0, 0.0), (5.0, 9.0), (0.0, 9.0)], &circle(1.0, sides, PI), |k, _| [1, 0, 2][k]);
    let gap_behind = 5.0 * (1.0 - (PI / sides as f64).cos());
    assert!(gap_behind > 0.0015 && gap_behind < 0.0021, "{gap_behind}");
    let pin = Whole::new(Model::new(round_bar(5.0, 0.0, 9.0).shapes.surfaces, pin));

    let (left, right) = ([v(-8.0, -7.0, -1.0), v(-6.0, 7.0, 10.0)], [v(5.999, -7.0, -1.0), v(8.0, 7.0, 10.0)]);
    let mut mesh = together(&[left, right].map(|[min, max]| block(min, max)));
    mesh.surfaces.iter_mut().skip(12).for_each(|surface| *surface += 6);
    let surfaces = [left, right].iter().flat_map(|[min, max]| planes(*min, *max)).collect();
    let walls = Whole::new(Model::new(surfaces, mesh));
    assert!((walls.tree.gap(&pin.tree).distance - 1.0).abs() < 1e-9);
    for place in places() {
        let gap = check(&walls.body(), &pin.at(&place).body(), &back(&place), 0.999);
        close_to(v(gap.points[0].x, gap.points[0].y, 0.0), v(5.999, 0.0, 0.0));
    }
}

#[test]
fn what_cannot_be_measured() {
    let one = Whole::new(box_model(v(0.0, 0.0, 0.0), v(4.0, 4.0, 4.0)));
    let up = axis(Vec3::ZERO, Vec3::Z);
    let twice = Matrix { x: Vec3::X * 2.0, y: Vec3::Y * 2.0, z: Vec3::Z * 2.0, origin: Vec3::ZERO };
    assert_eq!(apart(&up, &up, &Matrix::IDENTITY).unwrap_err().fault, Fault::Limit);
    assert_eq!(apart(&one.body(), &up, &twice).unwrap_err().fault, Fault::Refused);
    let foreign = Whole::new(round_bar(2.0, 0.0, 1.0));
    let Thing::Body { shapes, mesh, .. } = one.body() else { unreachable!() };
    let face = Thing::Face { shapes, mesh, topology: &foreign.topology, face: 9 };
    assert_eq!(apart(&face, &up, &Matrix::IDENTITY).unwrap_err().fault, Fault::Broken);
}
