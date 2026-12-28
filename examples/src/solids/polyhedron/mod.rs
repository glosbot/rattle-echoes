// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Body from flat faces.

mod diamond;
mod dome;
mod faceted;
mod fox;
mod low_poly;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a body from flat faces, each given by its corners. Faces that share their corners \
                                close up into one solid; a face can have holes.";

pub(super) const EXAMPLES: &[Example] = &[diamond::EXAMPLE, dome::EXAMPLE, fox::EXAMPLE];
