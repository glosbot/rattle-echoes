// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What bevels and roundings share. Each of them makes a tool along its edge out of exact surfaces, and `body` cuts it
//! away at an outer edge or joins it at an inner one.
//!
//! `site` knows an edge with its two faces, `path` moves a cross-section along it, `skin` reads the triangles beside
//! it, `strips` puts them in order, `wall` lets a ball touch faces that bend, `corner` decides what happens at the
//! ends, `turning` names a corner where an outer edge meets an inner one, and `ball` fills the corner of three
//! roundings. `bevel` and `round` choose the cross-section, a `cut`, and `inward` cuts it off at the axis of a corner
//! that is smaller than a rounding. From there on `step` does the same for both: `work` makes the tools with the help of
//! `tool`, which builds a closed mesh, and `ends` says how far they go on.
//!
//! `unequal` divides a step with a corner where three different radii meet.
//!
//! Where the cross-section changes along the edge there is no such tool. `seam` has another way for those roundings.

mod ball;
mod bevel;
mod chain;
mod corner;
mod cut;
mod ends;
mod halved;
mod inward;
mod path;
mod round;
mod seam;
mod site;
mod skin;
mod step;
mod strips;
mod tool;
mod turning;
mod unequal;
mod wall;
mod work;

pub(crate) use bevel::bevel;
pub(crate) use chain::{chain, run};
pub(crate) use round::round;
pub(crate) use seam::{Found, chosen};

/// Places closer together than this, in millimetres, are one.
const SAME: f64 = 1e-6;
/// How far a tool reaches beyond a round face. The facets of the face lie up to 0.002 mm beside it, and nothing of
/// them may stay behind.
const MARGIN: f64 = 0.005;

/// The sine of about 6 degrees. Tools that cross at less are long, and where their faces cross is not exact.
const SLIGHT: f64 = 0.1;

/// Do two directions of length 1 agree within 1 degree, as in `extrude`?
fn agree(a: num::Vec3, b: num::Vec3) -> bool {
    a.cross(b).length() < 1f64.to_radians().sin() && a.dot(b) > 0.0
}

/// What this module cannot do yet.
fn missing(what: &str) -> num::Error {
    num::Error::missing(what, "feature")
}
