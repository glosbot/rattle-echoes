// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Half space.

mod emerald;
mod emerald_shape;
mod loaf;
mod sundial;

use crate::Example;

pub(super) const ABOUT: &str = "Divides a body with an endless flat plane. Everything behind the plane and everything in \
                                front of it become bodies of their own.";

pub(super) const EXAMPLES: &[Example] = &[sundial::EXAMPLE, emerald::EXAMPLE, loaf::EXAMPLE];
