// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners where three roundings of different radii meet. The largest one is made first; the other two edges are then
//! joined by an arc around it, along which a ball of their radius runs. All volumes are worked out by hand.

use crate::parts::*;
use crate::rounds::{lost, takes};
use body::{Body, Shapes};
use geom::{Frame, Surface};
use num::{Fault, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};

/// What a ball leaves out along each millimetre of a right-angled edge.
fn section(radius: f64) -> f64 {
    (1.0 - PI / 4.0) * radius * radius
}

/// How far the middle of that area is from each face, for a radius of 1.
const MIDDLE: f64 = (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);

/// One upright edge of the length `high` with the radius `large`, and the two others, together `long` from sharp
/// corner to square end, with `small`. The arc takes the way of the middle of its area.
fn one_large(high: f64, long: f64, large: f64, small: f64) -> f64 {
    let arc = FRAC_PI_2 * (large - MIDDLE * small) * section(small);
    high * section(large) + (long - 2.0 * large) * section(small) + arc
}

fn block() -> Part {
    Part::prism(&[rectangle(20.0, 30.0)], 0.0, 10.0)
}

/// The arc around the large radius when the radius on it grows evenly with the angle, from a to b.
fn growing(large: f64, a: f64, b: f64) -> f64 {
    let square = (a * a + a * b + b * b) / 3.0;
    let cube = (a * a * a + a * a * b + a * b * b + b * b * b) / 4.0;
    (1.0 - PI / 4.0) * FRAC_PI_2 * (large * square - MIDDLE * cube)
}

/// The three edges of the corner at (10, 15, 10): the upright one, the one along x and the one along y.
fn corner(part: &Part) -> [Vec<u32>; 3] {
    let upright = part.edges(|p| p.x == 10.0 && p.y == 15.0);
    let along_x = part.edges(|p| p.z == 10.0 && p.y == 15.0);
    let along_y = part.edges(|p| p.z == 10.0 && p.x == 10.0);
    assert_eq!((upright.len(), along_x.len(), along_y.len()), (1, 1, 1));
    [upright, along_x, along_y]
}

/// How many faces are planes, cylinders, spheres, tori and splines.
fn kinds(part: &Part) -> [usize; 5] {
    let mut count = [0; 5];
    for face in &part.topology.faces {
        let kind = match part.shapes.surfaces[face.surface as usize] {
            Surface::Plane { .. } => 0,
            Surface::Cylinder { .. } => 1,
            Surface::Sphere { .. } => 2,
            Surface::Torus { .. } => 3,
            Surface::Spline(_) => 4,
            ref other => panic!("{other:?}"),
        };
        count[kind] += 1;
    }
    count
}

/// Every torus has the ring `major` and the tube `minor`.
#[track_caller]
fn rings(part: &Part, major: f64, minor: f64) {
    for face in &part.topology.faces {
        if let Surface::Torus { major: ring, minor: tube, .. } = part.shapes.surfaces[face.surface as usize] {
            assert!((ring - major).abs() < 1e-9 && (tube - minor).abs() < 1e-9, "{ring}, {tube}");
        }
    }
}

#[test]
fn one_large_and_two_small() {
    // First the formula itself, against a number that was given beforehand.
    assert!((one_large(10.0, 50.0, 2.0, 1.0) - 19.054653).abs() < 1e-6);
    for (large, small) in [(2.0, 1.0), (3.0, 0.5), (9.0, 4.0)] {
        let mut part = block();
        let [upright, along_x, along_y] = corner(&part);
        let done = part.round_all(&[(upright, large), ([along_x, along_y].concat(), small)]).unwrap();
        takes(&part, &done, one_large(10.0, 50.0, large, small));
        assert_eq!(done.round_faces(), [6, 3, 0, 1], "{large} and {small}");
        rings(&done, large - small, small);
    }
}

#[test]
fn any_of_the_three_edges_can_be_the_large_one() {
    // Which edge is large, its length, and the sum of the other two lengths.
    for (large_one, high, long) in [(1, 20.0, 40.0), (2, 30.0, 30.0)] {
        let mut part = block();
        let mut edges = corner(&part).to_vec();
        let large = edges.remove(large_one);
        let done = part.round_all(&[(large, 2.0), (edges.concat(), 1.0)]).unwrap();
        takes(&part, &done, one_large(high, long, 2.0, 1.0));
        assert_eq!(done.round_faces(), [6, 3, 0, 1], "edge {large_one}");
        rings(&done, 1.0, 1.0);
    }
}

