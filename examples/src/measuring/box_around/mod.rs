// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Box around a body.

mod bracket;
mod crank_throw;
mod crate_of_parts;
mod exact;
mod packed_lever;
mod ring;

use crate::Example;

pub(super) const ABOUT: &str = "Finds the smallest box around a body whose sides run along the axes, or along any other \
                                three axes that are given, from the exact edges and surfaces. It also turns the \
                                box until it is as small as it can be.";

pub(super) const EXAMPLES: &[Example] =
    &[bracket::EXAMPLE, ring::EXAMPLE, crate_of_parts::EXAMPLE, packed_lever::EXAMPLE, crank_throw::EXAMPLE];
