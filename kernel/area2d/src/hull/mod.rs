// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The convex hull and the Minkowski sum of flat areas, both exact.
//!
//! The hull of curves and points: first the convex hull of dense points on them, then the straight pieces of that hull
//! are moved by Newton's method until they touch the curves, and last every piece of the result is checked against
//! all curves. What is wrong is done again with more points.

mod build;
mod convolve;
mod minkowski;
mod samples;
mod solve;
#[cfg(test)]
mod tests;
mod walk;

pub use minkowski::minkowski;

use crate::{Border, closed};
use geom::Segment;
use num::{Error, Result, Vec2};
use samples::Cloud;

/// The number of the straight pieces that a hull adds.
pub const BRIDGE: u32 = u32::MAX;
/// How far anything may lie outside the hull, and how far from a line points still lie on it, in millimetres.
const OUTSIDE: f64 = 1e-7;
/// How far the first dense points may lie from the curves, in millimetres; each further round takes a quarter.
const DENSE: f64 = 0.002;
/// The most rounds with ever denser points.
const ROUNDS: usize = 4;

/// The smallest convex area around curves and points in the plane z = 0: one closed border, counter-clockwise.
///
/// Pieces of the given curves keep curve and number; the straight lines between them have the number [`BRIDGE`]. A
/// given line that lies on the hull as a whole keeps its number there. Bridges touch round curves tangentially. A whole
/// circle or ellipse that holds everything else comes back as it was given, or the other way round. The curves need not
/// be closed or connected. Corners closer than 0.0000001 mm to the line between their neighbours are left out.
///
/// Refused: no input, a curve or point outside the plane z = 0 or not finite, and input that lies on one line.
pub fn hull(curves: &[(u32, Segment)], points: &[Vec2]) -> Result<Border> {
    check(curves, points)?;
    let mut distance = DENSE;
    for _ in 0..ROUNDS {
        let cloud = Cloud::new(curves, points, distance)?;
        let border = build::border(&cloud)?;
        let border = closed(&border)?;
        if solve::holds(&cloud, &border)? {
            return Ok(border);
        }
        distance /= 4.0;
    }
    Err(Error::limit("the convex hull of these curves could not be found within 0.0000001 mm"))
}

fn check(curves: &[(u32, Segment)], points: &[Vec2]) -> Result<()> {
    if curves.is_empty() && points.is_empty() {
        return Err(Error::refused("a convex hull needs curves or points"));
    }
    if points.iter().any(|p| !(p.x.is_finite() && p.y.is_finite())) {
        return Err(Error::refused("a point of a convex hull is infinite or not a number"));
    }
    for (_, segment) in curves {
        let (low, high) = segment.bounds();
        if !(low.x.is_finite() && low.y.is_finite() && high.x.is_finite() && high.y.is_finite()) {
            return Err(Error::refused("a curve of a convex hull is infinite or not a number"));
        }
        if low.z.abs() > OUTSIDE || high.z.abs() > OUTSIDE {
            return Err(Error::refused("the curves of a flat convex hull lie in the plane z = 0"));
        }
    }
    Ok(())
}
