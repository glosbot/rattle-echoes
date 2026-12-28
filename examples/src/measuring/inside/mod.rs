// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Is a point inside.

mod brick_bear;
mod insulated_mug;
mod solar_roof;

use crate::Example;

pub(super) const ABOUT: &str = "Says of any point whether it lies inside the material of a body, outside of it or on its \
                                skin, and whether a place on a surface belongs to a face or to a hole in it.";

pub(super) const EXAMPLES: &[Example] = &[insulated_mug::EXAMPLE, brick_bear::EXAMPLE, solar_roof::EXAMPLE];
