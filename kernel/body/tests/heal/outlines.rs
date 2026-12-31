// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Order and direction of the sides, gaps, seams, ways out and back, and outlines that cross.

use crate::good::*;
use crate::harm::{apart, edge, ring, rings, turn};
use body::exact::{Body, Loop, Side};
use body::heal::{Healed, Kind, Limits, heal, look};
use body::{Shapes, measure};
use geom::{Frame, Surface};
use num::Vec3;

fn flat(outlines: &[Vec<geom::Segment>]) -> Body {
    sheet(Surface::Plane { frame: Frame::WORLD }, outlines)
}

/// Repairs a sheet and gives its area, the number of its faces and the answer.
fn area(sheet: &Body, reach: f64) -> (f64, usize, Healed) {
    let mut shapes = Shapes::default();
    let healed = heal(&mut shapes, sheet, &limits(reach)).unwrap();
    assert!(healed.left.is_empty(), "{:?}", healed.left);
    let area = healed.parts.iter().map(|part| measure(&shapes, &part.body).unwrap().area).sum();
    let faces = healed.parts.iter().map(|part| part.faces.faces.len()).sum();
    (area, faces, healed)
}

#[test]
fn sides_in_a_wrong_order() {
    for (name, good) in all() {
        let mut broken = good.clone();
        let mut harmed = 0;
        for face in 0..good.faces.len() {
            for (number, sides) in rings(&good, face).into_iter().enumerate() {
                if sides > 3 {
                    ring(&mut broken, face, number).swap(0, 1);
                    harmed += 1;
                }
            }
        }
        assert!(harmed > 0);
        let found = look(&broken, &limits(0.01)).unwrap();
        assert_eq!(found.iter().filter(|fault| fault.kind == Kind::Order).count(), harmed, "{name}: {found:?}");
        assert_eq!(count(&back(name, &broken, &good, 0.01), Kind::Order), harmed, "{name}");
    }
}

#[test]
fn single_sides_that_run_backwards() {
    for (name, good) in all() {
        let mut broken = good.clone();
        for face in 0..good.faces.len() {
            for (number, sides) in rings(&good, face).into_iter().enumerate() {
                if sides > 2 {
                    let side = &mut ring(&mut broken, face, number)[sides / 2];
                    side.forward = !side.forward;
                }
            }
        }
        let healed = back(name, &broken, &good, 0.01);
        assert!(count(&healed, Kind::Order) > 0, "{name}: {:?}", healed.changes);
    }
}

/// Each outline by itself runs the wrong way: outer ones, holes, and those around a cylinder.
#[test]
fn outlines_that_run_backwards() {
    for (name, good) in all() {
        for face in 0..good.faces.len() {
            if matches!(good.faces[face].surface, Surface::Sphere { .. } | Surface::Torus { .. }) {
                continue;
            }
            for number in 0..rings(&good, face).len() {
                let mut broken = good.clone();
                turn(ring(&mut broken, face, number));
                let found = look(&broken, &limits(0.01)).unwrap();
                assert!(found.iter().any(|fault| fault.kind == Kind::Direction), "{name} {face} {number}: {found:?}");
                let healed = back(&format!("{name}, face {face}, outline {number}"), &broken, &good, 0.01);
                assert_eq!(count(&healed, Kind::Direction), 1, "{:?}", healed.changes);
            }
        }
    }
}

/// Every side ends 0.02 mm before its corner, so each corner of an outline is open by 0.02 times the root of two.
#[test]
fn sides_that_do_not_meet() {
    let good = block();
    let mut broken = apart(&good);
    let count_before = broken.edges.len();
    for number in 0..count_before {
        let curve = &mut broken.edges[number].curve;
        let sign = if curve.end > curve.start { 1.0 } else { -1.0 };
        (curve.start, curve.end) = (curve.start + 0.02 * sign, curve.end - 0.02 * sign);
        let curve = curve.clone();
        let first = broken.corners.len() as u32;
        broken.corners.extend([curve.start_point(), curve.end_point()]);
        (broken.edges[number].start, broken.edges[number].end) = (first, first + 1);
    }
    let found = look(&broken, &limits(0.01)).unwrap();
    let open: Vec<f64> = found.iter().filter(|f| f.kind == Kind::Open).map(|f| f.size).collect();
    assert_eq!(open.len(), 6, "{found:?}");
    assert!(open.iter().all(|size| (size - 0.02 * 2f64.sqrt()).abs() < 1e-9), "{open:?}");
    let healed = back("block", &broken, &good, 0.05);
    assert_eq!(count(&healed, Kind::Open), 24);
}

