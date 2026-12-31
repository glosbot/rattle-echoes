// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Lattices and volume bodies.

mod cooler;
mod hip;
mod rod;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a closed mesh of all points where a function in space is below 0: walls and halves \
                                of a gyroid, bars that repeat, or any mixture, alone or as the filling of a solid.";

pub(super) const EXAMPLES: &[Example] = &[cooler::EXAMPLE, rod::EXAMPLE, hip::EXAMPLE];
