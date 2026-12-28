// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Pattern around an axis.

mod car_wheel;
mod ferris_wheel;
mod pressure_gauge;
mod spiral_stair;

use crate::Example;

pub(super) const ABOUT: &str = "Repeats a body, a step or some faces around an axis: over a full turn or a part of it, \
                                turning with it or staying upright, and also upwards as on a staircase.";

pub(super) const EXAMPLES: &[Example] =
    &[ferris_wheel::EXAMPLE, spiral_stair::EXAMPLE, car_wheel::EXAMPLE, pressure_gauge::EXAMPLE];
