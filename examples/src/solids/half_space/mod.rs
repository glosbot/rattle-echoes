// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Half space.

mod emerald;
mod emerald_shape;
mod loaf;
mod sundial;
mod thermos;

use crate::Example;

pub(super) const ABOUT: &str = "Divides a body with an endless flat plane. Everything behind the plane and everything in \
                                front of it become bodies of their own. The half space itself can be a body too, which other bodies are cut with.";

pub(super) const EXAMPLES: &[Example] = &[sundial::EXAMPLE, emerald::EXAMPLE, loaf::EXAMPLE, thermos::EXAMPLE];
