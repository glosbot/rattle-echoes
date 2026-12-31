// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Minkowski sum.

mod keep_out;
mod knob;
mod planter;
mod remote;

use crate::Example;

pub(super) const ABOUT: &str = "Moves one body to every point of another and takes all of it. With a ball this grows a \
                                body by the radius and rounds every edge and corner; two flat-faced bodies give a \
                                body with flat faces, such as a chamfered one or the room that a gripper must not \
                                enter. The result is exact.";

pub(super) const EXAMPLES: &[Example] = &[remote::EXAMPLE, knob::EXAMPLE, planter::EXAMPLE, keep_out::EXAMPLE];
