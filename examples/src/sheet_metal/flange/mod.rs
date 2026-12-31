// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Flanges.

mod bracket;
mod enclosure;
mod tray;

use crate::Example;

pub(super) const ABOUT: &str = "A flange turns up a strip of a flat sheet. One can make it at an edge, along a whole \
                                line at once, or at several edges with the corners closed, and the flat pattern follows.";

pub(super) const EXAMPLES: &[Example] = &[enclosure::EXAMPLE, tray::EXAMPLE, bracket::EXAMPLE];
