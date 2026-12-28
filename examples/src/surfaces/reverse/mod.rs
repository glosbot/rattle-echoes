// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Turn a surface around.

mod bush;
mod flag;
mod front;
mod solar;

use crate::Example;

pub(super) const ABOUT: &str = "Makes the other side of a surface body its front. Nothing moves, but whatever follows the \
                                front from then on, such as giving the surface a thickness, goes to the other side.";

pub(super) const EXAMPLES: &[Example] = &[bush::EXAMPLE, flag::EXAMPLE, solar::EXAMPLE];
