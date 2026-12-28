// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a sweep can be told beyond its outline and its path.

use geom::{Segment, Surface};
use num::Vec3;

/// What happens where the path has a corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PathCorners {
    /// The walls go on straight ahead until they meet those behind the corner. Between two lines that is a cut half way
    /// between their directions.
    #[default]
    Cut,
    /// On the outer side the outline turns around the corner of the path; on the inner side the walls meet as above.
    Rounded,
    /// The outline goes on as it stands, without a turn: behind the corner its plane is slanted to the path by as much
    /// more as the path turns. OpenCascade calls that "transformed".
    Carried,
}

/// What a guide does to the outline besides turning it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    /// The outline only turns, so that it points to the guide.
    Turn,
    /// It is stretched towards the guide and keeps its width across.
    Stretch,
    /// It grows evenly, so that a point that touches the guide goes on touching it.
    #[default]
    Scale,
}

/// How the outline stands on its way along the path.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stand<'a> {
    /// It keeps its angle to the path and never turns around it more than the bends of the path ask for, or it keeps its
    /// direction in space when `Sweep::keeps_direction` is set.
    #[default]
    Across,
    /// It turns around this direction only, as far as the path does when one looks along the direction. Around the axis
    /// of a screw that is the motion of the screw.
    Upright(Vec3),
    /// It follows the bend of the path: what points to the centre of the curvature goes on pointing there. Refused where
    /// the path does not bend.
    Bent,
    /// It follows a second curve, which it meets in the plane across the path. With `even` it is the point behind the
    /// same share of the length of both curves instead.
    Guide {
        /// Pieces in walking order. It has to reach as far as the path.
        curve: &'a [Segment],
        /// What the guide does to the outline.
        fit: Fit,
        /// Whether the shares of the lengths decide.
        even: bool,
    },
    /// It lies between two curves and follows both, which it meets in the plane across the path. `Fit::Turn` is refused.
    Guides {
        /// Pieces in walking order.
        curves: [&'a [Segment]; 2],
        /// What the guides do to the outline.
        fit: Fit,
    },
    /// It keeps its angle to a surface on or beside which the path runs.
    Face(&'a Surface),
}

/// More about how an outline is carried along a path. The default is what `sweep` does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ways<'a> {
    /// What happens in the corners of the path.
    pub corners: PathCorners,
    /// How the outline stands.
    pub stand: Stand<'a>,
    /// By which angle the sides lean outwards on the way, in radians below a quarter turn, as in `Extrude`: the outline
    /// is offset by the length of the way times the tangent. Only for outlines of lines and arcs.
    pub taper: f64,
    /// How much of the path is used, as shares of its length on both sides of the plane of the outline: behind it, against
    /// the way of the path, and ahead. Most paths begin in that plane, and then the first number says nothing.
    pub behind: f64,
    /// See `behind`.
    pub ahead: f64,
}

impl Default for Ways<'_> {
    fn default() -> Self {
        Ways { corners: PathCorners::Cut, stand: Stand::Across, taper: 0.0, behind: 1.0, ahead: 1.0 }
    }
}
