// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! All pieces that several bodies divide each other into.

mod cable;
mod conduit;
mod tanker;
mod venn;

use crate::Example;

pub(super) const ABOUT: &str = "Divides bodies, surfaces and curves by each other into all their pieces at once. One can \
                                then pick the pieces one wants, fill the closed rooms, or keep two materials with their \
                                common wall.";

pub(super) const EXAMPLES: &[Example] = &[venn::EXAMPLE, tanker::EXAMPLE, cable::EXAMPLE, conduit::EXAMPLE];
