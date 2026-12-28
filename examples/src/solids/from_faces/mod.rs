// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Body from curved faces.

mod flask;
mod housing;
mod lamp;
mod tank;
mod turned;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a body from single faces, each a piece of a plane or a curved surface with its \
                                borders: from the faces of a file, or from loose faces that are sewn together.";

pub(super) const EXAMPLES: &[Example] = &[flask::EXAMPLE, tank::EXAMPLE, lamp::EXAMPLE, housing::EXAMPLE];
