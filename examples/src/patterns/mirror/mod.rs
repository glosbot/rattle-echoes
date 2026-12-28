// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Mirror.

mod butterfly;
mod gear_housing;
mod pliers;

use crate::Example;

pub(super) const ABOUT: &str = "Makes the mirror image of a body, a step or some faces at a plane, as a body of its \
                                own or joined to the original in one step.";

pub(super) const EXAMPLES: &[Example] = &[pliers::EXAMPLE, gear_housing::EXAMPLE, butterfly::EXAMPLE];
