// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Nearest points.

use crate::Example;

mod painting_robot;
mod pipe_spacers;
mod tank_yard;

pub(super) const ABOUT: &str = "Finds the places where two things come closest to each other: points, curves and \
                                surfaces in any pairing. The places are exact, and the line between them says how much \
                                room is left.";

pub(super) const EXAMPLES: &[Example] = &[painting_robot::EXAMPLE, pipe_spacers::EXAMPLE, tank_yard::EXAMPLE];
