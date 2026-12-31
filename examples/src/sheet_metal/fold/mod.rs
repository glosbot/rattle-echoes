// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Fold and unfold.

mod beside;
mod cable_tray;
mod from_solid;
mod phone_stand;
mod wall_shelf;

use crate::Example;

pub(super) const ABOUT: &str = "Bends a flat sheet along lines and unfolds it again into the pattern that is cut out, with its bend lines \
                               and marks for the press brake. Cuts made in the flat sheet run on across the bends.";

pub(super) const EXAMPLES: &[Example] =
    &[phone_stand::EXAMPLE, cable_tray::EXAMPLE, wall_shelf::EXAMPLE, from_solid::EXAMPLE];
