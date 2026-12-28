// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Divide a body.

mod balloon;
mod jigsaw;
mod mould;
mod orange;

use crate::Example;

pub(super) const ABOUT: &str = "Cuts a solid or a surface into parts along a plane, a surface or another solid. Nothing \
                                is taken away: every part stays, each as a body of its own.";

pub(super) const EXAMPLES: &[Example] = &[orange::EXAMPLE, mould::EXAMPLE, jigsaw::EXAMPLE, balloon::EXAMPLE];
