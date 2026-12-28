// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Edges and faces as sketch curves.

mod box_lid;
mod console_panel;
mod grip_tape;

use crate::Example;
use crate::draw::wires;
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::Segment,
    sketch::{self, Area, Drawing, area_of_face},
};

pub(super) const ABOUT: &str = "Takes the outline of a flat face into a sketch that lies on that face. A part drawn there \
                                fits the face exactly, and more curves can be added beside the outline.";

pub(super) const EXAMPLES: &[Example] = &[box_lid::EXAMPLE, grip_tape::EXAMPLE, console_panel::EXAMPLE];

const OUTLINE: &str = "the outline of the face on which the sketch lies";

/// A sketch that lies on the flat face of a body that looks towards `up` and lies nearest to `near`. It begins with the
/// outline of that face. Also gives the plane of the sketch and the face as an area.
fn sketch_on(shapes: &Shapes, body: &Body, up: Vec3, near: Vec3) -> Result<(Drawing, Frame, Area)> {
    let parts = echoes_kernel::topology(shapes, body)?;
    let mut best: Option<(f64, Frame, Area)> = None;
    for face in 0..parts.faces.len() as u32 {
        // Round faces are refused; they are not what is looked for.
        let Ok((place, area)) = area_of_face(shapes, &parts, face) else { continue };
        if place.z.dot(up) < 0.999 {
            continue;
        }
        let far = (place.point(area.centre) - near).length();
        if best.as_ref().is_none_or(|(least, ..)| far < *least) {
            best = Some((far, place, area));
        }
    }
    let (_, place, area) = best.ok_or_else(|| Error::broken("no flat face looks that way"))?;
    let mut drawing = Drawing::default();
    drawing.trace(&area.borders);
    Ok((drawing, place, area))
}

/// The same plane, moved along its normal.
fn lifted(place: &Frame, by: f64) -> Frame {
    Frame { origin: place.origin + place.z * by, ..*place }
}

/// Curves of a sketch as wires just above its plane.
fn on_face(shapes: &mut Shapes, place: &Frame, curves: &[Segment], thickness: f64) -> Result<Body> {
    let origin = place.origin + place.z * (thickness / 2.0 + 0.05);
    let up = Matrix { x: place.x, y: place.y, z: place.z, origin };
    let moved = curves.iter().map(|curve| curve.moved(&up).ok_or_else(|| Error::broken("a sketch without a plane")));
    wires(shapes, &moved.collect::<Result<Vec<_>>>()?, thickness)
}

/// All curves of an outline.
fn pieces(borders: &[sketch::Border]) -> Vec<Segment> {
    borders.iter().flatten().map(|(_, piece)| piece.clone()).collect()
}

/// The largest area of a drawing: the plate around all that was drawn into it.
fn largest(drawing: &Drawing) -> Result<Area> {
    let found = sketch::areas(drawing)?;
    found.into_iter().max_by(|a, b| a.size.total_cmp(&b.size)).ok_or_else(|| Error::broken("nothing is enclosed"))
}
