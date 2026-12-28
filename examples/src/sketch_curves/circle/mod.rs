// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Circle.

mod ball_bearing;
mod pump_cover;
mod pump_parts;
mod rose_window;

use crate::Example;

pub(super) const ABOUT: &str = "Draws a circle: from its centre and radius, through points, or so that it touches curves \
                                that are there already.";

pub(super) const EXAMPLES: &[Example] = &[pump_cover::EXAMPLE, ball_bearing::EXAMPLE, rose_window::EXAMPLE];
