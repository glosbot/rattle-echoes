// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Take faces away and leave the gap.

mod duct;
mod gearbox;
mod jug;

use crate::Example;

pub(super) const ABOUT: &str = "Takes faces away from a solid and does not close the gap. What is left is a surface \
                                body: a skin without thickness, open where the faces were.";

pub(super) const EXAMPLES: &[Example] = &[jug::EXAMPLE, duct::EXAMPLE, gearbox::EXAMPLE];
