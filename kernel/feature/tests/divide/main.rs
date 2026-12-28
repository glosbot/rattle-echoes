// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Solids, surface bodies and faces divided by each other. Every number is by hand or by a closed formula.

mod curves;
mod faces;
mod heaps;
mod random;
mod rooms;
mod sheets;
mod spaces;
mod splits;

use body::{Body, Shapes, measure, topology};
use feature::{Extrude, cuboid, extrude};
use geom::{Curve, Frame, Segment};
use num::Vec3;
use sketch::Border;
use std::f64::consts::{PI, TAU};

pub fn at(x: f64, y: f64, z: f64) -> Frame {
    Frame { origin: Vec3::new(x, y, z), ..Frame::WORLD }
}

/// A block by its lowest corner.
pub fn block(shapes: &mut Shapes, from: [f64; 3], size: [f64; 3]) -> Body {
    let [x, y, z] = from;
    let [a, b, c] = size;
    cuboid(shapes, &at(x + a / 2.0, y + b / 2.0, z + c / 2.0), Vec3::new(a, b, c)).expect("a block")
}

pub fn line(a: Vec3, b: Vec3) -> Segment {
    let way = b - a;
    Segment {
        curve: Curve::Line { origin: a, direction: way.unit().expect("a length") },
        start: 0.0,
        end: way.length(),
    }
}

/// An outline through points of the x-y plane.
pub fn path(points: &[(f64, f64)]) -> Border {
    let points: Vec<Vec3> = points.iter().map(|&(x, y)| Vec3::new(x, y, 0.0)).collect();
    points.windows(2).enumerate().map(|(i, pair)| (i as u32, line(pair[0], pair[1]))).collect()
}

/// A part of a circle in the x-y plane, by angles.
pub fn arc(x: f64, y: f64, radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: at(x, y, 0.0), radius }, start, end }
}

/// The wall that stands on an outline, from one height to another.
pub fn wall(shapes: &mut Shapes, border: Border, from: f64, to: f64) -> Body {
    let borders = [border];
    let step = Extrude { place: Frame::WORLD, borders: &borders, start: from, end: to, taper: [0.0; 2], solid: false };
    extrude(shapes, &step).expect("a wall")
}

/// A round wall around the z axis.
pub fn tube(shapes: &mut Shapes, radius: f64, from: f64, to: f64) -> Body {
    wall(shapes, vec![(0, arc(0.0, 0.0, radius, 0.0, TAU))], from, to)
}

/// A flat square around a point, looking along the z axis of the frame.
pub fn plate(shapes: &mut Shapes, place: Frame, half: f64) -> Body {
    let corners = [(-half, -half), (half, -half), (half, half), (-half, half)];
    let points = corners.map(|(x, y)| place.point(Vec3::new(x, y, 0.0))).to_vec();
    let surface = shapes.number(geom::Surface::Plane { frame: place });
    let mesh = body::Mesh { points, triangles: vec![[0, 1, 2], [0, 2, 3]], surfaces: vec![surface; 2] };
    Body { mesh, solid: false }
}

pub fn volume(shapes: &Shapes, body: &Body) -> f64 {
    topology(shapes, body).expect("faces and edges");
    measure(shapes, body).expect("a measure").volume
}

pub fn area(shapes: &Shapes, body: &Body) -> f64 {
    topology(shapes, body).expect("faces and edges");
    measure(shapes, body).expect("a measure").area
}

pub fn same(found: &[f64], wanted: &[f64]) {
    assert_eq!(found.len(), wanted.len(), "{found:?} and not {wanted:?}");
    for (a, b) in found.iter().zip(wanted) {
        assert!((a - b).abs() <= 1e-5 * b.abs().max(1e-3), "{found:?} and not {wanted:?}");
    }
}

/// The part of a disc beyond a chord at a distance from the centre.
pub fn cap(radius: f64, distance: f64) -> f64 {
    let half = (distance / radius).acos();
    radius * radius * (half - half.sin() * half.cos())
}
