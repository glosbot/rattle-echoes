// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Helix and spiral.

mod antenna;
mod push_button;
mod spiral_stair;

use crate::Example;
use crate::draw::rectangle;
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::Helix,
    solid::{Sweep, sweep},
};

pub(super) const ABOUT: &str = "Makes a curve that winds around an axis: up a cylinder or a cone like a screw, or flat like \
                                a spiral. Other operations then run a wire, a rail or a tube along it.";

pub(super) const EXAMPLES: &[Example] = &[push_button::EXAMPLE, spiral_stair::EXAMPLE, antenna::EXAMPLE];

/// The bare curve as a thin wire of square section, so that one sees it beside the part.
fn bare(shapes: &mut Shapes, helix: &Helix, thickness: f64) -> Result<Body> {
    let path = helix.segment(1e-4)?;
    let [start, way, ..] = helix.derivatives(0.0);
    let across = Vec3::Z.cross(way);
    let place = Frame::new(start, way, across).ok_or_else(|| Error::broken("a helix without a start"))?;
    let half = Vec3::new(thickness / 2.0, thickness / 2.0, 0.0);
    let section = rectangle(-half, half)?;
    let step = Sweep {
        place,
        borders: std::slice::from_ref(&section),
        path: std::slice::from_ref(&path),
        keeps_direction: false,
        twist: 0.0,
        scale: 1.0,
        solid: true,
    };
    sweep(shapes, &step)
}
