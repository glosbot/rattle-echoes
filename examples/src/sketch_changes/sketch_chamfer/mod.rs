// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bevel a corner of a sketch.

mod keyed_plug;
mod sharpening_chisel;
mod tiled_table;

use crate::Example;
use crate::draw::wires;
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::Segment,
    sketch::{
        self, Drawing, areas,
        edit::{Bevel, bevel_corner},
    },
};

pub(super) const ABOUT: &str = "Cuts the corner of two curves of a sketch off with a straight line. The line is given \
                                by one or two distances from the corner, or by one distance and its angle.";

pub(super) const EXAMPLES: &[Example] = &[tiled_table::EXAMPLE, keyed_plug::EXAMPLE, sharpening_chisel::EXAMPLE];

/// The variant that all three show.
const VARIANT: &str = "by one or two distances, by distance and angle";

/// A corner where two curves meet in their ends, and how it is cut.
#[derive(Clone, Copy)]
struct Corner {
    first: u32,
    second: u32,
    at: Vec3,
    size: Bevel,
}

/// The drawing with all corners cut, the new lines, and what was cut off: the old pieces from the new line to the corner.
struct Bevelled {
    drawing: Drawing,
    lines: Vec<Segment>,
    cut_off: Vec<Segment>,
}

fn bevel(raw: &Drawing, corners: &[Corner]) -> Result<Bevelled> {
    let mut drawing = raw.clone();
    let mut lines = Vec::new();
    let mut cut_off = Vec::new();
    for corner in corners {
        let number = bevel_corner(&mut drawing, (corner.first, corner.at), (corner.second, corner.at), corner.size)?;
        let piece = drawing.segment(number)?;
        // The new line leads from the first curve to the second one.
        for (curve, touch) in [(corner.first, piece.start_point()), (corner.second, piece.end_point())] {
            let old = raw.segment(curve)?;
            let (from, to) = (old.nearest(touch), old.nearest(corner.at));
            cut_off.push(Segment { curve: old.curve, start: from.min(to), end: from.max(to) });
        }
        lines.push(piece);
    }
    Ok(Bevelled { drawing, lines, cut_off })
}

/// The one area that a drawing encloses.
fn only_area(drawing: &Drawing) -> Result<sketch::Area> {
    let found = areas(drawing)?;
    match &found[..] {
        [area] => Ok(area.clone()),
        _ => Err(Error::broken(format!("the outline encloses {} areas instead of one", found.len()))),
    }
}

/// Curves of the sketch as wires that lie on the face of a part, in the plane `place`.
fn on_face(shapes: &mut Shapes, place: &Frame, curves: &[Segment], thickness: f64) -> Result<Body> {
    let origin = place.origin + place.z * (thickness / 2.0 + 0.05);
    let up = Matrix { x: place.x, y: place.y, z: place.z, origin };
    let lifted = curves.iter().map(|curve| curve.moved(&up).ok_or_else(|| Error::broken("a sketch without a plane")));
    wires(shapes, &lifted.collect::<Result<Vec<_>>>()?, thickness)
}
