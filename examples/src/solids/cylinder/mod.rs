// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Cylinder and cone.

mod engine;
mod layer_cake;
mod spindle;
mod table_lamp;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a round bar between two points, each end with a radius of its own. With the same \
                                radius at both ends it is a cylinder, with two it is a cone, and with 0 it ends in a tip. It may also be only a slice, by an angle.";

pub(super) const EXAMPLES: &[Example] = &[spindle::EXAMPLE, table_lamp::EXAMPLE, engine::EXAMPLE, layer_cake::EXAMPLE];
