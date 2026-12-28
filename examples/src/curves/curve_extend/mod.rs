// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Curve made longer.

mod coat_rack;
mod iron_gate;
mod road_ramp;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a curve longer behind its end: straight ahead, on a circle, as it bends itself, or \
                                up to a given point. The old part stays exactly where it was.";

pub(super) const EXAMPLES: &[Example] = &[coat_rack::EXAMPLE, iron_gate::EXAMPLE, road_ramp::EXAMPLE];