/// A side is missing in one face, and its neighbour has it.
#[test]
fn a_side_that_only_the_neighbour_has() {
    for (name, good) in [("block", block()), ("bracket", bracket()), ("wave", wave())] {
        for face in 0..good.faces.len() {
            let sides = rings(&good, face)[0];
            if sides < 3 || !matches!(good.faces[face].surface, Surface::Plane { .. }) {
                continue;
            }
            let mut broken = apart(&good);
            ring(&mut broken, face, 0).remove(1);
            let healed = back(&format!("{name}, face {face}"), &broken, &good, 0.01);
            assert_eq!(count(&healed, Kind::Open), 1, "{:?}", healed.changes);
        }
    }
}

#[test]
fn a_seam_that_is_there_once_or_not_at_all() {
    let good = pin();
    for (once, reach) in [(true, 0.01), (false, 0.01)] {
        let mut broken = good.clone();
        let mut harmed = 0;
        for face in 0..good.faces.len() {
            if !matches!(good.faces[face].surface, Surface::Cylinder { .. }) {
                continue;
            }
            for number in 0..rings(&good, face).len() {
                let sides = ring(&mut broken, face, number).clone();
                let twice = |side: &Side| sides.iter().filter(|other| other.edge == side.edge).count() == 2;
                let Some(i) = sides.iter().position(twice) else { continue };
                let j = i + 1 + sides[i + 1..].iter().position(|other| other.edge == sides[i].edge).unwrap();
                harmed += 1;
                if once {
                    ring(&mut broken, face, number).remove(j);
                    continue;
                }
                let inner = sides[i + 1..j].to_vec();
                let outer: Vec<Side> = sides[j + 1..].iter().chain(&sides[..i]).copied().collect();
                *ring(&mut broken, face, number) = inner;
                broken.faces[face].loops.push(Loop::Edges(outer));
            }
        }
        assert!(harmed > 0);
        let healed = back("pin", &broken, &good, reach);
        assert_eq!(count(&healed, Kind::Seam), harmed, "once {once}: {:?}", healed.changes);
    }
}

/// Circles that stop short of their beginning by 0.04 mm: one alone, and those of a round bar.
#[test]
fn circles_that_do_not_come_around() {
    let short = |radius: f64, z: f64| {
        let mut circle = circle(v(0.0, 0.0, z), radius, false);
        let part = 0.02 / radius;
        (circle[0].start, circle[0].end) = (part, std::f64::consts::TAU - part);
        circle
    };
    let (own, faces, healed) = area(&flat(&[short(12.0, 0.0)]), 0.1);
    assert!((own - 144.0 * std::f64::consts::PI).abs() < 1e-9, "{own}");
    assert_eq!((faces, count(&healed, Kind::Open)), (1, 1), "{:?}", healed.changes);
    let mut shapes = Shapes::default();
    let end = |z: f64| feature::End { centre: v(0.0, 0.0, z), radius: 12.0 };
    let bar = feature::cone(&mut shapes, end(0.0), end(20.0)).unwrap();
    let good = faces_of(&shapes, &bar);
    let mut broken = apart(&good);
    for number in 0..broken.edges.len() {
        let edge = &mut broken.edges[number];
        if matches!(edge.curve.curve, geom::Curve::Circle { .. }) {
            let sign = (edge.curve.end - edge.curve.start).signum();
            (edge.curve.start, edge.curve.end) =
                (edge.curve.start + sign * 0.02 / 12.0, edge.curve.end - sign * 0.02 / 12.0);
        }
    }
    back("bar", &broken, &good, 0.1);
}

