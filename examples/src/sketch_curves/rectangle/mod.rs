// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Rectangle.

mod fuse_cabinet;
mod split_keyboard;
mod window;

use crate::Example;

pub(super) const ABOUT: &str = "Draws the four lines of a rectangle at once: along the axes of the sketch from two \
                                corners or from its middle, or turned in any direction from three corners.";

pub(super) const EXAMPLES: &[Example] = &[window::EXAMPLE, split_keyboard::EXAMPLE, fuse_cabinet::EXAMPLE];
