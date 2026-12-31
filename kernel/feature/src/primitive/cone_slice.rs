// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A piece of a cylinder or cone, cut out like a piece of cake.

use super::{check, polygon, turn};
use crate::outline::SAME;
use crate::turned::turned;
use body::{Body, Shapes};
use geom::Frame;
use num::{Error, Result};

/// A cylinder or cone, but only from the x axis of the frame around its z axis to `angle`, above 0 and up to a whole
/// turn, in radians. The bottom lies around the origin with the first of the `radii`, the top `height` above it with the
/// second one. One radius may be 0: a tip. A half turn has one flat face through the axis, not two.
///
/// Refused: a height or a radius that is negative or below 1e-6 mm, both radii 0, and an angle of 0 or beyond a turn.
/// A slice of a tube is a rectangle turned by `revolve`.
pub fn cone_slice(shapes: &mut Shapes, place: &Frame, radii: [f64; 2], height: f64, angle: f64) -> Result<Body> {
    check("a slice of a cone", place, &[radii[0], radii[1], height])?;
    let fits = height > SAME && radii.iter().all(|r| *r == 0.0 || *r > SAME) && radii != [0.0, 0.0];
    if !fits {
        let [bottom, top] = radii;
        return Err(Error::refused(format!(
            "a slice of a cone {height} mm high with the radii {bottom} mm and {top} mm"
        )));
    }
    let angles = turn("a slice of a cone", angle, radii[0].max(radii[1]))?;
    let mut corners = vec![(0.0, 0.0), (radii[0], 0.0), (radii[1], height), (0.0, height)];
    corners.dedup();
    turned(shapes, place, &[polygon(&corners)], angles, true)
}
