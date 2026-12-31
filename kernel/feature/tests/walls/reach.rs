// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surface bodies that go on up to a given surface.

use crate::parts::{Part, circle, close, polygon, rectangle, v};
use crate::{area, face};
use body::{Body, Shapes};
use feature::{Beyond, extend_to, offset};
use geom::{Frame, Surface};
use num::{Fault, Result, Vec3};
use std::f64::consts::{PI, TAU};

fn plane(at: Vec3, normal: Vec3) -> Surface {
    let aside = if normal.x.abs() < 0.9 * normal.length() { Vec3::X } else { Vec3::Y };
    Surface::Plane { frame: Frame::new(at, normal, aside).expect("a plane") }
}

/// Some faces of a solid as a surface body.
fn sheet(part: &Part, places: &[Vec3]) -> Part {
    let faces: Vec<u32> = places.iter().map(|p| face(part, p.x, p.y, p.z)).collect();
    let mut shapes = part.shapes.clone();
    let body: Body = offset(&mut shapes, &part.body, &part.topology, &faces, 0.0).expect("a sheet");
    Part::new(shapes, body)
}

/// Lets the edges through these places go on.
fn try_grow(part: &Part, near: &[Vec3], to: &Surface, beyond: Beyond) -> Result<Part> {
    let on = |edge: &body::Edge| {
        let curve = &edge.curve;
        near.iter().any(|place| (curve.curve.point(curve.nearest(*place)) - *place).length() < 1e-5)
    };
    let edges: Vec<u32> = (0u32..).zip(&part.topology.edges).filter(|(_, edge)| on(edge)).map(|(i, _)| i).collect();
    assert_eq!(edges.len(), near.len());
    let mut shapes: Shapes = part.shapes.clone();
    let body = extend_to(&mut shapes, &part.body, &part.topology, &edges, to, beyond)?;
    let made = Part::new(shapes, body);
    assert_eq!(body::astray(&made.shapes, &made.body), Ok(Vec::new()));
    // The new border lies in the surface, along its whole length
    let apart = |edge: &body::Edge| {
        let curve = &edge.curve;
        let at = |i: usize| curve.curve.point(curve.start + (curve.end - curve.start) * i as f64 / 16.0);
        (0..=16).map(|i| to.nearest(at(i)).distance.abs()).fold(0.0, f64::max)
    };
    let there = made.topology.edges.iter().filter(|edge| edge.faces.len() == 1 && apart(edge) < 1e-6).count();
    assert!(there >= near.len(), "{there} borders lie in the surface");
    Ok(made)
}

#[track_caller]
fn grow(part: &Part, near: &[Vec3], to: &Surface, beyond: Beyond) -> Part {
    try_grow(part, near, to, beyond).unwrap_or_else(|error| panic!("{error}"))
}

/// The top of a block of 40 x 30 x 20 mm.
fn top() -> Part {
    sheet(&Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0), &[v(0.0, 0.0, 20.0)])
}

const RIGHT: Vec3 = Vec3 { x: 20.0, y: 0.0, z: 20.0 };

#[test]
fn a_flat_face_up_to_a_slanted_plane() {
    for beyond in [Beyond::Surface, Beyond::Straight] {
        // 2 x + y = 64 at this height: from x = 24.5 to 39.5, 32 in the middle
        let made = grow(&top(), &[RIGHT], &plane(v(32.0, 0.0, 20.0), v(2.0, 1.0, 2.0)), beyond);
        close(area(&made), 52.0 * 30.0);
        // Far away, and hardly at all
        let made = grow(&top(), &[RIGHT], &plane(v(100_000.0, 0.0, 0.0), Vec3::X), beyond);
        close(area(&made), 100_020.0 * 30.0);
        let made = grow(&top(), &[RIGHT], &plane(v(20.02, 0.0, 0.0), Vec3::X), beyond);
        close(area(&made), 40.02 * 30.0);
    }
}

#[test]
fn a_flat_face_up_to_round_ones() {
    // Up to a post with the radius 18 around x = 40, from outside: 30 √(18² - y²) less
    let part = |r: f64| 15.0 * (r * r - 225.0).sqrt() + r * r * (15.0 / r).asin();
    let post = |x: f64, radius: f64| Surface::Cylinder {
        frame: Frame::new(v(x, 0.0, 0.0), Vec3::Z, Vec3::X).unwrap(),
        radius,
    };
    for beyond in [Beyond::Surface, Beyond::Straight] {
        close(area(&grow(&top(), &[RIGHT], &post(40.0, 18.0), beyond)), 60.0 * 30.0 - part(18.0));
        // From inside of a tube
        close(area(&grow(&top(), &[RIGHT], &post(0.0, 30.0), beyond)), 20.0 * 30.0 + part(30.0));
        // A ball with the radius 32 around z = 8 has the radius √(32² - 12²) there
        let ball = Surface::Sphere { frame: Frame::new(v(0.0, 0.0, 8.0), Vec3::Z, Vec3::X).unwrap(), radius: 32.0 };
        close(area(&grow(&top(), &[RIGHT], &ball, beyond)), 20.0 * 30.0 + part(880f64.sqrt()));
    }
}

