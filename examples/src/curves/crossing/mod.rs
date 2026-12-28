// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Where curves and surfaces meet.

mod lens;
mod rosette;
mod shade_sail;

use crate::Example;

pub(super) const ABOUT: &str = "Finds every point where two curves meet, or where a curve goes through a surface, and says \
                                whether they cross there or only touch.";

pub(super) const EXAMPLES: &[Example] = &[shade_sail::EXAMPLE, rosette::EXAMPLE, lens::EXAMPLE];
