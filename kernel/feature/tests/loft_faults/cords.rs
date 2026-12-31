// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cords along curves that were wrapped around a cone or a cylinder.

use crate::shapes::*;
use crate::ways::{made, same};
use body::{Body, Shapes, topology};
use feature::{End, PathCorners, Pipe, PipeSection, cone, pipe, wrap_on};
use geom::{Curve, Frame, Segment, Surface};
use num::{Matrix, Vec3};
use std::f64::consts::{PI, TAU};

/// The curves of a plane, wrapped around the round wall of a cone with these two radii.
fn wrapped(radii: [f64; 2], height: f64, curves: &[Segment], plane: &Frame) -> Vec<Segment> {
    let mut shapes = Shapes::default();
    let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let tower: Body = cone(&mut shapes, end(0.0, radii[0]), end(height, radii[1])).expect("a cone");
    let faces = topology(&shapes, &tower).expect("its faces");
    let is_round = |surface: u32| !matches!(shapes.surfaces[surface as usize], Surface::Plane { .. });
    let wall = faces.faces.iter().position(|face| is_round(face.surface)).expect("a wall") as u32;
    let wires = wrap_on(&shapes, (&tower, &faces), wall, curves, plane).expect("curves on the wall");
    assert_eq!(wires.len(), 1);
    wires[0].pieces.iter().map(|piece| piece.curve.clone()).collect()
}

fn cord<'a>(path: &'a [Segment]) -> Pipe<'a> {
    Pipe { path, section: PipeSection::Round, size: 1.0, wall: None, corners: PathCorners::Cut, part: 1.0 }
}

/// The frame of a door: a cord around four sharp corners took ten seconds, came out with a hundred slivers, or was
/// refused. In a corner that is cut half way both runs lose and win the same, so that the volume is that of the straight
/// cord and the skin its skin. There are four runs, and on the outer side of each corner two short pieces go straight on.
#[test]
fn around_a_door_on_a_cone() {
    let slope = Vec3::new(0.0, 6.0, 80.0) / 6f64.hypot(80.0);
    let front = Frame { origin: Vec3::new(0.0, -16.0, 0.0), x: Vec3::X, y: slope, z: Vec3::X.cross(slope) };
    let place = Matrix { x: front.x, y: front.y, z: front.z, origin: front.origin };
    for (wide, high) in [(3.0, 4.5), (6.5, 13.0), (9.0, 6.0), (4.0, 4.0), (5.0, 20.0), (12.0, 9.0), (7.3, 3.1)] {
        let corners = [(-wide, 20.0), (wide, 20.0), (wide, 20.0 + high), (-wide, 20.0 + high)];
        let corners = corners.map(|(x, y): (f64, f64)| v(x / 2.0, y));
        let side = |i: usize| line(corners[i], corners[(i + 1) % 4]).moved(&place).expect("a line");
        let path = wrapped([16.0, 10.0], 80.0, &[0, 1, 2, 3].map(side), &front);
        let name = format!("a door of {wide} and {high} mm");
        let (shapes, body, sizes) = made(&name, |shapes| pipe(shapes, &cord(&path)));
        let long = 2.0 * (wide + high);
        same(&name, sizes.volume, PI / 4.0 * long, 1e-6);
        same(&name, sizes.area, PI * long, 5e-6);
        assert_eq!(topology(&shapes, &body).expect("a sound body").faces.len(), 12, "{name}");
    }
}

/// Twelve pieces that go up and down around a rim, 355 mm long: a wire like this took 46 s. The corners bend to both
/// sides.
#[test]
fn up_and_down_around_a_rim() {
    let (radius, high, count) = (45.0, 18.0, 12);
    let wide = TAU * radius / count as f64;
    let corner = |i: usize| v((i as f64 - count as f64 / 2.0) * wide, if i % 2 == 0 { 0.0 } else { high });
    let plane = Frame { origin: Vec3::new(0.0, -radius, 3.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let place = Matrix { x: plane.x, y: plane.y, z: plane.z, origin: plane.origin };
    let drawn: Vec<Segment> =
        (0..count).map(|i| line(corner(i), corner(i + 1)).moved(&place).expect("a line")).collect();
    let path = wrapped([radius; 2], 24.0, &drawn, &plane);
    let long = count as f64 * wide.hypot(high);
    same("the length of the rim", path.iter().map(Segment::length).sum(), long, 1e-7);
    let (_, _, sizes) = made("a cord around a rim", |shapes| pipe(shapes, &cord(&path)));
    same("a cord around a rim", sizes.volume, PI / 4.0 * long, 1e-6);
    same("the skin of a cord around a rim", sizes.area, PI * long, 5e-6);
}

/// Twelve waves around nine tenths of a cylinder. The wrapped curve had 2036 pieces, most of them around the knots of the drawn one,
/// and the cord took 6.6 s.
#[test]
fn along_twelve_waves() {
    let (radius, high) = (14.0, 1.4);
    let wave: Vec<Vec3> = (0..=96)
        .map(|i| i as f64 / 96.0)
        .map(|part| v(0.9 * (part - 0.5) * TAU * radius, high * (12.0 * TAU * part).cos()))
        .collect();
    let plane = Frame { origin: Vec3::new(0.0, -radius, 3.5), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let place = Matrix { x: plane.x, y: plane.y, z: plane.z, origin: plane.origin };
    let drawn = spline(&wave, None);
    let path = wrapped([radius; 2], 7.0, &[drawn.moved(&place).expect("a spline")], &plane);
    let points: usize = path.iter().map(|p| if let Curve::Spline(s) = &p.curve { s.points.len() } else { 2 }).sum();
    assert!(points < 1500, "{points} points");
    // Wrapping keeps the length
    let long = drawn.length();
    same("the length of the waves", path.iter().map(Segment::length).sum(), long, 1e-7);
    let (shapes, body, sizes) = made("a cord in waves", |shapes| pipe(shapes, &cord(&path)));
    same("a cord in waves", sizes.volume, PI / 4.0 * long, 1e-6);
    same("the skin of a cord in waves", sizes.area, PI * (long + 0.5), 1e-6);
    assert_eq!(topology(&shapes, &body).expect("a sound body").faces.len(), 3);
}
