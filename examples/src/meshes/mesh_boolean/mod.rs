// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Join, cut, intersect meshes.

mod boulder;
pub(super) mod facet;
mod gem;
mod grip;
mod mountain;

use crate::Example;

pub(super) const ABOUT: &str = "Joins bodies of flat facets into one, cuts one out of another, or keeps only what two \
                                of them share. The result is a closed mesh again.";

pub(super) const EXAMPLES: &[Example] = &[mountain::EXAMPLE, gem::EXAMPLE, grip::EXAMPLE, boulder::EXAMPLE];
