// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Make a body of a mesh.

mod grip;
mod pivot;
mod planter;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a body of a mesh of triangles. Either every triangle becomes a flat face, those \
                                in one plane merged, or the planes, cylinders, cones, balls and rings behind the \
                                triangles are found and the exact part is built again, with \
                                smooth free surfaces over what is left.";

pub(super) const EXAMPLES: &[Example] = &[pivot::EXAMPLE, planter::EXAMPLE, grip::EXAMPLE];
