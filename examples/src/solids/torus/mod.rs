// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Ring.

mod cylinder_seals;
mod gyroscope;
mod steering_wheel;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a ring with a round cross-section from its axis and two radii: that of the circle \
                                and that of the tube. It is the shape of seals, rims and lifting eyes.";

pub(super) const EXAMPLES: &[Example] = &[steering_wheel::EXAMPLE, cylinder_seals::EXAMPLE, gyroscope::EXAMPLE];
