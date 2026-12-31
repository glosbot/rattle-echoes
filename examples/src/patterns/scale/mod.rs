// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Scale.

mod bearing;
mod doll_shape;
mod dolls;
mod lamp;
mod pagoda;
mod spanners;
mod stretched_dishes;

use crate::Example;

pub(super) const ABOUT: &str = "Makes a body larger or smaller by one factor about a point that stays. Every length \
                                changes by the factor, every area by its square and every volume by its cube. With \
                                a factor of its own along each direction, circles become ellipses.";

pub(super) const EXAMPLES: &[Example] =
    &[dolls::EXAMPLE, spanners::EXAMPLE, pagoda::EXAMPLE, stretched_dishes::EXAMPLE, bearing::EXAMPLE, lamp::EXAMPLE];
