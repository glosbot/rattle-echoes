// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Where curves and surfaces cross.

use crate::Example;

mod drum_on_rollers;
mod fountain;
mod wire_lantern;

pub(super) const ABOUT: &str = "Finds where curves cross each other or go through a surface, and the lines in which two \
                                surfaces cut. Places where they only touch are found too and told apart.";

pub(super) const EXAMPLES: &[Example] = &[wire_lantern::EXAMPLE, fountain::EXAMPLE, drum_on_rollers::EXAMPLE];
