// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Point.

mod drill_jig;
mod star_lamp;
mod wall_clock;

use crate::Example;

pub(super) const ABOUT: &str = "Puts points into a sketch. A point has no size of its own: it is a place where something else \
                                goes, such as a hole, a pin or the end of a line.";

pub(super) const EXAMPLES: &[Example] = &[wall_clock::EXAMPLE, star_lamp::EXAMPLE, drill_jig::EXAMPLE];
