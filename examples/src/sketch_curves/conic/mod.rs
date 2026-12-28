// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Conic arc (parabola, hyperbola, by rho).

mod arch_bridge;
mod cooling_tower;
mod solar_cooker;

use crate::draw::wires;
use crate::{Example, Stage};
use echoes_kernel::{Matrix, Result, curve::Segment, moved};

pub(super) const ABOUT: &str = "Draws a piece of an ellipse, a parabola or a hyperbola. A parabola and a hyperbola are \
                                curves of their own; a conic between two ends is set by their tangents and its fullness.";

pub(super) const EXAMPLES: &[Example] = &[solar_cooker::EXAMPLE, cooling_tower::EXAMPLE, arch_bridge::EXAMPLE];

/// Curves as wires, moved to where they are shown.
fn shown(stage: &mut Stage, name: &str, curves: &[Segment], place: &Matrix, thickness: f64) -> Result<()> {
    let flat = wires(&mut stage.shapes, curves, thickness)?;
    let flat = moved(&mut stage.shapes, &flat, place)?;
    stage.mark(name, flat)
}
