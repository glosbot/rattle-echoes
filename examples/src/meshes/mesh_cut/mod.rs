// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Cut a mesh with a plane.

mod geode;
mod globe;
mod hull;
mod island;
mod print;

use crate::Example;

pub(super) const ABOUT: &str = "Cuts a mesh of flat facets with a plane into two meshes. Each half is closed again by new \
                                flat faces where the plane went through. A mesh can also be cut into outlines: the lines \
                                in which one plane or a stack of them goes through it, with their lengths and areas.";

pub(super) const EXAMPLES: &[Example] =
    &[globe::EXAMPLE, geode::EXAMPLE, print::EXAMPLE, hull::EXAMPLE, island::EXAMPLE];
