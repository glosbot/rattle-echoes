// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Box.

mod burr_puzzle;
mod drawer_chest;
mod spiral_stair;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a box from the place of its middle, the directions of its three sides and their \
                                lengths. It can stand in space at any slant.";

pub(super) const EXAMPLES: &[Example] = &[drawer_chest::EXAMPLE, spiral_stair::EXAMPLE, burr_puzzle::EXAMPLE];
