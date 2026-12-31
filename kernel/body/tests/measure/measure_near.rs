// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which faces of two bodies come near each other, against hand-worked sizes.

use crate::measure_clash::{ball, block, rod, shift};
use crate::shapes::v;
use body::measure::{FaceGap, faces_within};
use body::{Body, Mesh, Shapes, cut, topology};
use num::{Fault, Matrix, Vec3};
use std::f64::consts::PI;

const HERE: Matrix = Matrix::IDENTITY;

/// The number of the face of a body whose centre is nearest to a place.
fn face_at(shapes: &Shapes, body: &Body, p: Vec3) -> usize {
    let faces = topology(shapes, body).unwrap().faces;
    let nearest =
        (0..faces.len()).min_by(|&a, &b| (faces[a].centre - p).length().total_cmp(&(faces[b].centre - p).length()));
    nearest.unwrap()
}

fn pairs(found: &[FaceGap]) -> Vec<[usize; 2]> {
    found.iter().map(|f| f.faces).collect()
}

#[test]
fn two_blocks_side_by_side() {
    let mut shapes = Shapes::default();
    let one = block(&mut shapes, Vec3::ZERO, v(10.0, 10.0, 10.0));
    let two = block(&mut shapes, v(10.5, 2.0, 2.0), v(5.0, 6.0, 6.0));
    let found = faces_within(&shapes, (&one, HERE), (&two, HERE), 0.6).unwrap();
    let right = face_at(&shapes, &one, v(10.0, 5.0, 5.0));
    // The right face of the first and five faces of the second: its left one and the four beside it.
    let aims = [v(10.5, 5.0, 5.0), v(13.0, 2.0, 5.0), v(13.0, 8.0, 5.0), v(13.0, 5.0, 2.0), v(13.0, 5.0, 8.0)];
    let mut wanted: Vec<_> = aims.iter().map(|&p| [right, face_at(&shapes, &two, p)]).collect();
    wanted.sort_unstable();
    assert_eq!(pairs(&found), wanted);
    for f in &found {
        assert!((f.gap.distance - 0.5).abs() < 1e-9, "{f:?}");
        assert!((f.gap.points[0].x - 10.0).abs() < 1e-9 && (f.gap.points[1].x - 10.5).abs() < 1e-9, "{f:?}");
    }
    assert!(faces_within(&shapes, (&one, HERE), (&two, HERE), 0.49).unwrap().is_empty());
}

#[test]
fn a_shaft_and_its_bore() {
    let mut shapes = Shapes::default();
    let outer = rod(&mut shapes, Vec3::ZERO, v(0.0, 0.0, 10.0), 9.0);
    let hole = rod(&mut shapes, v(0.0, 0.0, -1.0), v(0.0, 0.0, 11.0), 5.02);
    let bearing = cut(&shapes, &outer, &[&hole]).unwrap();
    let shaft = rod(&mut shapes, v(0.0, 0.0, -5.0), v(0.0, 0.0, 15.0), 5.0);
    let found = faces_within(&shapes, (&bearing, HERE), (&shaft, HERE), 0.05).unwrap();
    // The bore, and the two ends of the bearing with their inner rims: all with the wall of the shaft.
    let wall = face_at(&shapes, &shaft, v(0.0, 0.0, 5.0));
    assert_eq!(found.len(), 3, "{found:?}");
    for f in &found {
        assert!(f.faces[1] == wall && (f.gap.distance - 0.02).abs() < 1e-7, "{f:?}");
        let [p, q] = f.gap.points;
        assert!((p.x.hypot(p.y) - 5.02).abs() < 1e-7 && (q.x.hypot(q.y) - 5.0).abs() < 1e-7, "{f:?}");
    }
}

#[test]
fn crossing_bodies_have_faces_at_no_distance() {
    let mut shapes = Shapes::default();
    let one = block(&mut shapes, Vec3::ZERO, v(10.0, 10.0, 10.0));
    let two = ball(&mut shapes, 3.0);
    let found = faces_within(&shapes, (&one, HERE), (&two, shift(10.0, 5.0, 5.0)), 0.1).unwrap();
    let right = face_at(&shapes, &one, v(10.0, 5.0, 5.0));
    assert_eq!(pairs(&found), [[right, 0]]);
    assert_eq!(found[0].gap.distance, 0.0);
}

#[test]
fn a_ball_inside_is_not_near_any_face() {
    let mut shapes = Shapes::default();
    let one = block(&mut shapes, Vec3::ZERO, v(20.0, 20.0, 20.0));
    let two = ball(&mut shapes, 2.0);
    let place = shift(10.0, 10.0, 10.0);
    assert!(faces_within(&shapes, (&one, HERE), (&two, place), 7.9).unwrap().is_empty());
    let found = faces_within(&shapes, (&one, HERE), (&two, place), 8.1).unwrap();
    assert_eq!(found.len(), 6);
    assert!(found.iter().all(|f| (f.gap.distance - 8.0).abs() < 1e-7), "{found:?}");
}

