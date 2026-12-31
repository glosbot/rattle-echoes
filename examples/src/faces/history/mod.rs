// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Which face became which.

mod bracket;
mod camera;
mod cover_steps;
pub(super) mod pick;
mod stand;

use crate::Example;

pub(super) const ABOUT: &str = "Tells for every face of a finished part from which face of the parts before it comes. So \
                                paint, names and sizes stay with their faces when the part is worked on.";

pub(super) const EXAMPLES: &[Example] = &[bracket::EXAMPLE, stand::EXAMPLE, camera::EXAMPLE, cover_steps::EXAMPLE];
