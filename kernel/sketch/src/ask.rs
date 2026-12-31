// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a program may ask about a drawn curve, whatever its kind: how long it is, and where it comes nearest to a point.
//!
//! The answers come from the exact curve that [`Drawing::segment`] gives, so they hold for the control spline and the
//! fitted one as they do for a line. The drawing stays as it is.

use crate::Drawing;
use num::{Error, Result, Vec3};

/// The length of a curve in millimetres, of a whole circle once around. Refused: what [`Drawing::segment`] refuses, such
/// as an erased curve.
pub fn length(drawing: &Drawing, curve: u32) -> Result<f64> {
    Ok(drawing.segment(curve)?.length())
}

/// The place of a curve that is nearest to a point, and how far it lies from it, both in the coordinates of the sketch.
/// An open curve ends at its ends: beyond them the end itself is the nearest place. Where several places are equally near
/// it is always the same one.
///
/// Refused: what [`Drawing::segment`] refuses, and a point that is none.
pub fn nearest(drawing: &Drawing, curve: u32, p: Vec3) -> Result<(Vec3, f64)> {
    let segment = drawing.segment(curve)?;
    if !p.is_finite() {
        return Err(Error::refused("the point is infinite or not a number"));
    }
    let place = segment.curve.point(segment.nearest(p));
    Ok((place, (place - p).length()))
}

/// The place of a curve that is reached after `length` millimetres along it from its start, below 0 from its end
/// backwards, and the direction in which the curve runs there, with length 1.
///
/// Refused: what [`Drawing::segment`] refuses, a length beyond the end, a place where the curve stands still.
pub fn place(drawing: &Drawing, curve: u32, length: f64) -> Result<(Vec3, Vec3)> {
    let segment = drawing.segment(curve)?;
    let t = segment.at_length(length)?;
    let way = segment.curve.tangent(t).ok_or_else(|| Error::refused("the curve has no direction here"))?;
    Ok((segment.curve.point(t), if segment.end < segment.start { -way } else { way }))
}
