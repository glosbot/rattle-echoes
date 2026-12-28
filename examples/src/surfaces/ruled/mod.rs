// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Ruled surface.

mod bus_stop;
mod cooling_tower;
mod herb_box;

use crate::Example;

pub(super) const ABOUT: &str = "Makes surfaces out of straight lines: between two curves, or as strips that leave the edges \
                                of a face along it, square to it, in one direction or at an angle.";

pub(super) const EXAMPLES: &[Example] = &[cooling_tower::EXAMPLE, bus_stop::EXAMPLE, herb_box::EXAMPLE];
