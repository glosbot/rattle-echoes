// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Replace a face.

mod birdhouse;
mod dish;
mod saddle;

use crate::Example;

pub(super) const ABOUT: &str = "Puts another surface in the place of a face: a plane, the surface of a face of another \
                                part, or a whole surface body. The walls around the face grow or shrink to meet it.";

pub(super) const EXAMPLES: &[Example] = &[saddle::EXAMPLE, dish::EXAMPLE, birdhouse::EXAMPLE];
