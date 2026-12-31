// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves of a body in a sketch as they lie in space: nothing falls onto the plane.

use super::{Model, Part, Piece, Taken, checked, stands};
use crate::plane::{flat, seen_from};
use geom::{Frame, Segment};
use num::Result;

/// A curve as it lies in space, in the coordinates of the sketch whose plane is `place`: z says how far it is off the
/// plane. Its kind, its sizes and its parameters stay. One that lies in the plane within 0.00001 mm is laid into it
/// exactly, so that it borders areas there.
///
/// An `Argument` for a frame that is none and for no curve.
pub fn include(place: &Frame, curve: &Segment) -> Result<Segment> {
    stands(place)?;
    checked(curve)?;
    let own = seen_from(place, curve);
    Ok(flat(&own).unwrap_or(own))
}

/// Edges of a body as they lie in space, by their numbers; an edge that is named twice comes once. A path for a sweep is
/// taken from a body in this way. Refused for a number that the body does not have, else as [`include`].
pub fn include_edges(model: &Model, edges: &[u32], place: &Frame) -> Result<Taken> {
    let mut taken = Taken::default();
    for (at, &number) in edges.iter().enumerate() {
        if !edges[..at].contains(&number) {
            let shape = include(place, model.edge(number)?)?;
            taken.curves.push(Piece { shape, of: vec![Part::Edge(number)] });
        }
    }
    Ok(taken)
}

/// All edges around faces of a body as they lie in space, each once, by the numbers of the faces. Refused as
/// [`include_edges`].
pub fn include_faces(model: &Model, faces: &[u32], place: &Frame) -> Result<Taken> {
    include_edges(model, &model.edges_of(faces)?, place)
}

/// All edges of a body as they lie in space: its wire frame.
pub fn include_body(model: &Model, place: &Frame) -> Result<Taken> {
    let edges: Vec<u32> = (0..model.topology.edges.len() as u32).collect();
    include_edges(model, &edges, place)
}
