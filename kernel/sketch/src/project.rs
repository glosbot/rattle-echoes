// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use geom::{Frame, Segment};
use num::{Error, Result, Vec3};

/// What an edge leaves on a sketch plane.
#[derive(Clone, Debug, PartialEq)]
pub enum Shadow {
    /// A curve in the plane of the sketch, in its coordinates.
    Curve(Segment),
    /// The edge runs straight towards the plane.
    Point(Vec3),
}

/// Projects an edge onto the plane of a sketch, straight along the z axis of `place`. The edge is in the coordinates
/// that `place` is given in, the result in those of the sketch.
pub fn project(_place: &Frame, _edge: &Segment) -> Result<Shadow> {
    Err(Error::missing("sketch::project", "sketch"))
}
