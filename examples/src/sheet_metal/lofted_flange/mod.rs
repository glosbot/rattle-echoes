// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Sheet between two outlines.

mod cooker_hood;
mod duct_transition;
mod grain_scoop;
mod pattern;

use crate::Example;

pub(super) const ABOUT: &str = "A lofted flange is one sheet between two outlines in parallel planes, rolled or folded in facets: \
                                transition ducts, hoods, hoppers and chutes. It unrolls into its flat pattern without any \
                                stretching.";

pub(super) const EXAMPLES: &[Example] = &[duct_transition::EXAMPLE, cooker_hood::EXAMPLE, grain_scoop::EXAMPLE];