#[test]
fn neighbours_at_a_slant() {
    // The border at y = x / 4 goes on as a line until it arrives, too
    let slanted = Part::prism(&[polygon(&[(0.0, 0.0), (20.0, 5.0), (20.0, 30.0), (0.0, 30.0)])], 0.0, 10.0);
    let slanted = sheet(&slanted, &[v(10.0, 15.0, 10.0)]);
    let made = grow(&slanted, &[v(20.0, 15.0, 10.0)], &plane(v(30.0, 0.0, 0.0), Vec3::X), Beyond::Surface);
    close(area(&made), 30.0 * 30.0 - 30.0 * 30.0 / 8.0);
}

#[test]
fn round_faces() {
    // A tube up to a slanted plane: as long as in the middle
    let rod = sheet(&Part::prism(&[circle(0.0, 0.0, 10.0)], 0.0, 20.0), &[v(10.0, 0.0, 10.0)]);
    let to = plane(v(0.0, 0.0, 26.0), v(0.3, 0.0, 1.0));
    for beyond in [Beyond::Surface, Beyond::Straight] {
        close(area(&grow(&rod, &[v(10.0, 0.0, 20.0)], &to, beyond)), TAU * 10.0 * 26.0);
        // Both ends at once, to a ball around the middle
        let ball = Surface::Sphere { frame: Frame::new(v(0.0, 0.0, 10.0), Vec3::Z, Vec3::X).unwrap(), radius: 26.0 };
        let made = grow(&rod, &[v(10.0, 0.0, 20.0), v(10.0, 0.0, 0.0)], &ball, beyond);
        close(area(&made), TAU * 10.0 * 2.0 * 576f64.sqrt());
    }
}

#[test]
fn a_bent_sheet_on_its_way_around() {
    // A quarter of a tube with the radius 16 goes on around its axis until x = -4
    let sides = vec![
        crate::parts::line(v(0.0, 0.0, 0.0), v(16.0, 0.0, 0.0)),
        crate::parts::arc(0.0, 0.0, 16.0, 0.0, PI / 2.0),
        crate::parts::line(v(0.0, 16.0, 0.0), v(0.0, 0.0, 0.0)),
    ];
    let quarter = Part::prism(&[crate::parts::outline(sides)], 0.0, 20.0);
    let half = 16.0 * 0.5f64.sqrt();
    let quarter = sheet(&quarter, &[v(half, half, 10.0)]);
    let to = plane(v(-4.0, 0.0, 0.0), -Vec3::X);
    let made = grow(&quarter, &[v(0.0, 16.0, 10.0)], &to, Beyond::Surface);
    close(area(&made), 20.0 * 16.0 * (PI / 2.0 + 0.25f64.asin()));
    let made = grow(&quarter, &[v(0.0, 16.0, 10.0)], &to, Beyond::Straight);
    close(area(&made), 20.0 * (16.0 * PI / 2.0 + 4.0));
}

#[test]
fn what_never_arrives() {
    let refused = |to: &Surface, beyond: Beyond| {
        let error = try_grow(&top(), &[RIGHT], to, beyond).err().expect("nothing to reach");
        assert_eq!(error.fault, Fault::Refused, "{error}");
        error.text
    };
    let post = |x: f64, radius: f64| Surface::Cylinder {
        frame: Frame::new(v(x, 0.0, 0.0), Vec3::Z, Vec3::X).unwrap(),
        radius,
    };
    for beyond in [Beyond::Surface, Beyond::Straight] {
        // Parallel, behind it, and one that only the middle of the edge reaches
        for to in [plane(v(0.0, 0.0, 30.0), Vec3::Z), plane(v(10.0, 0.0, 0.0), Vec3::X), post(40.0, 12.0)] {
            let text = refused(&to, beyond);
            assert!(text.contains("never does") && text.contains("face 0"), "{text}");
        }
        // It touches the border, along all of it and in one place
        for to in [plane(v(20.0, 0.0, 0.0), Vec3::X), plane(v(20.0, 0.0, 0.0), v(1.0, 0.5, 0.0))] {
            let text = refused(&to, beyond);
            assert!(text.contains("already") || text.contains("never does"), "{text}");
        }
    }
    let block = Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0);
    let mut shapes = block.shapes.clone();
    let to = plane(v(30.0, 0.0, 0.0), Vec3::X);
    let error = extend_to(&mut shapes, &block.body, &block.topology, &[0], &to, Beyond::Surface).expect_err("a solid");
    assert_eq!(error.fault, Fault::Refused);
}
