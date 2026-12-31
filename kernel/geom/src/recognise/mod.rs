// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Splines that are something simpler: a line, a circle, an ellipse, a plane, a cylinder, a cone, a ball or a ring.
//!
//! Other programs write round shapes as splines, exactly (with weights) or nearly (without). Here such a spline gets its
//! name back.
//!
//! 1. Places all over the spline, with their normals and curvatures, give a first guess of each kind (`guess`).
//! 2. The guess is moved, turned and resized until the squares of the distances are least (`settle`).
//! 3. How far the spline leaves the shape is not only measured at places but bounded everywhere (`bound`): the equation of
//!    a circle or a ball, with the spline put in, is a polynomial whose Bezier numbers enclose it.
//!
//! Every kind is first tried within 1e-6 mm, and only then within the wider limit of the caller, from the simplest kind on.
//! So a cone that hardly opens stays a cone, although a cylinder would lie within the limit, too.

mod bound;
mod curve;
mod guess;
mod round;
mod settle;
mod surface;

pub use curve::curve;
pub use surface::{closest, surface, surface_between};

/// The limit, in millimetres, within which a spline counts as exactly the shape: as in `Surface::same`.
const EXACT: f64 = 1e-6;
/// Rounder than this, in millimetres, nothing is: no program can tell it from a plane.
const LARGEST: f64 = 1e8;

/// A shape with a name in place of a spline.
#[derive(Clone, Debug, PartialEq)]
pub struct Known<T> {
    /// What it is.
    pub shape: T,
    /// No point of the spline lies farther from it than this, in millimetres. It is an upper bound for the whole spline, not
    /// only a distance found at some places.
    pub gap: f64,
}

/// The limits that are tried, one after the other.
fn limits(within: f64) -> Vec<f64> {
    if within > EXACT { vec![EXACT, within] } else { vec![within] }
}

fn check(within: f64) -> num::Result<()> {
    if within > 0.0 && within.is_finite() {
        return Ok(());
    }
    Err(num::Error::refused("a shape is recognised within a distance above 0"))
}
