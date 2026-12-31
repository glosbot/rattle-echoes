// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What several steps ask before they begin.

use body::{Body, Shapes, Topology};
use geom::{Frame, Segment};
use num::{Error, Result, Vec3};

/// A size or a place from here on, in millimetres, is an argument error: beside it, 1e-6 mm are lost to rounding, and
/// `geom` divides no circle that large.
const FAR: f64 = 1e9;

pub(crate) fn finite(v: Vec3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}

/// Refuses sizes and places of a primitive that nobody can compute with. `what` begins the text, as "a box".
pub(crate) fn sized(what: &str, numbers: &[f64]) -> Result<()> {
    match numbers.iter().find(|number| number.is_nan() || number.abs() >= FAR) {
        Some(number) => Err(Error::argument(format!("{what} with the number {number}; it must be below {FAR} mm"))),
        None => Ok(()),
    }
}

/// Is y on the other side than in a right-handed frame? A solid that is made in such a frame would be turned inside out.
pub(crate) fn is_left_handed(frame: &Frame) -> bool {
    frame.x.cross(frame.y).dot(frame.z) < 0.0
}

/// Is it a place that can be computed with: numbers, and below 1e9 mm?
pub(crate) fn near(v: Vec3) -> bool {
    v.x.abs() < FAR && v.y.abs() < FAR && v.z.abs() < FAR
}

/// Are both ends of a curve and its parameters numbers below 1e9?
pub(crate) fn in_reach(piece: &Segment) -> bool {
    piece.start.abs() < FAR && piece.end.abs() < FAR && near(piece.start_point()) && near(piece.end_point())
}

/// Are the place of a drawing and its curves made of finite numbers?
pub(crate) fn drawn(place: &Frame, borders: &[sketch::Border]) -> bool {
    let is_drawn = |piece: &Segment| in_reach(piece);
    near(place.origin)
        && [place.x, place.y, place.z].into_iter().all(finite)
        && borders.iter().flatten().all(|(_, piece)| is_drawn(piece))
}

/// The error for a case that nobody has written yet.
pub(crate) fn missing(what: &str) -> Error {
    Error::missing(what, "feature")
}

/// Refuses a body, or faces and edges, that count on surfaces which the table does not have.
pub(crate) fn known(shapes: &Shapes, body: Option<&Body>, topology: Option<&Topology>) -> Result<()> {
    let count = shapes.surfaces.len();
    let of_body = body.into_iter().flat_map(|body| &body.mesh.surfaces).copied();
    let of_faces = topology.into_iter().flat_map(|topology| &topology.faces).map(|face| face.surface);
    if of_body.chain(of_faces).any(|surface| surface as usize >= count) {
        return Err(Error::argument("the body belongs to another table of surfaces"));
    }
    if let (Some(body), Some(topology)) = (body, topology) {
        let triangles = body.mesh.triangles.len();
        if topology.faces.iter().any(|face| face.triangles.iter().any(|t| *t as usize >= triangles)) {
            return Err(Error::argument("the topology does not belong to this body"));
        }
    }
    Ok(())
}

/// Refuses the place of a step that nobody can compute with. `what` begins the text.
pub(crate) fn sound_place(what: &str, place: &Frame) -> Result<()> {
    let unit = |axis: Vec3| (axis.length() - 1.0).abs() < 1e-6;
    if !(near(place.origin) && [place.x, place.y, place.z].into_iter().all(unit)) {
        return Err(Error::argument(format!("{what} needs a place below 1e9 mm and axes of length 1")));
    }
    Ok(())
}

/// Whether both are the same thing in memory, not only equal. This stands alone because Rattle proves no address that
/// is taken inside a closure.
pub(crate) fn is_same<T>(one: &T, other: &T) -> bool {
    std::ptr::eq(one, other)
}
