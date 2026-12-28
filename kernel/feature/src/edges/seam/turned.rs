// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The end of a rounding where the edge goes on in the same direction, but on the other side: a raised part of the body
//! begins there. One of the two faces beside the edge goes on past that place, and the rounding ends at the side of the
//! raised part, as `corner` does it for lines and circles.

use super::super::missing;
use super::cap::{Cap, Knot, Now};
use super::roll::{Stop, Touch, Way};
use super::trace::Rolling;
use num::{Error, Result};

/// Where such an end is: the side of the raised part, and the face beside the edge that goes on.
#[derive(Clone, Copy, Debug)]
pub(super) struct Across {
    pub face: u32,
    pub beside: u32,
}

fn odd() -> Error {
    missing("a rounding that ends at a raised part of the body of this shape")
}

impl Way<'_, '_> {
    /// The end of the chain, once the ball has come to the end of the face that does not go on.
    pub fn turned_cap(
        &self,
        rolling: &mut Rolling,
        touches: [Touch; 2],
        stop: &Stop,
        Across { face, beside }: Across,
    ) -> Result<Cap> {
        let (Some((edge, forward)), Some(faces)) = (self.ring.edges.last(), self.ring.faces.last()) else {
            return Err(Error::broken("a chain without edges"));
        };
        let on = faces.iter().position(|other| *other == beside).ok_or_else(odd)?;
        let leaves = self.topology.edges[stop.edge as usize].faces.contains(&face);
        if touches != faces.map(Touch::Face) || stop.side == on || !leaves {
            return Err(odd());
        }
        let ends = self.topology.edges[*edge as usize].corners.ok_or_else(odd)?;
        let corner = ends[usize::from(*forward)];
        let passing = self.passing(rolling, on, face, corner)?;
        let place = passing.touch[on];
        let now = Now::Longer(corner, self.along_both(corner, [beside, face], place)?);
        let mut knots = vec![
            Knot { edge: *edge, place, now },
            Knot { edge: stop.edge, place: stop.place.touch[stop.side], now: Now::Shorter(stop.at) },
        ];
        if on == 1 {
            knots.reverse();
        }
        self.closed(rolling, &[passing, stop.place], &[face], knots, Vec::new())
    }
}
