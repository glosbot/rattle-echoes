// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Hollow a mesh.

mod case;
mod mouse;
mod shade;

use crate::Example;

pub(super) const ABOUT: &str = "Gives a mesh of triangles a wall of a given thickness: inside it, so that a solid \
                                part becomes hollow; around it, as a mould or a case; or along an open sheet, which \
                                becomes a plate.";

pub(super) const EXAMPLES: &[Example] = &[mouse::EXAMPLE, case::EXAMPLE, shade::EXAMPLE];
