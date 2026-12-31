// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Elliptical cylinder and cone.

mod oval_tin;
mod oval_wheels;
mod stool;
mod wash_tub;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a bar with an oval cross-section: an ellipse with a long and a short radius, \
                                pushed straight along its axis. With another size at its upper end it is an elliptical cone, which may end in a tip.";

pub(super) const EXAMPLES: &[Example] = &[oval_tin::EXAMPLE, stool::EXAMPLE, oval_wheels::EXAMPLE, wash_tub::EXAMPLE];
