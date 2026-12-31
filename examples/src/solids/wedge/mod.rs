// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Wedge.

mod chapel;
mod hopper;
mod keypad;
mod twisted_tower;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a block between two rectangles: the upper end may be smaller or larger than the \
                                lower one, shifted to the side, turned, or shrunk to a ridge or a tip.";

pub(super) const EXAMPLES: &[Example] = &[hopper::EXAMPLE, chapel::EXAMPLE, keypad::EXAMPLE, twisted_tower::EXAMPLE];
