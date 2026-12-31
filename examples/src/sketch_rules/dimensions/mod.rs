// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Dimensions in a sketch.

mod candle_holder;
mod mould_cooling;
mod oval_mirror;
mod porthole;
mod sundial;

use crate::Stage;
use crate::draw::{arc, border, line, raise, rod, together, wires};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Vec2, Vec3,
    curve::{Curve, Segment},
    sketch::solver::{Shape, Sketch},
    solid::{End, cone},
};
use std::f64::consts::TAU;

pub(super) const ABOUT: &str = "Gives the curves of a drawing their sizes: distances, angles, radii, lengths and more. \
                                The solver moves the rough drawing until every size is right; a size that is only \
                                measured holds nothing and is read back.";

pub(super) const EXAMPLES: &[crate::Example] =
    &[candle_holder::EXAMPLE, porthole::EXAMPLE, oval_mirror::EXAMPLE, sundial::EXAMPLE, mould_cooling::EXAMPLE];

fn flat(at: Vec2) -> Vec3 {
    Vec3::new(at.x, at.y, 0.0)
}

/// An upright plane at this depth, seen from the front: x of a drawing to the right, y upwards.
fn upright(depth: f64) -> Frame {
    Frame { origin: Vec3::new(0.0, depth, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}

/// The same plane as a movement that takes a drawing into space.
fn standing(origin: Vec3) -> Matrix {
    Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin }
}

/// The straight lines of a sketch as thin round wires, and its circles and whole ellipses as flat rings, moved from the
/// plane of the drawing into space.
fn drawing(stage: &mut Stage, sketch: &Sketch, place: &Matrix, thickness: f64) -> Result<Body> {
    let at = |point: usize| flat(sketch.points[point].at);
    let plane = Frame { origin: place.origin - place.z * (thickness / 2.0), x: place.x, y: place.y, z: place.z };
    let (mut straight, mut parts) = (Vec::new(), Vec::new());
    for curve in &sketch.curves {
        let [out, within] = match curve.shape {
            Shape::Line { start, end } => {
                let piece = line(at(start), at(end))?.moved(place);
                straight.push(piece.ok_or_else(|| Error::broken("a drawing without a plane"))?);
                continue;
            }
            Shape::Circle { centre, radius } => {
                [thickness, -thickness].map(|w| arc(at(centre), radius + w / 2.0, 0.0, TAU))
            }
            Shape::Ellipse { centre, direction, first, second, .. } => {
                [thickness, -thickness].map(|w| oval(at(centre), direction, first + w / 2.0, second + w / 2.0))
            }
            _ => continue,
        };
        let hole = Segment { start: within.end, end: within.start, ..within };
        parts.push(raise(&mut stage.shapes, &plane, &[border([out]), border([hole])], thickness)?);
    }
    parts.push(wires(&mut stage.shapes, &straight, thickness)?);
    together(&parts)
}

/// A whole ellipse; its exact form wants the longer axis first.
fn oval(centre: Vec3, direction: f64, first: f64, second: f64) -> Segment {
    let turn = if first < second { TAU / 4.0 } else { 0.0 };
    let (sin, cos) = (direction + turn).sin_cos();
    let frame = Frame { origin: centre, x: Vec3::new(cos, sin, 0.0), y: Vec3::new(-sin, cos, 0.0), z: Vec3::Z };
    let curve = Curve::Ellipse { frame, major: first.max(second), minor: first.min(second) };
    Segment { curve, start: 0.0, end: TAU }
}

/// A dimension line with a tip at each end, between the two places that it measures.
fn dimension_line(stage: &mut Stage, from: Vec3, to: Vec3) -> Result<Body> {
    let way = (to - from).unit().ok_or_else(|| Error::argument("a dimension without length"))?;
    let neck = (to - from).length().min(12.0) / 4.0;
    let (a, b) = (from + way * neck, to - way * neck);
    let shaft = rod(&mut stage.shapes, a, b, 0.35)?;
    let mut ends = Vec::new();
    for (base, tip) in [(a, from), (b, to)] {
        let end = |centre, radius| End { centre, radius };
        ends.push(cone(&mut stage.shapes, end(base, 1.0), end(tip, 0.0))?);
    }
    echoes_kernel::join(&stage.shapes, &[&shaft, &ends[0], &ends[1]])
}
