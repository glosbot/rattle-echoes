// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings that reach farther than the faces beside their edge.
//!
//! One rule for all of them: **the rounding stays the surface that the ball leaves between both faces, as if these went on
//! without an end, and whatever else the body has there stays as it is.** So a body with a hole or a pin beside the edge
//! gets the shape that one gets who rounds first and then drills the hole or puts in the pin.
//!
//! - What stands on a face beside an outer edge, or what is hollow below a face beside an inner one, goes on through the
//!   rounding on its own surfaces (`spare`).
//! - Pieces of one edge with a gap between them, as where a hole goes through the edge, get one rounding (`gap`).
//! - Where the ball passes over a whole face and finds the next one behind it, it rolls between that one and the face on
//!   the other side (`cover`).
//!
//! Where the ball takes away an outer edge at the far side of the body, and no face is left for it to rest on, there is no
//! room for it and the rounding is refused.

mod cover;
mod gap;
mod spare;

use geom::{Curve, Segment};
use num::{Vec2, Vec3};

pub(super) use cover::covered;
pub(super) use gap::bridged;
pub(super) use spare::Spare;

/// The rule for pins, walls and holes beside a rounded edge.
pub(super) const SPARED: &str = "a pin or a wall that stands on a face beside a rounded edge, and a hole in it, go on \
                                 through the rounding on their own surfaces, as if they had been made after it";
/// The rule for faces that a ball covers.
pub(super) const COVERED: &str = "a face beside the edge that the ball covers as a whole is taken away together with the \
                                  edge, and the ball rests on the next face behind it";

/// The border through these places of a cross-section.
fn outline(points: &[Vec2]) -> sketch::Border {
    let at = |k: usize| Vec3::new(points[k % points.len()].x, points[k % points.len()].y, 0.0);
    let pieces = (0..points.len()).filter_map(|k| {
        let way = at(k + 1) - at(k);
        Some(Segment { curve: Curve::Line { origin: at(k), direction: way.unit()? }, start: 0.0, end: way.length() })
    });
    pieces.enumerate().map(|(k, piece)| (k as u32, piece)).collect()
}
