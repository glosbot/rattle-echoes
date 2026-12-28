// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Divide faces.

mod beach_ball;
mod dumbbell;
mod label;
mod tennis_ball;

use crate::Example;
use crate::draw::wires;
use echoes_kernel::{Body, Result, Shapes, topology};

pub(super) const ABOUT: &str = "Divides faces of a body along a curve, a knife or its outline, without changing its \
                                shape. Each part is a face of its own, to colour it or to treat it on its own.";

pub(super) const EXAMPLES: &[Example] = &[beach_ball::EXAMPLE, tennis_ball::EXAMPLE, label::EXAMPLE, dumbbell::EXAMPLE];

/// The edges of a body as thin wires: for faces that meet without a corner, where the shading alone does not show them.
fn edges(shapes: &mut Shapes, body: &Body, thickness: f64) -> Result<Body> {
    let parts = topology(shapes, body)?;
    wires(shapes, parts.edges.iter().map(|edge| &edge.curve), thickness)
}