#[test]
fn a_way_out_and_back() {
    let good = block();
    let mut broken = apart(&good);
    let top = facing(&good, Vec3::Z);
    let first = ring(&mut broken, top, 0)[0];
    let from =
        if first.forward { broken.edges[first.edge as usize].start } else { broken.edges[first.edge as usize].end };
    let p = broken.corners[from as usize];
    let tip = v(3.0, 4.0, p.z);
    broken.corners.push(tip);
    let end = broken.corners.len() as u32 - 1;
    let new = edge(&mut broken, line(p, tip), from, end);
    ring(&mut broken, top, 0).splice(0..0, [Side { edge: new, forward: true }, Side { edge: new, forward: false }]);
    let healed = back("block", &broken, &good, 0.01);
    assert_eq!(count(&healed, Kind::Tail), 1);
    let tail = healed.changes.iter().find(|change| change.finding.kind == Kind::Tail).unwrap();
    assert!((tail.finding.size - (p - tip).length()).abs() < 1e-9);
}

/// A side goes past its corner by 0.03 mm, and the next one begins as far below it: a small loop beside the corner.
#[test]
fn a_loop_beside_a_corner() {
    let [a, b, c, d] = [v(0.0, 0.0, 0.0), v(20.0, 0.0, 0.0), v(20.0, 30.0, 0.0), v(0.0, 30.0, 0.0)];
    let outline = polygon(&[a, b + v(0.03, 0.0, 0.0), b - v(0.0, 0.03, 0.0), c, d]);
    let broken = flat(&[outline]);
    let found = look(&broken, &limits(0.05)).unwrap();
    assert!(found.iter().any(|f| f.kind == Kind::Crossing && (f.place - b).length() < 1e-9), "{found:?}");
    let (area, faces, healed) = area(&broken, 0.05);
    assert!((area - 600.0).abs() < 1e-9, "{area}");
    assert_eq!((faces, count(&healed, Kind::Crossing)), (1, 1));
    assert_eq!(rings(&healed.parts[0].faces, 0), [4]);
}

/// The outline 0,0 - 20,20 - 20,0 - 0,20 is two triangles with the tip in 10,10, each 20 wide and 10 high.
#[test]
fn an_outline_like_an_eight() {
    let points = [v(0.0, 0.0, 0.0), v(20.0, 20.0, 0.0), v(20.0, 0.0, 0.0), v(0.0, 20.0, 0.0)];
    let (area, faces, healed) = area(&flat(&[polygon(&points)]), 0.01);
    assert!((area - 200.0).abs() < 1e-9, "{area}");
    assert_eq!((faces, count(&healed, Kind::Crossing)), (2, 1), "{:?}", healed.changes);
}

/// What cannot be repaired without another shape is named with its place: a hole that touches the edge of its plate, and
/// a pocket that is deeper than its block.
#[test]
fn what_stays_is_named() {
    let square = polygon(&[v(0.0, 0.0, 0.0), v(40.0, 0.0, 0.0), v(40.0, 30.0, 0.0), v(0.0, 30.0, 0.0)]);
    let sheet = flat(&[square, circle(v(20.0, 5.0, 0.0), 5.0, true)]);
    let healed = heal(&mut Shapes::default(), &sheet, &Limits::car_industry(0.05)).unwrap();
    let [fault] = &healed.left[..] else { panic!("{:?}", healed.left) };
    assert_eq!(fault.kind, Kind::Near);
    assert!((fault.place - v(20.0, 0.0, 0.0)).length() < 0.4, "{fault}");

    // A block of 20 x 20 x 10, and in its top a pocket of 8 x 8 that is 15 deep
    let corners = |a: f64, b: f64, z: f64| [v(a, a, z), v(b, a, z), v(b, b, z), v(a, b, z)];
    let mut body = crate::broken::holed(&corners(0.0, 20.0, 0.0), &[], 10.0);
    let backwards = |mut ring: [Vec3; 4]| {
        ring.reverse();
        polygon(&ring)
    };
    let level = |z: f64| Surface::Plane { frame: Frame { origin: v(0.0, 0.0, z), ..Frame::WORLD } };
    body.faces.remove(1);
    add_face(&mut body, level(10.0), false, &[polygon(&corners(0.0, 20.0, 10.0)), backwards(corners(6.0, 14.0, 10.0))]);
    add_face(&mut body, level(-5.0), false, &[polygon(&corners(6.0, 14.0, -5.0))]);
    let (low, high) = (corners(6.0, 14.0, -5.0), corners(6.0, 14.0, 10.0));
    for i in 0..4 {
        let k = (i + 1) % 4;
        let frame = Frame::around(low[i], (high[i] - low[i]).cross(low[k] - low[i])).unwrap();
        add_face(&mut body, Surface::Plane { frame }, false, &[polygon(&[low[k], low[i], high[i], high[k]])]);
    }
    let healed = heal(&mut Shapes::default(), &body, &Limits::car_industry(0.05)).unwrap();
    assert_eq!(healed.parts.len(), 1);
    // Each of the four walls of the pocket goes through the bottom
    assert_eq!(healed.left.iter().map(|fault| fault.kind).collect::<Vec<_>>(), [Kind::Through; 4]);
    assert!(healed.left.iter().all(|fault| (fault.place.z).abs() < 1e-9), "{:?}", healed.left);
    assert!(healed.solids().is_err());
}

