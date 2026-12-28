// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What several steps ask before they begin.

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

/// Are the place of a drawing and its curves made of finite numbers?
pub(crate) fn drawn(place: &Frame, borders: &[sketch::Border]) -> bool {
    let is_drawn = |piece: &Segment| finite(piece.start_point()) && finite(piece.end_point());
    [place.origin, place.x, place.y, place.z].into_iter().all(finite)
        && borders.iter().flatten().all(|(_, piece)| is_drawn(piece))
}

/// The error for a case that nobody has written yet.
pub(crate) fn missing(what: &str) -> Error {
    Error::missing(what, "feature")
}
