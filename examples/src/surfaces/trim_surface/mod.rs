// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Trim and untrim a surface.

mod door;
mod lamp;
mod mask;
mod on_drum;

use crate::Example;

pub(super) const ABOUT: &str = "Cuts a surface with planes, surfaces, solids or a sketch and keeps the pieces that you \
                                pick. Untrim does the opposite: it gives a face back its holes or its whole outline.";

pub(super) const EXAMPLES: &[Example] = &[mask::EXAMPLE, lamp::EXAMPLE, door::EXAMPLE];
