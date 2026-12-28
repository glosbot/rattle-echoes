// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Where a joint sits on faces and edges, and how two such places are brought together.

use crate::{at, near, refused, v};
use design::{Joint, Motion, poses};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

#[test]
fn on_faces() {
    let top = Surface::Plane { frame: Frame { origin: v(0.0, 0.0, 8.0), ..Frame::WORLD } };
    let key = v(20.0, 10.0, 8.0);
    let place = Joint::on_face(&top, false, key).unwrap();
    assert_eq!(place, Frame { origin: key, ..Frame::WORLD });
    // The body lies on the other side of the same surface.
    let place = Joint::on_face(&top, true, key).unwrap();
    near(place.z, -Vec3::Z);
    near(place.x.cross(place.y), place.z);
    refused(Joint::on_face(&top, false, Vec3::ZERO), "does not belong");

    let axis = Frame::new(v(5.0, 6.0, 0.0), Vec3::Z, Vec3::X).unwrap();
    let hole = Surface::Cylinder { frame: axis, radius: 1.6 };
    let place = Joint::on_face(&hole, true, v(5.0, 6.0, 8.0)).unwrap();
    assert_eq!(place, Frame { origin: v(5.0, 6.0, 8.0), ..axis });
    refused(Joint::on_face(&hole, true, v(6.6, 6.0, 8.0)), "does not belong");
    for face in [
        Surface::Cone { frame: axis, radius: 2.0, half_angle: 0.5 },
        Surface::Torus { frame: axis, major: 4.0, minor: 1.0 },
        Surface::Sphere { frame: axis, radius: 4.0 },
    ] {
        assert_eq!(Joint::on_face(&face, false, axis.origin).unwrap(), axis);
        refused(Joint::on_face(&face, false, Vec3::ZERO), "does not belong");
    }
}

#[test]
fn on_edges() {
    let line = Curve::Line { origin: v(0.0, 3.0, 0.0), direction: Vec3::Y };
    let edge = Segment { curve: line, start: 0.0, end: 10.0 };
    let middle = v(0.0, 8.0, 0.0);
    near(Joint::on_edge(&edge, middle).unwrap().z, Vec3::Y);
    near(Joint::on_edge(&edge.reversed(), middle).unwrap().z, -Vec3::Y);
    refused(Joint::on_edge(&edge, v(0.0, 14.0, 0.0)), "does not belong");

    let frame = Frame { origin: v(1.0, 2.0, 3.0), ..Frame::WORLD };
    let arc = Segment { curve: Curve::Circle { frame, radius: 4.0 }, start: 0.0, end: PI };
    assert_eq!(Joint::on_edge(&arc, frame.origin).unwrap(), frame);
    let end = v(-3.0, 2.0, 3.0);
    assert_eq!(Joint::on_edge(&arc, end).unwrap(), Frame { origin: end, ..frame });
    refused(Joint::on_edge(&arc, v(1.0, -2.0, 3.0)), "does not belong");

    // The parabola (t, t²) climbs with the slope 1 at t = 1/2.
    let parabola = Spline {
        degree: 2,
        knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        points: vec![Vec3::ZERO, v(0.5, 0.0, 0.0), v(1.0, 1.0, 0.0)],
        weights: Vec::new(),
    };
    let edge = Segment { curve: Curve::Spline(Arc::new(parabola)), start: 0.0, end: 1.0 };
    near(Joint::on_edge(&edge, v(0.5, 0.25, 0.0)).unwrap().z, v(1.0, 1.0, 0.0).unit().unwrap());
}

/// A block of 10 x 10 x 4 mm with its corner at its origin, and a plate whose top is at z = 8.
#[test]
fn a_block_on_a_plate() {
    let plate = Surface::Plane { frame: Frame { origin: v(0.0, 0.0, 8.0), ..Frame::WORLD } };
    let bottom = Surface::Plane { frame: Frame::WORLD };
    let top = Surface::Plane { frame: Frame { origin: v(0.0, 0.0, 4.0), ..Frame::WORLD } };
    let on_plate = Joint::on_face(&plate, false, v(50.0, 20.0, 8.0)).unwrap();
    // Seen from outside the plate, which has moved to y = 100 meanwhile.
    let parts = [at(0.0, 100.0, 0.0), at(-7.0, -7.0, -7.0)];
    let place = |face: &Surface, reversed: bool, z: f64, flipped: bool, angle: f64, offset: f64| {
        let on_block = Joint::on_face(face, reversed, v(5.0, 5.0, z)).unwrap();
        let joint = Joint::between([0, 1], [on_plate, on_block], flipped, angle, offset, Vec::new()).unwrap();
        poses(&parts, &[0], &[joint]).unwrap()[1]
    };
    // The bottom, whose outside is below, lies on the plate.
    let block = place(&bottom, true, 0.0, false, 0.0, 0.0);
    near(block.point(v(5.0, 5.0, 0.0)), v(50.0, 120.0, 8.0));
    near(block.point(v(10.0, 5.0, 4.0)), v(55.0, 120.0, 12.0));
    // The top on the plate: the block is upside down.
    let block = place(&top, false, 4.0, false, 0.0, 0.0);
    near(block.point(v(10.0, 5.0, 0.0)), v(55.0, 120.0, 12.0));
    near(block.vector(Vec3::Y), -Vec3::Y);
    // Flipped, it hangs below, level with the plate's top.
    let block = place(&top, false, 4.0, true, 0.0, 0.0);
    near(block.point(v(10.0, 5.0, 0.0)), v(55.0, 120.0, 4.0));
    near(block.vector(Vec3::Y), Vec3::Y);
    // A quarter turn, and 2 mm above the plate.
    let block = place(&bottom, true, 0.0, false, FRAC_PI_2, 2.0);
    near(block.point(v(10.0, 5.0, 0.0)), v(50.0, 125.0, 10.0));
}

#[test]
fn a_door_in_its_hinge() {
    // The hinge line of the frame is the edge from (0, 0, 0) up, that of the door the edge at its corner (2, 1).
    let up = |x: f64, y: f64| {
        let curve = Curve::Line { origin: v(x, y, 0.0), direction: Vec3::Z };
        Joint::on_edge(&Segment { curve, start: 0.0, end: 30.0 }, v(x, y, 0.0)).unwrap()
    };
    let frames = [up(0.0, 0.0), up(2.0, 1.0)];
    let motions = Motion::revolute(&frames[0], frames[0].z).unwrap();
    let mut door = Joint::between([0, 1], frames, true, 0.0, 0.0, motions).unwrap();
    door.motions[0].value = FRAC_PI_2;
    let placed = poses(&[Matrix::IDENTITY; 2], &[0], &[door]).unwrap();
    near(placed[1].point(v(2.0, 1.0, 9.0)), v(0.0, 0.0, 9.0));
    near(placed[1].point(v(12.0, 1.0, 9.0)), v(0.0, 10.0, 9.0));
    let bad = Joint::between([0, 1], frames, false, f64::NAN, 0.0, Vec::new());
    refused(bad, "cannot be turned by NaN");
}
