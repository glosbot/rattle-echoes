// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Curve cut, turned around, begun elsewhere.

mod coaster;
mod racing_circuit;
mod zip;

use crate::Example;

pub(super) const ABOUT: &str = "Takes a curve apart without changing its shape: it cuts it at places or takes a range \
                                of it, turns it around, or lets a closed curve begin at another place.";

pub(super) const EXAMPLES: &[Example] = &[racing_circuit::EXAMPLE, coaster::EXAMPLE, zip::EXAMPLE];
