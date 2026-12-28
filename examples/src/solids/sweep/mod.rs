// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Sweep along a path.

mod horn;
mod knot;
mod mirror;
mod slide;
mod stair;

use crate::Example;

pub(super) const ABOUT: &str = "Carries a flat outline along a path and makes a body of it: the path can bend, turn \
                                corners or wind, and the outline can turn and grow on its way.";

pub(super) const EXAMPLES: &[Example] =
    &[stair::EXAMPLE, horn::EXAMPLE, knot::EXAMPLE, slide::EXAMPLE, mirror::EXAMPLE];
