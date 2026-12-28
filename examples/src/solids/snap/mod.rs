// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Snap hook and its window.

mod cable_clip;
mod side_buckle;
mod snap_box;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a snap hook: an arm that bends aside and springs back behind an edge. It also \
                                cuts the window for the catch and works out how much the arm is strained.";

pub(super) const EXAMPLES: &[Example] = &[snap_box::EXAMPLE, cable_clip::EXAMPLE, side_buckle::EXAMPLE];
