// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where surfaces and curves cross.
//!
//! `surfaces` finds all lines in which two areas cross, `curve_and_surface` and `curve_and_curve` find all places.
//! Nothing is lost by starting in the wrong place: both sides are cut into cells that lie inside the hulls of a few
//! points, pairs of cells whose hulls are apart are dropped, and the others are cut on until at most one line can go
//! through them.
//!
//! Where two surfaces come within `TOUCH` of each other without crossing clearly, that is a `Touch` and no line:
//!
//! - a line on which both have the same tangent plane, as beside a fillet, is a `Touch::Curve`;
//! - so is a border that lies on both where they meet at a sine of 1e-3 or less. Nobody can tell there where they
//!   really cross, so that a crossing line within 0.003 mm beside such a border belongs to it;
//! - a piece shorter than about 1e-5 mm, as where a border only clips a corner, is a `Touch::Point`.
//!
//! A border that lies on both surfaces within `TOUCH` at a larger angle is the line itself, when it goes from border to
//! border: neighbours in a body get their common edge back as it is.

mod area;
mod borders;
mod cells;
mod hits;
mod known;
mod meet;
mod pairs;
mod pieces;
mod search;
mod trace;

#[cfg(test)]
mod more_tests;
#[cfg(test)]
mod tests;

pub(crate) use area::net as window_net;
pub use area::{Area, Borders, TOUCH};
pub use hits::{Common, Hit, Meeting, curve_and_curve, curve_and_surface};
pub use search::surfaces;

use crate::Segment;
use num::Vec3;

/// All that two areas have in common.
#[derive(Clone, Debug, PartialEq)]
pub struct Crossing {
    /// They run along the cross product of both normals, so that B's front is on the left, seen from the front of A.
    /// Each ends where it meets a border or a touching place; the touching place is then in `touches` as well.
    pub lines: Vec<Line>,
    /// Where they meet without crossing clearly.
    pub touches: Vec<Touch>,
    /// Places near which it could not be settled whether the surfaces cross. Whoever needs to know must not guess.
    pub unclear: Vec<Vec3>,
}

/// A line on which two surfaces cross, between two borders or touching places, or all around.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// The line itself, walked in the direction of `Crossing::lines`.
    pub segment: Segment,
    /// The end is the start again.
    pub closed: bool,
    /// The curve is the true one. Otherwise it is a spline of degree 3 whose parameter is nearly the length, at most
    /// `tolerance` from the true line, or a piece of a border that lies on both surfaces within `TOUCH`.
    pub exact: bool,
    /// Places of the line, first to last, with their parameters on both surfaces. Empty for an exact curve.
    pub on: Vec<OnBoth>,
    /// The smallest angle between the surfaces at the places that were looked at.
    pub least_angle: f64,
}

/// A place of a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnBoth {
    /// The parameter of the line.
    pub t: f64,
    /// The point there, in millimetres.
    pub point: Vec3,
    /// u and v on the first surface.
    pub a: (f64, f64),
    /// u and v on the second surface.
    pub b: (f64, f64),
}

/// The surfaces meet here and have the same tangent plane, or have nothing but this place in common.
#[derive(Clone, Debug, PartialEq)]
pub enum Touch {
    /// In one place, or on a line shorter than about 1e-5 mm.
    Point(Vec3),
    /// Along a line.
    Curve {
        /// The line itself.
        segment: Segment,
        /// The end is the start again.
        closed: bool,
        /// The curve is the true one, as in `Line::exact`.
        exact: bool,
    },
    /// They are the same in an area. The points lie in it; they are not its border. None for two endless surfaces that
    /// are the same everywhere.
    Area {
        /// Some points of the area, in millimetres.
        points: Vec<Vec3>,
    },
}
