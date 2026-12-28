// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Round a corner of a sketch.

mod phone_stand;
mod pump_gasket;
mod serving_board;

use crate::Example;
use crate::draw::wires;
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::Segment,
    sketch::{self, Drawing, areas, round_corner},
};

pub(super) const ABOUT: &str = "Rounds the corner of two curves of a sketch with an arc of a chosen radius. Both curves \
                                are trimmed back to the arc, or go on until they meet it.";

pub(super) const EXAMPLES: &[Example] = &[phone_stand::EXAMPLE, pump_gasket::EXAMPLE, serving_board::EXAMPLE];

/// A corner to be rounded: the two curves with a place on each that stays, where they meet, and the radius.
#[derive(Clone, Copy)]
struct Corner {
    first: (u32, Vec3),
    second: (u32, Vec3),
    at: Vec3,
    radius: f64,
}

impl Corner {
    /// Of two curves that meet in their ends, so that the corner itself can say which part stays.
    fn shared(first: u32, second: u32, at: Vec3, radius: f64) -> Corner {
        Corner { first: (first, at), second: (second, at), at, radius }
    }
}

/// The drawing with all corners rounded, the numbers of the arcs, and what was cut off: for every corner the pieces of
/// the old curves from where the arc begins to where they met.
struct Rounded {
    drawing: Drawing,
    arcs: Vec<u32>,
    cut_off: Vec<Segment>,
}

fn round(raw: &Drawing, corners: &[Corner]) -> Result<Rounded> {
    let mut drawing = raw.clone();
    let mut arcs = Vec::new();
    let mut cut_off = Vec::new();
    for corner in corners {
        let arc = round_corner(&mut drawing, corner.first, corner.second, corner.radius)?;
        let piece = drawing.segment(arc)?;
        for curve in [corner.first.0, corner.second.0] {
            let old = raw.segment(curve)?;
            let off = |p: Vec3| (old.curve.point(old.nearest(p)) - p).length();
            let ends = [piece.start_point(), piece.end_point()];
            let touch = if off(ends[0]) <= off(ends[1]) { ends[0] } else { ends[1] };
            let (from, to) = (old.nearest(touch), old.nearest(corner.at));
            let stub = Segment { curve: old.curve.clone(), start: from.min(to), end: from.max(to) };
            if stub.length() > 0.05 {
                cut_off.push(stub);
            }
        }
        arcs.push(arc);
    }
    Ok(Rounded { drawing, arcs, cut_off })
}

/// The one area that a drawing encloses.
fn only_area(drawing: &Drawing) -> Result<sketch::Area> {
    let found = areas(drawing)?;
    match &found[..] {
        [area] => Ok(area.clone()),
        _ => Err(Error::broken(format!("the outline encloses {} areas instead of one", found.len()))),
    }
}

/// Curves of the sketch as wires that lie on the face of a part, in the plane `place`, `above` the sketch.
fn on_face(shapes: &mut Shapes, place: &Frame, above: f64, curves: &[Segment], thickness: f64) -> Result<Body> {
    let origin = place.origin + place.z * (above + thickness / 2.0);
    let up = Matrix { x: place.x, y: place.y, z: place.z, origin };
    let lifted = curves.iter().map(|curve| curve.moved(&up).ok_or_else(|| Error::broken("a sketch without a plane")));
    wires(shapes, &lifted.collect::<Result<Vec<_>>>()?, thickness)
}

/// The arcs of a rounded drawing.
fn arcs_of(rounded: &Rounded) -> Result<Vec<Segment>> {
    rounded.arcs.iter().map(|&arc| rounded.drawing.segment(arc)).collect()
}
