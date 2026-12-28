// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Lines and circles that touch others.

use crate::Example;

mod belt_drive;
mod eccentric_bearing;
mod turntable_drive;

pub(super) const ABOUT: &str = "Finds straight lines and circles that touch given curves exactly: every answer, not \
                                just one. It can also draw the curve on which the centres of all such circles lie.";

pub(super) const EXAMPLES: &[Example] = &[belt_drive::EXAMPLE, eccentric_bearing::EXAMPLE, turntable_drive::EXAMPLE];
