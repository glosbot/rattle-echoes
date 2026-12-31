// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Thicken a surface to a solid.

mod folded_wing;
mod lantern;
mod layers;
mod moulded_chair;
mod pleated_shade;
mod satellite;
mod wave_lounger;
mod wheelbarrow;

use crate::Example;

pub(super) const ABOUT: &str = "Gives a surface body a wall thickness and so turns it into a solid: to one side of the \
                                surface or to both, over sharp folds and bent faces.";

pub(super) const EXAMPLES: &[Example] = &[
    folded_wing::EXAMPLE,
    pleated_shade::EXAMPLE,
    wave_lounger::EXAMPLE,
    moulded_chair::EXAMPLE,
    wheelbarrow::EXAMPLE,
    lantern::EXAMPLE,
];
