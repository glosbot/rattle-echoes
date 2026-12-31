// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Ball.

mod ball_joint;
mod bearing;
mod earth_layers;
mod molecule;
mod rod_end;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a ball from its middle and its radius. Balls are parts of their own, and they are \
                                the tools that hollow out sockets, pockets and dishes. A slice by an angle and a zone between two planes are parts of a ball.";

pub(super) const EXAMPLES: &[Example] =
    &[bearing::EXAMPLE, ball_joint::EXAMPLE, molecule::EXAMPLE, earth_layers::EXAMPLE, rod_end::EXAMPLE];
