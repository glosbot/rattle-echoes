// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the tests beside the judges build from the numbers of a case. Angles of a case are in degrees.
#![allow(dead_code)]

use body::{Body, Shapes, join};
use feature::{Axis, End, Extrude, Row, cone, extrude};
use geom::{Curve, Frame, Segment};
use num::{Error, Matrix, Result, Vec3};
use sketch::Border;
use std::f64::consts::TAU;

pub fn at([x, y, z]: [f64; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The rows of a parameter as points; two numbers lie in the plane z = 0.
pub fn points(rows: &[Vec<f64>]) -> Vec<Vec3> {
    rows.iter().map(|p| Vec3::new(p[0], p[1], p.get(2).copied().unwrap_or(0.0))).collect()
}

pub fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().expect("two points");
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

/// A part of a circle in a plane z = const, from one angle to another in radians. Clockwise when `end` is smaller.
pub fn arc(centre: Vec3, radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame { origin: centre, ..Frame::WORLD }, radius }, start, end }
}

pub fn border(pieces: Vec<Segment>) -> Border {
    (0..).zip(pieces).collect()
}

pub fn polygon(corners: &[Vec3]) -> Border {
    border((0..corners.len()).map(|i| line(corners[i], corners[(i + 1) % corners.len()])).collect())
}

pub fn round(centre: Vec3, radius: f64) -> Border {
    border(vec![arc(centre, radius, 0.0, TAU)])
}

/// Borders in the plane z = 0, raised from one height to another.
pub fn prism(shapes: &mut Shapes, borders: &[Border], low: f64, high: f64) -> Result<Body> {
    extrude(shapes, &Extrude { place: Frame::WORLD, borders, start: low, end: high, taper: [0.0; 2], solid: true })
}

/// `translate(low) cube(size)`.
pub fn block(shapes: &mut Shapes, size: [f64; 3], low: [f64; 3]) -> Result<Body> {
    let ([x, y, z], [a, b, c]) = (size, low);
    let corners = [[a, b], [a + x, b], [a + x, b + y], [a, b + y]].map(|[x, y]| Vec3::new(x, y, 0.0));
    prism(shapes, &[polygon(&corners)], c, c + z)
}

/// A cylinder from the middle of its foot along z.
pub fn pin(shapes: &mut Shapes, foot: [f64; 3], radius: f64, height: f64) -> Result<Body> {
    rod(shapes, at(foot), at(foot) + Vec3::Z * height, radius)
}

/// A cylinder between two points.
pub fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Result<Body> {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius })
}

pub fn axis(origin: [f64; 3], direction: [f64; 3]) -> Result<Axis> {
    let direction = at(direction).unit().ok_or_else(|| Error::argument("an axis without a direction"))?;
    Ok(Axis { origin: at(origin), direction })
}

pub fn row(direction: [f64; 3], count: f64, spacing: f64, symmetric: bool) -> Row {
    Row { direction: at(direction), count: count as u32, spacing, symmetric }
}

/// A body at all places, joined to a base.
pub fn on(shapes: &mut Shapes, base: &Body, body: &Body, places: &[Matrix]) -> Result<Body> {
    let all = feature::joined(shapes, &[body], places)?;
    join(shapes, &[base, &all])
}

/// The plane through a point with this normal.
pub fn plane(origin: [f64; 3], normal: [f64; 3]) -> Result<Frame> {
    Frame::around(at(origin), at(normal)).ok_or_else(|| Error::argument("a plane without a normal"))
}
