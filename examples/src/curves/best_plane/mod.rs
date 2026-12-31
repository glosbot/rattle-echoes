// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Plane and middle line of given things.

mod bearing_foot;
mod exhaust;
mod hopper;

use crate::Example;

pub(super) const ABOUT: &str = "Reads a plane or a line out of what is there: the plane that lies best between many \
                                measured points and the largest distance left, the plane in which some edges lie, and \
                                the middle line of a body that looks like a pipe, as lines and arcs.";

pub(super) const EXAMPLES: &[Example] = &[bearing_foot::EXAMPLE, exhaust::EXAMPLE, hopper::EXAMPLE];
