// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Curve that joins two curves smoothly.

mod cam_disc;
mod carafe;
mod comb;
mod coolant_line;

use crate::Example;

pub(super) const ABOUT: &str = "Draws one curve that joins the ends of two others, in the same direction there or with the same \
                                bend as well, so that nobody sees the joint.";

pub(super) const EXAMPLES: &[Example] = &[cam_disc::EXAMPLE, coolant_line::EXAMPLE, carafe::EXAMPLE];
