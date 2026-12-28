// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bends of a surface.

mod cross;
mod mouse;
mod saddle_stool;
mod swim_ring;

use crate::Example;

pub(super) const ABOUT: &str = "Says how a surface bends at a point: the radius of the strongest and of the weakest \
                                bend through it, and in which two directions they lie.";

pub(super) const EXAMPLES: &[Example] = &[saddle_stool::EXAMPLE, mouse::EXAMPLE, swim_ring::EXAMPLE];
