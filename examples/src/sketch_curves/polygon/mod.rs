// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Regular polygon.

mod bolt_and_spanner;
mod pencil_cup;
mod tile_tray;

use crate::Example;

pub(super) const ABOUT: &str = "Draws a polygon whose sides are all equally long and whose angles are all the same, \
                                around or inside a circle, or with one side given.";

pub(super) const EXAMPLES: &[Example] = &[bolt_and_spanner::EXAMPLE, pencil_cup::EXAMPLE, tile_tray::EXAMPLE];
