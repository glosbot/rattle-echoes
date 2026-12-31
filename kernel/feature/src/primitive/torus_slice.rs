// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pieces of a ring: along it, and across its tube.

use super::{check, circle, line, turn};
use crate::outline::SAME;
use crate::turned::turned;
use body::{Body, Shapes};
use geom::{Frame, Segment};
use num::{Error, Result};
use std::f64::consts::{FRAC_PI_2, PI};

/// A piece of a ring, from the x axis of the frame to `angle`, above 0 and up to a whole turn, in radians. The axis is z
/// of the frame. `major` runs from there to the middle of the tube, `minor` is the radius of the tube.
///
/// Refused: a tube below 1e-6 mm or one that reaches the axis, and an angle of 0 or beyond a turn. A ring that crosses
/// itself is an arc turned by `revolve`.
pub fn torus_slice(shapes: &mut Shapes, place: &Frame, major: f64, minor: f64, angle: f64) -> Result<Body> {
    let angles = ring(place, [major, minor], angle)?;
    turned(shapes, place, &[vec![(0, circle(major, minor))]], angles, true)
}

/// The solid between the axis and a part of the tube of a ring, with a flat face below and one above, as
/// `BRepPrimAPI_MakeTorus` of OpenCascade makes it from two angles of the tube. `tube` holds these angles in radians: 0
/// is the outermost place, a quarter turn the highest. Within -π/2 and π/2 it is a disc whose rim bulges, within π/2 and
/// 3π/2 a hub with a round groove around it. `angle` as in `torus_slice`.
///
/// Refused: what `torus_slice` refuses, angles of the tube that do not rise, and a part that passes its highest or lowest
/// place, where one of the flat faces would run through the tube.
pub fn torus_part(
    shapes: &mut Shapes,
    place: &Frame,
    major: f64,
    minor: f64,
    tube: [f64; 2],
    angle: f64,
) -> Result<Body> {
    let angles = ring(place, [major, minor], angle)?;
    let [from, to] = tube;
    let within = |low: f64, high: f64| from >= low - 1e-9 && to <= high + 1e-9;
    let outside = within(-FRAC_PI_2, FRAC_PI_2);
    let height = minor * (to.sin() - from.sin()).abs();
    if !(from < to && height > SAME && (outside || within(FRAC_PI_2, PI + FRAC_PI_2))) {
        return Err(Error::refused(format!(
            "a part of a torus from {from} to {to} radians around its tube; both lie between -π/2 and π/2 or between \
             π/2 and 3π/2, and the second one is larger"
        )));
    }
    // Upwards on the outside, and on the inside too, where the angles fall on the way up.
    let (start, end) = if outside { (from, to) } else { (to, from) };
    let round = Segment { start, end, ..circle(major, minor) };
    let (below, above) = (round.start_point(), round.end_point());
    let border = vec![
        (0, round),
        (1, line((above.x, above.y), (0.0, above.y))),
        (2, line((0.0, above.y), (0.0, below.y))),
        (3, line((0.0, below.y), (below.x, below.y))),
    ];
    turned(shapes, place, &[border], angles, true)
}

fn ring(place: &Frame, [major, minor]: [f64; 2], angle: f64) -> Result<Option<(f64, f64)>> {
    check("a slice of a torus", place, &[major, minor])?;
    if !(minor > SAME && major - minor > SAME) {
        return Err(Error::refused(format!("a slice of a torus with the radii {major} mm and {minor} mm")));
    }
    turn("a slice of a torus", angle, major + minor)
}