#[test]
fn the_inner_corners_of_a_pocket() {
    let mut part = block();
    let room = prism(&mut part.shapes, &[rectangle(12.0, 16.0)], 4.0, 10.0);
    let mut part = Part::new(part.shapes.clone(), body::cut(&part.shapes, &part.body, &[&room]).unwrap());
    let upright = part.edges(|p| p.x.abs() == 6.0 && p.y.abs() == 8.0 && (p.z - 7.0).abs() < 1e-9);
    let floor = part.edges(|p| p.z == 4.0 && p.x.abs() <= 6.0 && p.y.abs() <= 8.0);
    assert_eq!((upright.len(), floor.len()), (4, 4));
    let done = part.round_all(&[(upright, 2.0), (floor, 1.0)]).unwrap();
    // Material is added: in the upright corners, 6 mm high, and along the floor, around the pocket with its round
    // corners, whose radius there is that of the upright roundings.
    let size = |s: f64| (12.0 - 2.0 * s) * (16.0 - 2.0 * s) - (4.0 - PI) * (2.0 - s).powi(2);
    takes(&part, &done, -(4.0 * 6.0 * section(2.0) + lost(1.0, size)));
    assert_eq!(done.round_faces(), [11, 8, 0, 4]);
    rings(&done, 1.0, 1.0);
}

fn twelve_edges(part: &Part) -> (Vec<u32>, Vec<u32>) {
    let upright = part.edges(|p| p.z == 5.0);
    let rims = part.edges(|p| p.z == 0.0 || p.z == 10.0);
    assert_eq!((upright.len(), rims.len()), (4, 8));
    (upright, rims)
}

#[test]
fn a_box_with_round_uprights_and_smaller_rims() {
    let mut part = block();
    let (upright, rims) = twelve_edges(&part);
    let done = part.round_all(&[(upright, 2.0), (rims, 1.0)]).unwrap();
    let size = |s: f64| (20.0 - 2.0 * s) * (30.0 - 2.0 * s) - (4.0 - PI) * (2.0 - s).powi(2);
    takes(&part, &done, 4.0 * 10.0 * section(2.0) + 2.0 * lost(1.0, size));
    assert_eq!(done.round_faces(), [6, 12, 0, 8]);
    rings(&done, 1.0, 1.0);
}

/// The same made in two calls: the large roundings first, then the chains of the small ones. This is our own code on
/// both sides and no proof alone.
#[test]
fn the_same_as_in_two_steps() {
    let mut part = block();
    let [upright, along_x, along_y] = corner(&part);
    let small = [along_x, along_y].concat();
    let once = part.round_all(&[(upright.clone(), 2.0), (small, 1.0)]).unwrap();
    let mut first = part.round(upright, 2.0);
    // The two edges and the arc between them.
    let chain = first.edges(|p| p.z == 10.0 && (p.x > 9.0 || p.y > 14.0));
    assert_eq!(chain.len(), 3);
    let twice = first.round(chain, 1.0);
    close(once.volume(), twice.volume());
    assert_eq!(once.round_faces(), twice.round_faces());

    let (upright, rims) = twelve_edges(&part);
    let once = part.round_all(&[(upright.clone(), 2.0), (rims, 1.0)]).unwrap();
    let mut first = part.round(upright, 2.0);
    let chains = first.edges(|p| p.z == 0.0 || p.z == 10.0);
    assert_eq!(chains.len(), 16);
    let twice = first.round(chains, 1.0);
    close(once.volume(), twice.volume());
    assert_eq!(once.round_faces(), twice.round_faces());
}

#[test]
fn tilted_in_space() {
    let place = Frame::new(v(100.0, -50.0, 20.0), v(1.0, 2.0, 3.0), v(1.0, 1.0, -1.0)).unwrap();
    let mut shapes = Shapes::default();
    let body: Body = placed(&mut shapes, place, &[rectangle(20.0, 30.0)], 0.0, 10.0);
    let mut part = Part::new(shapes, body);
    let near = |got: f64, wanted: f64| (got - wanted).abs() < 1e-6;
    let local = |p: Vec3| place.local(p);
    let upright = part.edges(|p| near(local(p).x, 10.0) && near(local(p).y, 15.0));
    let rims = part.edges(|p| near(local(p).z, 10.0) && (near(local(p).x, 10.0) || near(local(p).y, 15.0)));
    assert_eq!((upright.len(), rims.len()), (1, 2));
    let done = part.round_all(&[(upright, 2.0), (rims, 1.0)]).unwrap();
    takes(&part, &done, one_large(10.0, 50.0, 2.0, 1.0));
    assert_eq!(done.round_faces(), [6, 3, 0, 1]);
    rings(&done, 1.0, 1.0);
}

