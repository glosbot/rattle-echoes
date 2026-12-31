// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Skins through outlines: the surfaces of a loft and of a sweep.
//!
//! A sweep carries one outline along a path. `motion` says how its plane moves, `carried` makes the faces.
//!
//! A loft runs through several outlines. Fusion 360 does not say how it goes between them. These rules were measured on
//! four lofted rings that it exported as STEP files, see the comparison tests; what a rule rests on stands beside it in
//! the code:
//!
//! 1. Pieces of outlines with the same number of pieces belong together, one by one (`matching`).
//! 2. A piece takes the mean of its shares of the sections' lengths along u (`matching`).
//! 3. The sections lie along v by the mean of 14 chords (`surface::places`).
//! 4. Across a section the skin has the direction of the parabola through it and its two neighbours (`along::across`).
//! 5. Pieces that go on smoothly in every section are one face (`surface`).
//!
//! With them the skins lie within 0.0014 mm of Fusion's faces, 0.0003 mm on average, also on the ring that was not used
//! to find them. Nearly all of it is that Fusion's round corners are not quite round.
//!
//! Between two outlines of straight lines with the same number of corners the skin is the straight surface from corner to
//! corner. A solid of five such lofts agrees within 0.00001 mm with the mesh that Fusion wrote of it.
//!
//! Rails or a centre line bend a loft between its sections. `course` finds where such a curve meets them, `pins` where
//! the rails lie on the outline, `guide`, `rails` and `centre` say what they do to the skin. The skin follows them
//! within 0.00001 mm.
//!
//! `joints` finds what belongs together where outlines have different numbers of corners, where the caller joins corners
//! by hand, and where a loft ends in an edge. `start` says where it begins on outlines without corners. `ends` and `fields` give the skin a direction or a curvature at its ends.
//! A straight loft has a row of faces between each two outlines (`bands`). `wall` puts facets on the faces, and
//! `crossing` looks whether the skin crosses itself; its page says what is passed over.
//!
//! Nothing of Fusion's was there to compare with for: two sections of bent curves, different numbers of corners, a point
//! or an edge at the end, conditions at the ends, holes, skins that lead back to their first section, rails, centre
//! lines, and sweeps. What was chosen there stands in the comments, and `tests/judged_loft.rs` holds it against the judges.
//!
//! Facets stay `DISTANCE` from their surface also where a wall is thinner than ten times that and would need finer ones.

mod along;
mod bands;
pub(crate) mod build;
pub(crate) mod carried;
mod centre;
mod course;
mod crossing;
pub(crate) mod curves;
mod ends;
mod fields;
pub(crate) mod grid;
mod guide;
mod joints;
pub(crate) mod long;
mod matching;
pub(crate) mod motion;
mod pins;
mod rails;
pub(crate) mod ring;
mod start;
pub(crate) mod surface;
mod walk;
mod wall;

pub(crate) use build::{Guides, close, finished, skin, store, weave};
pub(crate) use carried::{reach, ridden, wall_of};
pub(crate) use course::{Course, Role};
pub(crate) use motion::{Kind, Ride};
pub(crate) use ring::Outline;
pub(crate) use surface::round;

use num::Vec3;

/// `v` after the shortest turn that takes the direction a to b. Opposite directions leave it as it is.
pub(crate) fn turned(a: Vec3, b: Vec3, v: Vec3) -> Vec3 {
    let (axis, cos) = (a.cross(b), a.dot(b));
    if cos < -0.999_999 {
        return v;
    }
    v + axis.cross(v) + axis.cross(axis.cross(v)) / (1.0 + cos)
}
