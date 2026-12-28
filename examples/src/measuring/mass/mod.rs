// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Volume, area, centre, inertia.

mod crankshaft;
mod flywheel;
mod tumbler;
mod tumbler_figure;

use crate::Example;

pub(super) const ABOUT: &str = "Measures a body: its volume, the area of its faces, its centre of mass, its moments of \
                                inertia and the main axes about which it spins without wobbling.";

pub(super) const EXAMPLES: &[Example] = &[flywheel::EXAMPLE, tumbler::EXAMPLE, crankshaft::EXAMPLE];
