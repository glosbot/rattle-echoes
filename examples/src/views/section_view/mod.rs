// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Section through a body.

mod cake;
mod cut;
mod engine;
mod valve;

use crate::Example;

pub(super) const ABOUT: &str = "Gives what a plane cuts out of each solid as flat areas with their holes. The borders are \
                                exact curves, so the areas can be measured, drawn and built upon.";

pub(super) const EXAMPLES: &[Example] = &[valve::EXAMPLE, engine::EXAMPLE, cake::EXAMPLE];
