// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Elliptical cylinder and cone.

mod oval_tin;
mod oval_wheels;
mod stool;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a bar with an oval cross-section: an ellipse with a long and a short radius, \
                                pushed straight along its axis. The kernel does it by extruding an ellipse.";

pub(super) const EXAMPLES: &[Example] = &[oval_tin::EXAMPLE, stool::EXAMPLE, oval_wheels::EXAMPLE];
