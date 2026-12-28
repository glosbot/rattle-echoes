// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Scale.

mod doll_shape;
mod dolls;
mod pagoda;
mod spanners;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a body larger or smaller by one factor about a point that stays. Every length \
                                changes by the factor, every area by its square and every volume by its cube.";

pub(super) const EXAMPLES: &[Example] = &[dolls::EXAMPLE, spanners::EXAMPLE, pagoda::EXAMPLE];