/// A prism over a triangle with a corner of about 59 degrees at (0, 0).
#[test]
fn a_corner_that_is_not_square() {
    let (large, small): (f64, f64) = (3.0, 1.0);
    let mut part = Part::prism(&[polygon(&[(0.0, 0.0), (30.0, 0.0), (12.0, 20.0)])], 0.0, 10.0);
    let upright = part.edges(|p| p.x == 0.0 && p.y == 0.0);
    let rims = part.edges(|p| p.z == 10.0 && (p.y == 0.0 || (p.x - 6.0).abs() < 1e-9));
    assert_eq!((upright.len(), rims.len()), (1, 2));
    let angle = 20.0_f64.atan2(12.0);
    // For each mm of the upright edge, and for each square millimetre of the radius, what its rounding takes away.
    let wedge = 1.0 / (angle / 2.0).tan() - (PI - angle) / 2.0;
    // The top face, of 300 mm², with its two sides from the corner moved inwards by s and the third one where it is:
    // it stays of the same shape. The ball of the upright edge has taken the corner.
    let sides = 30.0 + 544.0_f64.sqrt();
    let size = |s: f64| 300.0 * (1.0 - s * sides / 600.0).powi(2) - (large - s).powi(2) * wedge;
    let done = part.round_all(&[(upright, large), (rims, small)]).unwrap();
    takes(&part, &done, 10.0 * large * large * wedge + lost(small, size));
    assert_eq!(done.round_faces(), [5, 3, 0, 1]);
    rings(&done, large - small, small);
}

/// One edge is the large one at its first end, beside radii of 1, and one of the two smaller ones at the other end,
/// beside a radius of 3.
#[test]
fn an_edge_that_waits_and_is_waited_for() {
    let mut part = block();
    let upright = |x: f64| move |p: Vec3| p.x == x && p.y == 15.0;
    let [first, other] = [10.0, -10.0].map(|x| part.edges(upright(x)));
    let between = part.edges(|p| p.z == 10.0 && p.y == 15.0);
    let [beside, last] = [10.0, -10.0].map(|x| part.edges(|p| p.z == 10.0 && p.x == x));
    let done = part.round_all(&[(other, 1.0), (last, 1.0), (between, 2.0), (first, 3.0), (beside, 2.0)]).unwrap();
    let arc = |large: f64, small: f64| FRAC_PI_2 * (large - MIDDLE * small) * section(small);
    let third = 10.0 * section(3.0) + (17.0 + 27.0) * section(2.0) + arc(3.0, 2.0);
    takes(&part, &done, third + (8.0 + 28.0) * section(1.0) + arc(2.0, 1.0));
    assert_eq!(done.round_faces(), [6, 5, 0, 2]);
}

#[test]
fn three_different_radii() {
    // The formula itself, against a number that was given beforehand.
    assert!((growing(2.0, 1.0, 1.5) - 0.914524).abs() < 1e-6);
    let mut part = block();
    let [upright, along_x, along_y] = corner(&part);
    let done = part.round_all(&[(upright, 2.0), (along_x, 1.0), (along_y, 1.5)]).unwrap();
    let straight = 18.0 * section(1.0) + 28.0 * section(1.5);
    takes(&part, &done, 10.0 * section(2.0) + straight + growing(2.0, 1.0, 1.5));
    // The arc is a spline surface.
    assert_eq!(kinds(&done), [6, 3, 0, 0, 1]);
}

#[test]
fn a_box_with_three_radii() {
    let mut part = block();
    let upright = part.edges(|p| p.z == 5.0);
    let along_x = part.edges(|p| p.y.abs() == 15.0 && (p.z == 0.0 || p.z == 10.0));
    let along_y = part.edges(|p| p.x.abs() == 10.0 && (p.z == 0.0 || p.z == 10.0));
    assert_eq!((upright.len(), along_x.len(), along_y.len()), (4, 4, 4));
    let done = part.round_all(&[(upright, 2.0), (along_x, 1.0), (along_y, 1.5)]).unwrap();
    // Above and below: two straight pieces of each kind and four arcs.
    let rim = 2.0 * 16.0 * section(1.0) + 2.0 * 26.0 * section(1.5) + 4.0 * growing(2.0, 1.0, 1.5);
    takes(&part, &done, 4.0 * 10.0 * section(2.0) + 2.0 * rim);
    assert_eq!(kinds(&done), [6, 12, 0, 0, 8]);
}

#[test]
fn two_equal_large_ones_and_a_small_one_are_missing() {
    for small_one in 0..3 {
        let mut part = block();
        let mut edges = corner(&part).to_vec();
        let small = edges.remove(small_one);
        let error = part.round_all(&[(edges.concat(), 2.0), (small, 1.0)]).err().expect("missing");
        assert_eq!(error.fault, Fault::Missing);
        assert!(error.text.contains("the two largest are equal"), "{}", error.text);
    }
}
