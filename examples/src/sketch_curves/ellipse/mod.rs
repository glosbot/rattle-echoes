// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Ellipse.

mod oval_flange;
mod rolling_wheels;
mod trammel;

use crate::Example;

pub(super) const ABOUT: &str = "Draws an ellipse, or a piece of one, into a sketch. It is given by its centre, the end of one \
                                axis and half of the other one; a piece ends at two angles or at two directions.";

pub(super) const EXAMPLES: &[Example] = &[oval_flange::EXAMPLE, trammel::EXAMPLE, rolling_wheels::EXAMPLE];
