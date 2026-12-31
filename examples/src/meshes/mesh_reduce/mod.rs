// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Fewer or better triangles.

use crate::Example;

mod bracket;
mod duck;
mod netted;
mod propeller;
mod wrench;

pub(super) const ABOUT: &str = "Works on a mesh of triangles: fewer of them, no farther from the old skin than a stated \
                                distance; even ones for a simulation; or a smoother skin with the same volume.";

pub(super) const EXAMPLES: &[Example] = &[propeller::EXAMPLE, wrench::EXAMPLE, bracket::EXAMPLE, duck::EXAMPLE];
