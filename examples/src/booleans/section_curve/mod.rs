// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Curve in which two bodies cross.

mod conic;
mod pipe_saddle;
mod volcano;

use crate::Example;

pub(super) const ABOUT: &str = "Finds the lines in which two bodies, surfaces or curves cross, as exact curves, and what \
                                a plane cuts out of a body, as flat areas with their holes.";

pub(super) const EXAMPLES: &[Example] = &[pipe_saddle::EXAMPLE, conic::EXAMPLE, volcano::EXAMPLE];
