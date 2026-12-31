// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies put in from outside.

mod carved_tray;
mod cooled_board;
mod linked_wheels;
mod mountain;
mod wave_vase;

use crate::Example;

pub(super) const ABOUT: &str = "Takes a body that a program has computed, point by point, into the design. From then on it \
                                is a body like any other: it can be drilled, cut, joined and measured.";

pub(super) const EXAMPLES: &[Example] =
    &[mountain::EXAMPLE, wave_vase::EXAMPLE, carved_tray::EXAMPLE, cooled_board::EXAMPLE, linked_wheels::EXAMPLE];
