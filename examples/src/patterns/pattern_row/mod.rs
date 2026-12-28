// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Pattern in rows.

mod billiard_rack;
mod bottle_crates;
mod calculator;
mod radiator;
mod signs;

use crate::Example;

pub(super) const ABOUT: &str = "Repeats a body, a step or some faces in straight rows: in one, two or three directions, \
                                by the distance from copy to copy or by the length of the whole row.";

pub(super) const EXAMPLES: &[Example] =
    &[radiator::EXAMPLE, calculator::EXAMPLE, bottle_crates::EXAMPLE, billiard_rack::EXAMPLE];
