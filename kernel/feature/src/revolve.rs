// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Areas turned around an axis.

mod aslant;
mod face;
mod profile;
mod thin;
mod until;

use crate::Axis;
use crate::turned::turned;
pub use aslant::{projected_axis, revolve_aslant};
use body::{Body, Shapes};
pub use face::revolve_face;
use geom::Frame;
use num::{Error, Result};
use profile::{Profile, profile};
use sketch::Border;
use std::f64::consts::TAU;
pub use thin::revolve_thin;
pub use until::{RevolveTo, TurnUntil, revolve_thin_to, revolve_to};

/// Outlines turned around an axis in their plane.
#[derive(Clone, Debug, PartialEq)]
pub struct Revolve<'a> {
    /// Places the plane of the outlines: its x, y and z in the coordinates of the body.
    pub place: Frame,
    /// The borders of one area, the outer one counter-clockwise and holes clockwise, or open outlines when `solid` is
    /// false. The area may lie on either side of the axis. Gaps in a border are closed as `area2d::closed` does it, up
    /// to 0.00005 mm; larger ones are refused.
    pub borders: &'a [Border],
    /// In the coordinates of the body, in the plane of the outlines.
    pub axis: Axis,
    /// One end, as an angle in radians from the plane of the outlines, right-handed around the axis.
    pub start: f64,
    /// The other end. The two may come in any order and lie up to one turn apart; a full turn has no ends.
    pub end: f64,
    /// False gives a surface body without ends. Its faces look to the right of the way along the outline.
    pub solid: bool,
}

/// The revolved body. The outline may touch the axis in points and run along it; one that crosses it is refused with the
/// place. What lies on the axis leaves nothing behind.
///
/// Lines and arcs leave planes, cylinders, cones, spheres and tori, also an arc whose centre lies across the axis: that
/// is the inner part of a ring that crosses itself. What ellipses and splines leave behind is an exact spline surface,
/// from the start of the turn to its end. A curve that touches the axis on its way leaves two faces that meet there.
///
/// Outlines of a surface body may not cross or touch each other or themselves, and a closed one gives a tube.
pub fn revolve(shapes: &mut Shapes, step: &Revolve) -> Result<Body> {
    let (low, high) = (step.start.min(step.end), step.start.max(step.end));
    if !(high > low && high - low < TAU + 1e-9) {
        return Err(Error::refused(format!("nothing can be revolved from {} to {} radians", step.start, step.end)));
    }
    let Profile { around, borders, own } = profile(&step.place, step.borders, &step.axis, step.solid)?;
    let angles = (high - low < TAU - 1e-9).then_some((own + low, own + high));
    turned(shapes, &around, &borders, angles, step.solid)
}
