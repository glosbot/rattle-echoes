// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Throw a curve onto a body.

mod bottle;
mod car;
mod lantern;
mod throw;

use crate::Example;

pub(super) const ABOUT: &str = "Throws curves onto the faces of a body: along a direction, from a point or square to the \
                                faces. The answer is the curves on the faces, to draw, measure or build upon.";

pub(super) const EXAMPLES: &[Example] = &[car::EXAMPLE, lantern::EXAMPLE, bottle::EXAMPLE];
