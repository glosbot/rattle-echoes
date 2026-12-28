// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Simple bodies, and faces and edges by what they are, for the tests of holes and housings.
#![allow(dead_code)]

use body::{Body, Shapes, Topology};
use feature::{End, Extrude, cone, extrude};
use geom::{Curve, Frame, Segment, Surface};
use num::{Result, Vec3};
use sketch::Border;

/// Lines from corner to corner, not closed.
pub fn lines(corners: &[[f64; 2]]) -> Border {
    let at = |p: [f64; 2]| Vec3::new(p[0], p[1], 0.0);
    let line = |(i, ends): (usize, &[[f64; 2]])| {
        let (a, along) = (at(ends[0]), at(ends[1]) - at(ends[0]));
        let curve = Curve::Line { origin: a, direction: along.unit().expect("two points") };
        (i as u32, Segment { curve, start: 0.0, end: along.length() })
    };
    corners.windows(2).enumerate().map(line).collect()
}

/// A closed outline with straight sides.
pub fn polygon(corners: &[[f64; 2]]) -> Border {
    lines(&[corners, &corners[..1]].concat())
}

/// An arc, counter-clockwise when `end` is the larger angle; angles are in radians.
pub fn arc(x: f64, y: f64, radius: f64, start: f64, end: f64) -> Segment {
    let frame = Frame { origin: Vec3::new(x, y, 0.0), ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius }, start, end }
}

/// A flat outline raised along the normal of its plane.
pub fn raised(shapes: &mut Shapes, place: &Frame, corners: &[[f64; 2]], height: f64) -> Result<Body> {
    let borders = &[polygon(corners)];
    extrude(shapes, &Extrude { place: *place, borders, start: 0.0, end: height, taper: [0.0; 2], solid: true })
}

/// A block from its corner `at` on.
pub fn block(shapes: &mut Shapes, [x, y, z]: [f64; 3], [a, b, c]: [f64; 3]) -> Result<Body> {
    let place = Frame { origin: Vec3::new(a, b, c), ..Frame::WORLD };
    raised(shapes, &place, &[[0.0, 0.0], [x, 0.0], [x, y], [0.0, y]], z)
}

/// A cylinder between two points of its axis.
pub fn round(shapes: &mut Shapes, radius: f64, from: Vec3, to: Vec3) -> Result<Body> {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius })
}

/// An upright cylinder between two heights.
pub fn upright(shapes: &mut Shapes, radius: f64, low: f64, high: f64, [x, y]: [f64; 2]) -> Result<Body> {
    round(shapes, radius, Vec3::new(x, y, low), Vec3::new(x, y, high))
}

/// The number of the one face whose surface is as asked.
pub fn face_at(shapes: &Shapes, parts: &Topology, is: impl Fn(&Surface) -> bool) -> u32 {
    let mut found = (0..).zip(&parts.faces).filter(|(_, face)| is(&shapes.surfaces[face.surface as usize]));
    let (number, _) = found.next().expect("a face of this kind");
    assert!(found.next().is_none(), "more than one face of this kind");
    number
}

/// The number of the one edge whose curve is as asked.
pub fn edge_at(parts: &Topology, is: impl Fn(&Segment) -> bool) -> u32 {
    let mut found = (0..).zip(&parts.edges).filter(|(_, edge)| is(&edge.curve));
    let (number, _) = found.next().expect("an edge of this kind");
    assert!(found.next().is_none(), "more than one edge of this kind");
    number
}
