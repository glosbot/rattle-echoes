// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Repair a mesh.

mod chapel;
mod jug;
pub(super) mod skin;
mod truck;

use crate::Example;

pub(super) const ABOUT: &str = "Takes a mesh of triangles as it comes from a file or a scanner and makes a solid of it. \
                                It joins points, turns triangles, drops doubles, closes holes and removes crossings.";

pub(super) const EXAMPLES: &[Example] = &[jug::EXAMPLE, truck::EXAMPLE, chapel::EXAMPLE];
