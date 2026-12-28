// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the tests `judged_sheet_booleans_*` build their cases with. Each of them compares one kind of operation with
//! OpenCascade, OpenSCAD and formulas: the cases `sheet-booleans-*` of `kernel/cases/judged`.
#![allow(dead_code)]

use body::{Body, Mesh, Shapes};
use feature::{End, Extrude, cone, cuboid, extrude};
use geom::{Curve, Frame, Segment, Surface};
use num::{Result, Vec3};
use sketch::Border;
use std::f64::consts::TAU;

pub fn vec(v: &[f64]) -> Vec3 {
    Vec3::new(v[0], v[1], v[2])
}

/// A block by its size and its lowest corner.
pub fn block(shapes: &mut Shapes, size: &[f64], at: &[f64]) -> Result<Body> {
    cuboid(shapes, &Frame { origin: vec(at) + vec(size) / 2.0, ..Frame::WORLD }, vec(size))
}

/// A pin from a point along a direction.
pub fn pin(shapes: &mut Shapes, radius: f64, height: f64, at: &[f64], way: Vec3) -> Result<Body> {
    let end = |along: f64| End { centre: vec(at) + way.unit().expect("a direction") * along, radius };
    cone(shapes, end(0.0), end(height))
}

pub fn line(a: Vec3, b: Vec3) -> Segment {
    let way = b - a;
    Segment {
        curve: Curve::Line { origin: a, direction: way.unit().expect("two points") },
        start: 0.0,
        end: way.length(),
    }
}

/// Lines from corner to corner in the x-y plane, and back to the first one when `closed`.
pub fn path(corners: &[Vec<f64>], closed: bool) -> Border {
    let at = |i: usize| Vec3::new(corners[i % corners.len()][0], corners[i % corners.len()][1], 0.0);
    (0..corners.len() - usize::from(!closed)).map(|i| (i as u32, line(at(i), at(i + 1)))).collect()
}

/// A part of a circle in the x-y plane, by angles in degrees.
pub fn arc(x: f64, y: f64, radius: f64, start: f64, end: f64) -> Border {
    let frame = Frame { origin: Vec3::new(x, y, 0.0), ..Frame::WORLD };
    vec![(0, Segment { curve: Curve::Circle { frame, radius }, start: start * TAU / 360.0, end: end * TAU / 360.0 })]
}

/// The wall, a surface body, that stands on an outline in the x-y plane of a frame.
pub fn wall(shapes: &mut Shapes, place: Frame, border: Border, from: f64, to: f64) -> Result<Body> {
    let borders = [border];
    extrude(shapes, &Extrude { place, borders: &borders, start: from, end: to, taper: [0.0; 2], solid: false })
}

/// A rectangle in the x-y plane of a frame, from one corner to the opposite one.
pub fn sheet(shapes: &mut Shapes, place: Frame, low: [f64; 2], high: [f64; 2]) -> Body {
    let corners = [(low[0], low[1]), (high[0], low[1]), (high[0], high[1]), (low[0], high[1])];
    let points = corners.map(|(x, y)| place.point(Vec3::new(x, y, 0.0))).to_vec();
    let surface = shapes.number(Surface::Plane { frame: place });
    Body { mesh: Mesh { points, triangles: vec![[0, 1, 2], [0, 2, 3]], surfaces: vec![surface; 2] }, solid: false }
}
