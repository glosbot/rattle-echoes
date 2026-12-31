// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A flat face of a body, turned around one of its edges.

use crate::checks::known;
use crate::{Axis, Revolve, revolve};
use body::{Body, Shapes, Topology};
use geom::Curve;
use num::{Error, Result};
use sketch::area_of_face;

/// Turns a flat face around one of its straight edges, from one angle to another, in radians. Angles above 0 lift it
/// out of its body, and those below 0 press it in. The turned body stands alone: join it to the other one or cut it.
///
/// `topology` belongs to the body, `face` is a number there, and `edge` is the number of one of the face's edges.
/// Refused: a face that is not flat, an edge that is bent or belongs to another face, an edge that the face reaches
/// over on its line, and more than one turn.
pub fn revolve_face(shapes: &mut Shapes, topology: &Topology, face: u32, edge: u32, angles: [f64; 2]) -> Result<Body> {
    known(shapes, None, Some(topology))?;
    if face as usize >= topology.faces.len() {
        return Err(Error::argument(format!("the body has no face {face}")));
    }
    let (place, area) = area_of_face(shapes, topology, face)?;
    let own = area.borders.iter().flatten().find(|(number, _)| *number == edge);
    let (_, piece) = own.ok_or_else(|| Error::refused("the edge does not belong to the face"))?;
    if !matches!(piece.curve, Curve::Line { .. }) {
        return Err(Error::refused("a face turns only around a straight edge"));
    }
    // The face lies to the left of the way along its border, so a right-handed turn around that way lifts it.
    let way = (piece.end_point() - piece.start_point()).unit();
    let direction = place.vector(way.ok_or_else(|| Error::broken("an edge without a length"))?);
    let axis = Axis { origin: place.point(piece.start_point()), direction };
    let [start, end] = angles;
    revolve(shapes, &Revolve { place, borders: &area.borders, axis, start, end, solid: true })
}
