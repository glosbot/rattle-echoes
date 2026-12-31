// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Convex hull and Minkowski sum of flat areas.

mod belt_drive;
mod gear_pump;
mod keep_out;

use crate::Example;

pub(super) const ABOUT: &str = "Makes the smallest convex area around curves and points, and the sum of two areas: \
                                every point of one moved by every point of the other. Arcs stay arcs, the straight \
                                pieces touch them tangentially, and holes stay where the other area does not fill them.";

pub(super) const EXAMPLES: &[Example] = &[belt_drive::EXAMPLE, gear_pump::EXAMPLE, keep_out::EXAMPLE];
