// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Rib and web.

mod bracket;
mod spindle;
mod tray;

use crate::Example;

pub(super) const ABOUT: &str = "Draws an open line and fills everything between it and a body to make a rib, or a whole \
                                net of them as a web. The same line can cut a groove instead, and it can be turned around \
                                an axis to make collars and ring grooves.";

pub(super) const EXAMPLES: &[Example] = &[bracket::EXAMPLE, tray::EXAMPLE, spindle::EXAMPLE];
