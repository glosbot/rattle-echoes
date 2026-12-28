// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Round bodies that only touch: a plane, each other, or faces with a gap that a join closes.

use body::{Body, Shapes, contact, crossings, cut, join, measure, pieces, section, topology};
use feature::{Axis, End, cone, cuboid, sphere, torus};
use geom::Frame;
use num::{Fault, Vec3};
use std::f64::consts::PI;

/// The plane x = `x`.
fn upright(x: f64) -> Frame {
    Frame::around(Vec3::X * x, Vec3::X).unwrap()
}

/// The sizes of the areas in the planes x = `x`, seen from either side.
fn sizes(shapes: &Shapes, body: &Body, x: f64) -> [Vec<f64>; 2] {
    let plane = upright(x);
    let turned = Frame { y: -plane.y, z: -plane.z, ..plane };
    [plane, turned].map(|plane| section(shapes, body, &plane).unwrap().iter().map(|area| area.size).collect())
}

fn ring(shapes: &mut Shapes, major: f64, minor: f64) -> Body {
    torus(shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, major, minor).unwrap()
}

#[test]
fn a_plane_that_touches_a_round_body_from_outside_cuts_nothing() {
    let mut shapes = Shapes::default();
    let ends = [Vec3::ZERO, Vec3::Z * 20.0].map(|centre| End { centre, radius: 5.0 });
    let ball = sphere(&mut shapes, Vec3::ZERO, 5.0).unwrap();
    let rod = cone(&mut shapes, ends[0], ends[1]).unwrap();
    let ring = ring(&mut shapes, 3.0, 2.0);
    for x in [5.0, -5.0, 5.0 + 1e-7, 5.0005, 5.002, 5.1] {
        for body in [&ball, &rod, &ring] {
            assert_eq!(sizes(&shapes, body, x), [[], []], "{x}");
        }
    }
    // The top of the ball and of the ring, level
    for (body, z) in [(&ball, 5.0), (&ring, 2.0), (&ring, 2.0005)] {
        assert_eq!(section(&shapes, body, &Frame { origin: Vec3::Z * z, ..Frame::WORLD }).unwrap(), [], "{z}");
    }
    // A little farther in there is an area.
    let depth: f64 = 1e-5;
    let half = (2.0 * 5.0 * depth - depth * depth).sqrt();
    for (body, wanted) in [(&ball, PI * half * half), (&rod, 2.0 * half * 20.0)] {
        for found in sizes(&shapes, body, 5.0 - depth) {
            assert!(found.len() == 1 && (found[0] - wanted).abs() < 1e-6 * wanted, "{found:?}, not {wanted}");
        }
    }
}

/// Beside the plane that touches a ring in its hole, the two ovals are apart or have grown together. In that plane they
/// meet in a point where the border crosses itself: an error that says so.
#[test]
fn a_plane_that_touches_the_inner_side_of_a_ring_is_a_limit() {
    let mut shapes = Shapes::default();
    let ring = ring(&mut shapes, 5.0, 2.0);
    let near = |found: &[f64], wanted: &[f64]| {
        found.len() == wanted.len() && found.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-3)
    };
    for found in sizes(&shapes, &ring, 2.999) {
        assert!(near(&found, &[17.6276; 2]), "{found:?}");
    }
    for found in sizes(&shapes, &ring, 3.001) {
        assert!(near(&found, &[35.3356]), "{found:?}");
    }
    let error = section(&shapes, &ring, &upright(3.0)).unwrap_err();
    assert_eq!(error.fault, Fault::Limit, "{error:?}");
    assert!(error.text.contains("touches the inner side of the ring"), "{error:?}");
}

#[test]
fn a_ball_in_a_ring_touches_it_in_one_circle() {
    for (major, minor, place) in
        [(5.0, 2.0, Vec3::X * 5.0), (5.0, 2.0, Vec3::new(3.0, 4.0, 0.0)), (8.0, 1.0, Vec3::Y * 8.0)]
    {
        let mut shapes = Shapes::default();
        let (ring, ball) = (ring(&mut shapes, major, minor), sphere(&mut shapes, place, minor).unwrap());
        let [one, two] = [&ring, &ball].map(|body| topology(&shapes, body).unwrap());
        for (a, b) in [((&ring, &one), (&ball, &two)), ((&ball, &two), (&ring, &one))] {
            let found = crossings(&shapes, a, b).unwrap();
            assert_eq!((found.wires.len(), found.points.len()), (1, 0), "{place:?}");
            assert!(found.wires[0].closed && (found.wires[0].length() - 2.0 * PI * minor).abs() < 1e-6);
        }
    }
}

/// Two cubes with a gap between them along each axis, and the wall that is left when one cube is cut out of another. Where
/// the smaller cube lies on the middle of the other face, the join closes less than the contact counts, but never more.
#[test]
fn faces_touch_where_a_join_closes_the_gap() {
    let gaps =
        [(0.0, true), (5e-7, true), (9e-7, true), (1.5e-6, true), (1.9e-6, true), (2.1e-6, false), (3e-6, false)];
    for (gap, is_closed) in gaps {
        for (way, aside) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().flat_map(|way| [(way, 0.0), (way, 1.0)]) {
            let mut shapes = Shapes::default();
            let mut cube = |origin: Vec3, size: f64| {
                cuboid(&mut shapes, &Frame { origin, ..Frame::WORLD }, Vec3::new(size, size, size)).unwrap()
            };
            let size = 10.0 - 2.0 * aside;
            let one = cube(Vec3::ZERO, 10.0);
            let two = cube(way * ((10.0 + size) / 2.0 + gap), size);
            let count = pieces(&join(&shapes, &[&one, &two]).unwrap()).unwrap().len();
            assert!(count == if is_closed { 1 } else { 2 } || aside > 0.0 && gap > 2.5e-7, "{gap} along {way:?}");
            for (a, b) in [(&one, &two), (&two, &one)] {
                let shared = contact(&shapes, a, b).unwrap();
                let area = if is_closed { measure(&shapes, &shared).unwrap().area } else { 0.0 };
                assert_eq!(shared.mesh.triangles.is_empty(), !is_closed, "{gap} along {way:?}");
                assert!(!is_closed || (area - size * size).abs() < 1e-3, "{area} at {gap} along {way:?}");
            }
        }
        let mut shapes = Shapes::default();
        let [one, moved] = [0.0, gap].map(|x| {
            cuboid(&mut shapes, &Frame { origin: Vec3::X * x, ..Frame::WORLD }, Vec3::new(10.0, 10.0, 10.0)).unwrap()
        });
        assert_eq!(cut(&shapes, &one, &[&moved]).unwrap().mesh.triangles.is_empty(), is_closed, "{gap}");
    }
}
