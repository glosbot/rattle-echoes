// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Ball.

mod ball_joint;
mod bearing;
mod molecule;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a ball from its middle and its radius. Balls are parts of their own, and they are \
                                the tools that hollow out sockets, pockets and dishes.";

pub(super) const EXAMPLES: &[Example] = &[bearing::EXAMPLE, ball_joint::EXAMPLE, molecule::EXAMPLE];
