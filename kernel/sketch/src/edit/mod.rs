// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Changes of drawn curves: trim, extend, break, join, round and bevel corners, move, copy, turn, mirror and scale, rows
//! and circles of copies.
//!
//! What gets shorter or longer keeps its number and its kind where it can: a circle becomes an arc, and a piece of a
//! spline an exact curve, because no points can be named that would lead to the same piece. An end that nothing else
//! hangs on moves with its point; otherwise the curve gets a new point there and the old one stays where it is. After an
//! error the drawing is as it was.

mod bevel;
mod corner;
mod join;
mod longer;
mod pattern;
mod piece;
mod place;
mod trim;

pub use bevel::{Bevel, bevel_corner};
pub use join::join;
pub use pattern::{Linked, Row, mirror, pattern_around, pattern_rows};
pub use place::{Copies, copy, place, scaling, turning};
pub use trim::{Cut, break_up, extend, extend_to, split, trim};

use crate::Drawing;
use num::Result;

/// The numbers of the points where a curve begins and ends. None for a curve that goes around without a beginning.
pub fn ends_of_curve(drawing: &Drawing, curve: u32) -> Result<Option<[u32; 2]>> {
    Ok(piece::Run::of(drawing, curve)?.ends)
}

pub(crate) use corner::round;
pub(crate) use piece::ends_of;
