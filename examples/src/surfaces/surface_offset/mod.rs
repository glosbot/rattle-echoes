// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Surface at a distance.

mod hull;
mod phone_case;
mod porch_roof;
mod rowing_boat;
mod water_tank;

use crate::Example;

pub(super) const ABOUT: &str = "Copies faces of a body to a given distance. The new faces stay joined, also where \
                                flat, round and freely curved ones meet.";

pub(super) const EXAMPLES: &[Example] =
    &[phone_case::EXAMPLE, rowing_boat::EXAMPLE, water_tank::EXAMPLE, porch_roof::EXAMPLE];
