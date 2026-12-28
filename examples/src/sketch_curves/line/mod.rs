// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Line.

mod ruled_lamp;
mod set_square;
mod truss_bridge;

use crate::Example;

pub(super) const ABOUT: &str = "Draws a straight line in a sketch, between two points or from its middle and one end. \
                                The points can lie in the plane of the sketch or anywhere in space.";

pub(super) const EXAMPLES: &[Example] = &[truss_bridge::EXAMPLE, set_square::EXAMPLE, ruled_lamp::EXAMPLE];
