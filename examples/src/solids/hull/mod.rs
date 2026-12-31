// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Convex hull.

mod bell_crank;
mod duct;
mod gem_ring;
mod mouse;

use crate::Example;

pub(super) const ABOUT: &str = "Makes the smallest convex solid around bodies and points, as a sheet of rubber pulled \
                                tight around them. Flat faces stay exact; parts of balls, cylinders and cones stay round, \
                                and where it runs from one to another they meet without a kink.";

pub(super) const EXAMPLES: &[Example] = &[bell_crank::EXAMPLE, duct::EXAMPLE, mouse::EXAMPLE, gem_ring::EXAMPLE];
