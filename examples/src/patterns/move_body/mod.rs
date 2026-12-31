// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Move and turn.

mod camp;
mod dominoes;
mod robot_arm;
mod scissor_lift;
mod signpost;

use crate::Example;

pub(super) const ABOUT: &str = "Puts a body somewhere else by a matrix, such as a turn about an axis, or leaves it \
                                and makes a moved copy; solids and surface bodies alike.";

pub(super) const EXAMPLES: &[Example] =
    &[robot_arm::EXAMPLE, scissor_lift::EXAMPLE, dominoes::EXAMPLE, camp::EXAMPLE, signpost::EXAMPLE];