/// Walls along the sides of an eight go through each other in the line at (10, 10). Each is
/// divided there, and two prisms come out: triangles of 20 x 10 / 2, 5 high.
#[test]
fn walls_along_an_eight() {
    let way = [v(0.0, 0.0, 0.0), v(20.0, 20.0, 0.0), v(20.0, 0.0, 0.0), v(0.0, 20.0, 0.0)];
    let mut shapes = Shapes::default();
    let healed = heal(&mut shapes, &crate::broken::holed(&way, &[], 5.0), &Limits::car_industry(0.05)).unwrap();
    assert_eq!(count(&healed, Kind::Through), 1, "{:?}", healed.changes);
    let parts = healed.solids().unwrap();
    assert_eq!(parts.len(), 2);
    for part in parts {
        assert!((measure(&shapes, &part.body).unwrap().volume - 500.0).abs() < 1e-9);
        assert_eq!((part.faces.faces.len(), part.faces.edges.len(), part.faces.corners.len()), (5, 9, 6));
    }
}

/// A hole in the shape of a bow tie: two triangles of 10 x 8 / 2 go out of a square of 40 mm.
#[test]
fn a_hole_like_an_eight() {
    let square = polygon(&[v(-20.0, -20.0, 0.0), v(20.0, -20.0, 0.0), v(20.0, 20.0, 0.0), v(-20.0, 20.0, 0.0)]);
    let tie = polygon(&[v(-8.0, -5.0, 0.0), v(8.0, 5.0, 0.0), v(8.0, -5.0, 0.0), v(-8.0, 5.0, 0.0)]);
    let (area, faces, _) = area(&flat(&[square, tie]), 0.01);
    assert!((area - 1520.0).abs() < 1e-9, "{area}");
    assert_eq!(faces, 1);
}

/// Holes over the edge of a plate and over each other, against closed formulas.
#[test]
fn holes_that_reach_over_an_outline() {
    let plate = polygon(&[v(0.0, 0.0, 0.0), v(40.0, 0.0, 0.0), v(40.0, 30.0, 0.0), v(0.0, 30.0, 0.0)]);
    let pi = std::f64::consts::PI;
    // Half of a circle lies on the plate
    let (half, faces, _) = area(&flat(&[plate.clone(), circle(v(20.0, 0.0, 0.0), 5.0, true)]), 0.01);
    assert!((half - (1200.0 - 12.5 * pi)).abs() < 1e-3, "{half}");
    assert_eq!(faces, 1);
    // Two circles of radius 5, 6 apart: the lens is 2 r² acos(d / 2r) - d/2 sqrt(4 r² - d²)
    let two = [plate, circle(v(15.0, 15.0, 0.0), 5.0, true), circle(v(21.0, 15.0, 0.0), 5.0, true)];
    let lens = 50.0 * 0.6f64.acos() - 3.0 * 8.0;
    let (both, faces, healed) = area(&flat(&two), 0.01);
    assert!((both - (1200.0 - 50.0 * pi + lens)).abs() < 1e-3, "{both}");
    assert_eq!((faces, count(&healed, Kind::Crossing)), (1, 1));
}
