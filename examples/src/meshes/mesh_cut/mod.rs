// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Cut a mesh with a plane.

mod geode;
mod globe;
mod print;

use crate::Example;

pub(super) const ABOUT: &str = "Cuts a mesh of flat facets with a plane into two meshes. Each half is closed again by new \
                                flat faces where the plane went through.";

pub(super) const EXAMPLES: &[Example] = &[globe::EXAMPLE, geode::EXAMPLE, print::EXAMPLE];
