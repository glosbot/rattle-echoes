// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Curves on a face.

mod banded_lantern;
mod grow_tunnel;
mod mountain_trail;
mod ring_coil;
mod stitched_ball;

use crate::Example;
use crate::draw::{raise, rectangle, rounded_rectangle, wires};
use echoes_kernel::{Body, Error, Frame, Matrix, Result, Shapes, Vec3, curve::Segment};

pub(super) const ABOUT: &str = "Draws a curve flat, as on a map, and lays it onto a face: the two directions of the \
                                drawing become the two directions of the surface.";

pub(super) const EXAMPLES: &[Example] = &[
    stitched_ball::EXAMPLE,
    ring_coil::EXAMPLE,
    mountain_trail::EXAMPLE,
    banded_lantern::EXAMPLE,
    grow_tunnel::EXAMPLE,
];

/// The flat drawing as a card with the curve on it as a wire: what was drawn before it went onto the face. The curves
/// are in millimetres on the card.
fn card(
    shapes: &mut Shapes,
    place: &Frame,
    [low, high]: [Vec3; 2],
    curves: &[Segment],
    wire: f64,
) -> Result<(Body, Body)> {
    let round = if high.x - low.x > 20.0 { rounded_rectangle(low, high, 4.0)? } else { rectangle(low, high)? };
    let paper = raise(shapes, place, &[round], -1.5)?;
    let up = Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin + place.z * (wire * 0.5 + 0.05) };
    let lifted = curves.iter().map(|curve| curve.moved(&up).ok_or_else(|| Error::broken("a card without a plane")));
    let line = wires(shapes, &lifted.collect::<Result<Vec<_>>>()?, wire)?;
    Ok((paper, line))
}