#[test]
fn sheets_are_taken_too() {
    let mut shapes = Shapes::default();
    let cube = block(&mut shapes, Vec3::ZERO, v(4.0, 4.0, 4.0));
    let open = Body { mesh: cube.mesh.clone(), solid: false };
    let found = faces_within(&shapes, (&open, HERE), (&cube, shift(0.0, 0.0, 4.2)), 0.25).unwrap();
    assert!(found.iter().any(|f| (f.gap.distance - 0.2).abs() < 1e-9), "{found:?}");
}

#[test]
fn a_mirrored_copy_and_a_place_far_away() {
    let mut shapes = Shapes::default();
    let cube = block(&mut shapes, v(1.0, 0.0, 0.0), v(4.0, 4.0, 4.0));
    let mirrored = Matrix { x: -Vec3::X, y: Vec3::Y, z: Vec3::Z, origin: Vec3::ZERO };
    // The mirror image lies from x = -5 to -1, 2 mm from the cube.
    let found = faces_within(&shapes, (&cube, HERE), (&cube, mirrored), 2.1).unwrap();
    assert!(!found.is_empty() && found.iter().all(|f| (f.gap.distance - 2.0).abs() < 1e-9), "{found:?}");
    let far = |m: Matrix| Matrix { origin: m.origin + v(1e6, 1e6, 0.0), ..m };
    let again = faces_within(&shapes, (&cube, far(HERE)), (&cube, far(mirrored)), 2.1).unwrap();
    assert_eq!(pairs(&again), pairs(&found));
    let rest = faces_within(&shapes, (&cube, HERE), (&cube, shift(100.0, 0.0, 0.0)), 2.1).unwrap();
    assert!(rest.is_empty());
}

#[test]
fn a_tiny_ball_over_a_huge_plate() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::ZERO, v(3000.0, 3000.0, 5.0));
    let marble = ball(&mut shapes, 0.1);
    let found = faces_within(&shapes, (&plate, HERE), (&marble, shift(100.0, 200.0, 5.15)), 0.1).unwrap();
    let [only] = found[..] else { panic!("{found:?}") };
    assert!((only.gap.distance - 0.05).abs() < 1e-7, "{only:?}");
    assert!((only.gap.points[0] - v(100.0, 200.0, 5.0)).length() < 1e-4, "{only:?}");
}

#[test]
fn a_ring_around_a_rod() {
    let mut shapes = Shapes::default();
    let ring = crate::measure_clash::ring(&mut shapes, Vec3::Z, 8.0, 1.0);
    let post = rod(&mut shapes, v(0.0, 0.0, -5.0), v(0.0, 0.0, 5.0), 6.0);
    let found = faces_within(&shapes, (&ring, HERE), (&post, HERE), 1.5).unwrap();
    let [only] = found[..] else { panic!("{found:?}") };
    assert!((only.gap.distance - 1.0).abs() < 1e-7, "{only:?}");
    let [p, q] = only.gap.points;
    assert!((p.x.hypot(p.y) - 7.0).abs() < 1e-6 && (q.x.hypot(q.y) - 6.0).abs() < 1e-6, "{only:?} {}", PI);
}

#[test]
fn wrong_input_is_refused() {
    let mut shapes = Shapes::default();
    let cube = block(&mut shapes, Vec3::ZERO, v(1.0, 1.0, 1.0));
    let fault = |b: &Body, place: Matrix, reach: f64| {
        faces_within(&shapes, (&cube, HERE), (b, place), reach).unwrap_err().fault
    };
    for reach in [f64::NAN, -0.1, f64::INFINITY] {
        assert_eq!(fault(&cube, HERE, reach), Fault::Argument);
    }
    let empty = Body { mesh: Mesh::default(), solid: true };
    assert_eq!(fault(&empty, HERE, 1.0), Fault::Refused);
    let larger = Matrix { x: Vec3::X * 2.0, y: Vec3::Y * 2.0, z: Vec3::Z * 2.0, origin: Vec3::ZERO };
    assert_eq!(fault(&cube, larger, 1.0), Fault::Refused);
    assert_eq!(fault(&cube, shift(f64::INFINITY, 0.0, 0.0), 1.0), Fault::Refused);
}

#[test]
fn two_balls_just_within_and_just_beyond() {
    let mut shapes = Shapes::default();
    let marble = ball(&mut shapes, 3.0);
    // The exact gap is 0.5 mm, which the facets alone would miss by some thousandths.
    let place = shift(6.5, 0.0, 0.0);
    let found = faces_within(&shapes, (&marble, HERE), (&marble, place), 0.500_01).unwrap();
    assert_eq!(pairs(&found), [[0, 0]]);
    assert!((found[0].gap.distance - 0.5).abs() < 1e-7, "{found:?}");
    assert!(faces_within(&shapes, (&marble, HERE), (&marble, place), 0.499_99).unwrap().is_empty());
}
