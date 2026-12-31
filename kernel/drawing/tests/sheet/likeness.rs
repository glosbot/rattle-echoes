// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether bodies are the same shape.

use body::{Body, Mesh, Shapes};
use drawing::sheet::{Likeness, likeness};
use feature::{Axis, End, cone, cuboid, mirror, moved, turn};
use geom::{Frame, Surface};
use num::{Matrix, Vec3};

fn turned(shapes: &mut Shapes, body: &Body, angle: f64) -> Body {
    let axis = Axis { origin: Vec3::new(3.0, -2.0, 1.0), direction: Vec3::new(1.0, 2.0, 3.0) / 14f64.sqrt() };
    moved(shapes, body, &turn(&axis, angle).unwrap()).unwrap()
}

fn mirrored(shapes: &mut Shapes, body: &Body) -> Body {
    let plane = Frame::around(Vec3::new(40.0, 0.0, 0.0), Vec3::X).unwrap();
    let matrix: Matrix = mirror(&plane).unwrap();
    moved(shapes, body, &matrix).unwrap()
}

/// A corner cut off a box, with edges of these lengths along x, y and z, as in the README of `body`.
fn corner(shapes: &mut Shapes, size: Vec3) -> Body {
    let points = vec![Vec3::ZERO, Vec3::X * size.x, Vec3::Y * size.y, Vec3::Z * size.z];
    let triangles = vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
    let first = shapes.surfaces.len() as u32;
    let plane = |through, normal| Surface::Plane { frame: Frame::around(through, normal).unwrap() };
    let slanted = Vec3::new(1.0 / size.x, 1.0 / size.y, 1.0 / size.z);
    shapes.surfaces.extend([
        plane(Vec3::ZERO, -Vec3::Z),
        plane(Vec3::ZERO, -Vec3::Y),
        plane(Vec3::ZERO, -Vec3::X),
        plane(points[1], slanted),
    ]);
    let surfaces = (first..first + 4).collect();
    Body { mesh: Mesh { points, triangles, surfaces }, solid: true }
}

fn same(shapes: &Shapes, one: &Body, two: &Body) -> Likeness {
    likeness(shapes, one, shapes, two).unwrap()
}

#[test]
fn a_box_moved_and_turned_is_the_same() {
    let mut shapes = Shapes::default();
    let a = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(10.0, 20.0, 30.0)).unwrap();
    let b = turned(&mut shapes, &a, 0.7);
    assert_eq!(same(&shapes, &a, &b), Likeness::Same);
    // A box mirrored is a box
    let c = mirrored(&mut shapes, &a);
    assert_eq!(same(&shapes, &a, &c), Likeness::Same);
}

#[test]
fn other_sizes_differ() {
    let mut shapes = Shapes::default();
    let a = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(10.0, 20.0, 30.0)).unwrap();
    let b = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(10.0, 20.0, 30.01)).unwrap();
    assert_eq!(same(&shapes, &a, &b), Likeness::Different);
    // The same volume, another shape
    let c = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(20.0, 20.0, 15.0)).unwrap();
    assert_eq!(same(&shapes, &a, &c), Likeness::Different);
}

#[test]
fn round_bodies() {
    let mut shapes = Shapes::default();
    let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let rod = cone(&mut shapes, end(0.0, 5.0), end(20.0, 5.0)).unwrap();
    let other = turned(&mut shapes, &rod, 1.1);
    assert_eq!(same(&shapes, &rod, &other), Likeness::Same);
    let taper = cone(&mut shapes, end(0.0, 5.0), end(20.0, 3.0)).unwrap();
    let back = cone(&mut shapes, end(0.0, 3.0), end(20.0, 5.0)).unwrap();
    assert_eq!(same(&shapes, &taper, &back), Likeness::Same);
    assert_eq!(same(&shapes, &rod, &taper), Likeness::Different);
}

#[test]
fn a_left_and_a_right_part_are_told_apart() {
    let mut shapes = Shapes::default();
    // Three different edges at one corner: no mirror plane
    let right = corner(&mut shapes, Vec3::new(10.0, 20.0, 30.0));
    let left = mirrored(&mut shapes, &right);
    assert_eq!(same(&shapes, &right, &left), Likeness::Mirrored);
    let elsewhere = turned(&mut shapes, &left, 2.0);
    assert_eq!(same(&shapes, &right, &elsewhere), Likeness::Mirrored);
    let again = turned(&mut shapes, &right, 2.0);
    assert_eq!(same(&shapes, &right, &again), Likeness::Same);
    assert_eq!(same(&shapes, &right, &right), Likeness::Same);
}

