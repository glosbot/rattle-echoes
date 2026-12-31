// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Helping planes, axes and points.

mod birdhouse;
mod flange;
mod oil_tank;
mod solar;
mod truss_node;

use crate::Example;

pub(super) const ABOUT: &str = "Planes, axes and points that are no part of any body, only a help: they are placed \
                                beside a face, turned around a line, laid through points or across a path, and \
                                bodies are then built on them.";

pub(super) const EXAMPLES: &[Example] =
    &[flange::EXAMPLE, birdhouse::EXAMPLE, solar::EXAMPLE, oil_tank::EXAMPLE, truss_node::EXAMPLE];
