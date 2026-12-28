// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Where two bodies touch.

mod bearing;
mod dovetail;
mod gear_foot;

use crate::Example;

pub(super) const ABOUT: &str = "Finds the part of their faces that two bodies share where they touch without overlapping, \
                                and hands it back as a surface. Its area is what carries the load, seals the oil or \
                                lets heat through.";

pub(super) const EXAMPLES: &[Example] = &[gear_foot::EXAMPLE, bearing::EXAMPLE, dovetail::EXAMPLE];
