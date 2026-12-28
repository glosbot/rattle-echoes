// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Take faces away and close the gap.

mod enclosure;
mod knob;
mod shade;

use crate::Example;

pub(super) const ABOUT: &str = "Takes chosen faces away from a body. The neighbours grow until the gap is closed, so that \
                                holes, pockets, bosses, roundings and bevels vanish. Without closing, a surface body stays.";

pub(super) const EXAMPLES: &[Example] = &[enclosure::EXAMPLE, knob::EXAMPLE, shade::EXAMPLE];
