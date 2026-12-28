// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Numbers that nobody can compute with: sizes without an end, places that are no numbers, and counts that would fill the
//! memory. Each one is an error that comes at once.

use body::{Body, Shapes};
use feature::{Axis, End, Loft, Row, Section, circle, combined, cone, cuboid, loft, rows, sphere, torus};
use geom::{Curve, Frame, Segment};
use num::{Fault, Result, Vec3};

const UPRIGHT: Axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };

fn fault<T>(made: Result<T>) -> Fault {
    made.err().expect("an error").fault
}

#[test]
fn sizes_and_places_are_finite() {
    let shapes = &mut Shapes::default();
    for wrong in [f64::INFINITY, f64::NAN, 1e160, -1e9] {
        let at = Vec3::new(0.0, wrong, 0.0);
        let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
        let made: [Result<Body>; 9] = [
            cuboid(shapes, &Frame::WORLD, Vec3::new(1.0, wrong, 1.0)),
            cuboid(shapes, &Frame { origin: at, ..Frame::WORLD }, Vec3::new(1.0, 1.0, 1.0)),
            sphere(shapes, Vec3::ZERO, wrong),
            sphere(shapes, at, 1.0),
            cone(shapes, end(0.0, 1.0), end(1.0, wrong)),
            cone(shapes, end(0.0, 1.0), end(wrong, 1.0)),
            torus(shapes, &UPRIGHT, wrong, 1.0),
            torus(shapes, &UPRIGHT, 10.0, wrong),
            torus(shapes, &Axis { origin: at, ..UPRIGHT }, 10.0, 1.0),
        ];
        assert_eq!(made.map(fault), [Fault::Argument; 9], "{wrong}");
    }
}

#[test]
fn a_section_of_a_loft_has_a_place() {
    let circle = Curve::Circle { frame: Frame::WORLD, radius: 5.0 };
    let border = [vec![(0, Segment { curve: circle, start: 0.0, end: std::f64::consts::TAU })]];
    let section = |z: f64| Section { place: Frame { origin: Vec3::Z * z, ..Frame::WORLD }, borders: &border };
    let made = |z: f64| {
        let sections = [section(0.0), section(z)];
        loft(
            &mut Shapes::default(),
            &Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true },
        )
    };
    assert!(made(10.0).is_ok());
    assert_eq!(fault(made(f64::NAN)), Fault::Argument);
    assert_eq!(fault(made(f64::INFINITY)), Fault::Argument);
}

#[test]
fn a_box_is_not_turned_inside_out() {
    let size = Vec3::new(10.0, 10.0, 10.0);
    let left = Frame { z: -Vec3::Z, ..Frame::WORLD };
    assert_eq!(fault(cuboid(&mut Shapes::default(), &left, size)), Fault::Argument);
}

/// A ball of 10 m needs some 40 million triangles.
#[test]
fn round_faces_have_a_limit() {
    let shapes = &mut Shapes::default();
    assert_eq!(fault(sphere(shapes, Vec3::ZERO, 10_000.0)), Fault::Limit);
    assert_eq!(fault(torus(shapes, &UPRIGHT, 400_000.0, 100_000.0)), Fault::Limit);
    let ends = [End { centre: Vec3::ZERO, radius: 0.0 }, End { centre: Vec3::Z * 5e8, radius: 5e8 }];
    assert_eq!(fault(cone(shapes, ends[0], ends[1])), Fault::Limit);
    // A pipe of 10 m needs only a few thousand, and a ball of 200 mm not many more
    let ends = [End { centre: Vec3::ZERO, radius: 5_000.0 }, End { centre: Vec3::Z * 9e6, radius: 5_000.0 }];
    assert!(cone(shapes, ends[0], ends[1]).is_ok());
    assert!(sphere(shapes, Vec3::ZERO, 200.0).is_ok());
}

#[test]
fn patterns_have_a_limit() {
    let row = |count| Row { direction: Vec3::X, count, spacing: 10.0, symmetric: false };
    assert_eq!(rows(&row(1000), Some(&row(100))).unwrap().len(), 100_000);
    assert_eq!(fault(rows(&row(u32::MAX), None)), Fault::Limit);
    assert_eq!(fault(rows(&row(1000), Some(&row(101)))), Fault::Limit);
    assert_eq!(fault(circle(&UPRIGHT, u32::MAX, 1.0, false)), Fault::Limit);
    let many = rows(&row(1000), None).unwrap();
    assert_eq!(fault(combined(&many, &many)), Fault::Limit);
}
