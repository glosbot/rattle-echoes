// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Join, cut, intersect.

mod clevis;
mod cradle;
mod die;
mod guitar;
mod tee;
mod vaults;

use crate::Example;

pub(super) const ABOUT: &str = "Adds bodies to each other, takes some away from others, or keeps only what they have in \
                                common. Solids and surfaces, one tool or many at once.";

pub(super) const EXAMPLES: &[Example] =
    &[die::EXAMPLE, guitar::EXAMPLE, tee::EXAMPLE, vaults::EXAMPLE, cradle::EXAMPLE, clevis::EXAMPLE];
