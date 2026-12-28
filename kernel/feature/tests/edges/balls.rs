// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners where three roundings meet, with volumes and faces worked out by hand.

use crate::parts::*;
use body::{Body, Mesh, Shapes};
use geom::{Frame, Surface};
use num::{Fault, Vec3};
use std::f64::consts::PI;

const SIZE: [f64; 3] = [20.0, 30.0, 10.0];

fn block() -> Part {
    Part::prism(&[rectangle(SIZE[0], SIZE[1])], 0.0, SIZE[2])
}

/// What a ball leaves out along each millimetre of a right-angled edge, and in a corner of three.
fn left_out(radius: f64) -> (f64, f64) {
    ((1.0 - PI / 4.0) * radius.powi(2), (1.0 - PI / 6.0) * radius.powi(3))
}

#[test]
fn one_corner_of_a_box() {
    for radius in [0.1, 1.0, 4.0, 9.0] {
        let mut part = block();
        let corner = part.edges(|p| (p.z == 10.0 && (p.x == 10.0 || p.y == 15.0)) || (p.x == 10.0 && p.y == 15.0));
        assert_eq!(corner.len(), 3);
        let done = part.round(corner, radius);
        let (edge, tip) = left_out(radius);
        let long: f64 = SIZE.iter().map(|size| size - radius).sum();
        close(part.volume() - done.volume(), edge * long + tip);
        assert_eq!(done.round_faces(), [6, 3, 1, 0]);
        // Each rounding has two long borders and an arc at both ends.
        assert_eq!(done.topology.edges.len(), 9 + 3 * 4);
    }
}

#[test]
fn a_box_without_a_sharp_edge() {
    for radius in [0.5, 2.0, 4.999] {
        let mut part = block();
        let all = part.edges(|_| true);
        let done = part.round(all, radius);
        let (edge, tip) = left_out(radius);
        let long: f64 = SIZE.iter().map(|size| 4.0 * (size - 2.0 * radius)).sum();
        close(part.volume() - done.volume(), edge * long + 8.0 * tip);
        assert_eq!(done.round_faces(), [6, 12, 8, 0]);
        assert_eq!(done.topology.edges.len(), 12 * 4);
    }
}

/// Then nothing is left of the short edges, and above each other two balls become one.
#[test]
fn a_radius_of_half_the_height() {
    let mut part = block();
    let all = part.edges(|_| true);
    let done = part.round(all.clone(), 5.0);
    let (edge, tip) = left_out(5.0);
    close(part.volume() - done.volume(), edge * 4.0 * (10.0 + 20.0) + 8.0 * tip);
    assert_eq!(done.round_faces(), [2, 4, 4, 0]);
    assert_eq!(part.try_round(all, 5.1).err().expect("no room").fault, Fault::Refused);

    let mut cube = Part::prism(&[rectangle(10.0, 10.0)], 0.0, 10.0);
    let all = cube.edges(|_| true);
    let ball = cube.round(all, 5.0);
    close(ball.volume(), 4.0 / 3.0 * PI * 125.0);
    assert_eq!(ball.round_faces(), [0, 0, 1, 0]);
}

#[test]
fn a_pocket_whose_inner_edges_get_material() {
    let radius = 1.5;
    let mut part = block();
    let room = prism(&mut part.shapes, &[rectangle(12.0, 16.0)], 4.0, 10.0);
    let mut part = Part::new(part.shapes.clone(), body::cut(&part.shapes, &part.body, &[&room]).unwrap());
    let inner = part.edges(|p| p.x.abs() <= 6.0 && p.y.abs() <= 8.0 && p.z >= 4.0 && p.z < 10.0);
    assert_eq!(inner.len(), 8);
    let done = part.round(inner, radius);
    let (edge, tip) = left_out(radius);
    let long = 4.0 * (6.0 - radius) + 2.0 * (12.0 + 16.0 - 4.0 * radius);
    close(done.volume() - part.volume(), edge * long + 4.0 * tip);
    assert_eq!(done.round_faces(), [11, 8, 4, 0]);
}

/// What a ball reaches that rolls inside of a solid with flat faces is a smaller solid with the ball around each of its
/// points. Its volume follows from the size, the faces and the edges of the smaller one (Steiner).
#[test]
fn a_tetrahedron_without_a_sharp_edge() {
    let (side, radius) = (20.0, 1.7);
    // Four corners of a cube.
    let half = side / 8.0_f64.sqrt();
    let corners = [(1.0, 1.0, 1.0), (1.0, -1.0, -1.0), (-1.0, 1.0, -1.0), (-1.0, -1.0, 1.0)];
    let points = corners.map(|(x, y, z)| Vec3::new(x, y, z) * half);
    let triangles = [[0, 1, 2], [0, 3, 1], [0, 2, 3], [1, 3, 2]];
    let plane = |t: [usize; 3]| {
        let [a, b, c] = t.map(|k| points[k]);
        Surface::Plane { frame: Frame::new(a, (b - a).cross(c - a), b - a).unwrap() }
    };
    let shapes = Shapes { surfaces: triangles.map(plane).to_vec(), ..Shapes::default() };
    let triangles = triangles.map(|t| t.map(|k| k as u32)).to_vec();
    let mesh = Mesh { points: points.to_vec(), triangles, surfaces: vec![0, 1, 2, 3] };
    let mut part = Part::new(shapes, Body { mesh, solid: true });
    let volume = |side: f64| side.powi(3) / 72.0_f64.sqrt();
    close(part.volume(), volume(side));

    let all = part.edges(|_| true);
    assert_eq!(all.len(), 6);
    let done = part.round(all, radius);
    let small = side - radius * 24.0_f64.sqrt();
    let turn = PI - (1.0_f64 / 3.0).acos();
    let faces = 3.0_f64.sqrt() * small.powi(2);
    let wanted =
        volume(small) + faces * radius + 6.0 * small * turn * radius.powi(2) / 2.0 + 4.0 / 3.0 * PI * radius.powi(3);
    close(done.volume(), wanted);
    assert_eq!(done.round_faces(), [4, 6, 4, 0]);
}

#[test]
fn corners_that_have_to_wait() {
    let mut part = block();
    let corner = part.edges(|p| (p.z == 10.0 && (p.x == 10.0 || p.y == 15.0)) || (p.x == 10.0 && p.y == 15.0));
    let fault = |done: num::Result<Part>| done.err().expect("missing").fault;
    // Two large ones and a small one
    let mixed: Vec<_> = corner.iter().zip([1.0, 2.0, 2.0]).map(|(edge, radius)| (vec![*edge], radius)).collect();
    assert_eq!(fault(part.round_all(&mixed)), Fault::Missing);
    // A pin on the top stands in the corner.
    let pin = prism(&mut part.shapes, &[circle(8.6, 13.6, 0.3)], 10.0, 12.0);
    let mut part = Part::new(part.shapes.clone(), body::join(&part.shapes, &[&part.body, &pin]).unwrap());
    let corner = part.edges(|p| (p.z == 10.0 && (p.x == 10.0 || p.y == 15.0)) || (p.x == 10.0 && p.y == 15.0));
    assert_eq!(fault(part.try_round(corner, 3.0)), Fault::Missing);
}