#[test]
fn two_equal_edges_give_a_mirror_plane() {
    let mut shapes = Shapes::default();
    let a = corner(&mut shapes, Vec3::new(10.0, 10.0, 30.0));
    let b = mirrored(&mut shapes, &a);
    assert_eq!(same(&shapes, &a, &b), Likeness::Same);
}

#[test]
fn another_table_of_surfaces_and_an_empty_body() {
    let (mut one, mut two) = (Shapes::default(), Shapes::default());
    let a = cuboid(&mut one, &Frame::WORLD, Vec3::new(1.0, 2.0, 3.0)).unwrap();
    let place = Frame::around(Vec3::new(500.0, 500.0, 500.0), Vec3::new(1.0, 1.0, 1.0)).unwrap();
    let b = cuboid(&mut two, &place, Vec3::new(1.0, 2.0, 3.0)).unwrap();
    assert_eq!(likeness(&one, &a, &two, &b).unwrap(), Likeness::Same);
    let nothing = Body { mesh: Mesh { points: vec![], triangles: vec![], surfaces: vec![] }, solid: true };
    assert!(likeness(&one, &a, &one, &nothing).is_err());
}

#[test]
fn a_box_with_a_hole_off_centre() {
    let mut shapes = Shapes::default();
    let plate = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(40.0, 30.0, 10.0)).unwrap();
    let mut drilled = |x: f64, y: f64| {
        let end = |z: f64| End { centre: Vec3::new(x, y, z), radius: 4.0 };
        let tool = cone(&mut shapes, end(-10.0), end(10.0)).unwrap();
        body::cut(&shapes, &plate, &[&tool]).unwrap()
    };
    let (a, b, c) = (drilled(10.0, 5.0), drilled(-10.0, -5.0), drilled(10.0, 0.0));
    // Turned by half a turn the first is the second
    assert_eq!(same(&shapes, &a, &b), Likeness::Same);
    assert_eq!(same(&shapes, &a, &c), Likeness::Different);
}

#[test]
fn balls_and_their_sizes() {
    let mut shapes = Shapes::default();
    let ball = feature::sphere(&mut shapes, Vec3::ZERO, 5.0).unwrap();
    let other = feature::sphere(&mut shapes, Vec3::new(9.0, 9.0, 9.0), 5.0).unwrap();
    let larger = feature::sphere(&mut shapes, Vec3::ZERO, 5.001).unwrap();
    assert_eq!(same(&shapes, &ball, &other), Likeness::Same);
    assert_eq!(same(&shapes, &ball, &larger), Likeness::Different);
}

#[test]
fn a_surface_body_is_not_a_solid() {
    let mut shapes = Shapes::default();
    let solid = corner(&mut shapes, Vec3::new(10.0, 20.0, 30.0));
    let skin = Body { solid: false, ..solid.clone() };
    assert_eq!(same(&shapes, &solid, &skin), Likeness::Different);
}

#[test]
fn far_from_the_origin() {
    let mut shapes = Shapes::default();
    let a = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(3.0, 5.0, 7.0)).unwrap();
    let place = Frame { origin: Vec3::new(1e5, -2e5, 3e5), ..Frame::WORLD };
    let b = cuboid(&mut shapes, &place, Vec3::new(3.0, 5.0, 7.0)).unwrap();
    assert_eq!(same(&shapes, &a, &b), Likeness::Same);
}

#[test]
fn equal_round_bodies_that_were_made_apart() {
    let mut shapes = Shapes::default();
    // Made along different axes, so their facets differ
    for (radius, length) in [(0.6, 3.0), (5.0, 20.0), (80.0, 10.0)] {
        let mut rod = |from: Vec3, to: Vec3| {
            let end = |centre| End { centre, radius };
            cone(&mut shapes, end(from), end(to)).unwrap()
        };
        let a = rod(Vec3::ZERO, Vec3::Z * length);
        let b =
            rod(Vec3::new(1.0, 2.0, 3.0), Vec3::new(1.0, 2.0, 3.0) + Vec3::new(1.0, 1.0, 1.0) / 3f64.sqrt() * length);
        assert_eq!(same(&shapes, &a, &b), Likeness::Same, "radius {radius}");
    }
}
