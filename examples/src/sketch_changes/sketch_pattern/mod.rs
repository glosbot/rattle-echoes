// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Mirror and patterns in a sketch.

mod calculator;
mod chain_ring;
mod spectacles;

use crate::Example;
use crate::draw::{line, wires};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::Segment,
    sketch::{self, Area, Drawing},
};

pub(super) const ABOUT: &str = "Mirrors curves of a sketch at a line, or repeats them in rows or around a point. The \
                                copies stay linked: change the drawn original, and every copy follows.";

pub(super) const EXAMPLES: &[Example] = &[spectacles::EXAMPLE, calculator::EXAMPLE, chain_ring::EXAMPLE];

const MIRROR: &str = "mirror of curves at a line, linked";
const ROWS: &str = "rectangular pattern, linked";
const AROUND: &str = "circular pattern, linked";

/// Some curves of a drawing as pieces.
fn pieces(drawing: &Drawing, numbers: &[u32]) -> Result<Vec<Segment>> {
    numbers.iter().map(|&number| drawing.segment(number)).collect()
}

/// The largest area of a drawing: the plate around all that was drawn into it.
fn largest(drawing: &Drawing) -> Result<Area> {
    let found = sketch::areas(drawing)?;
    found.into_iter().max_by(|a, b| a.size.total_cmp(&b.size)).ok_or_else(|| Error::broken("nothing is enclosed"))
}

/// Curves of a sketch as wires, `above` the plane `place`.
fn on_face(shapes: &mut Shapes, place: &Frame, above: f64, curves: &[Segment], thickness: f64) -> Result<Body> {
    let origin = place.origin + place.z * (above + thickness / 2.0);
    let up = Matrix { x: place.x, y: place.y, z: place.z, origin };
    let lifted = curves.iter().map(|curve| curve.moved(&up).ok_or_else(|| Error::broken("a sketch without a plane")));
    wires(shapes, &lifted.collect::<Result<Vec<_>>>()?, thickness)
}

/// Curves cut into short straight strokes, so that they read as the old shape. The strokes do not touch each other.
fn dashes(curves: &[Segment], length: f64) -> Result<Vec<Segment>> {
    let mut strokes = Vec::new();
    for curve in curves {
        let count = (curve.length() / length).ceil().max(2.0) as u32;
        let at = |k: f64| curve.curve.point(curve.start + (curve.end - curve.start) * k / f64::from(count));
        for k in 0..count {
            let (from, to) = (at(f64::from(k)), at(f64::from(k + 1)));
            let gap = (to - from) * 0.18;
            strokes.push(line(from + gap, to - gap)?);
        }
    }
    Ok(strokes)
}

/// The plane that stands upright and faces the front: x to the right, y of the sketch upwards.
fn upright(depth: f64) -> Result<Frame> {
    let wall = Frame::new(Vec3::new(0.0, -depth, 0.0), -Vec3::Y, Vec3::X);
    wall.ok_or_else(|| Error::broken("a wall"))
}
