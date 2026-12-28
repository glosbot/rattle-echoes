// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Sweep of a body.

mod gripper;
mod kitchen;
mod milling;

use crate::Example;

pub(super) const ABOUT: &str = "Makes the room that a body passes through while it moves along a path, so that one can cut it out \
                                or see what stands in its way.";

pub(super) const EXAMPLES: &[Example] = &[kitchen::EXAMPLE, milling::EXAMPLE, gripper::EXAMPLE];
