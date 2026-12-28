// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Areas between curves (profiles).

mod floor_plan;
mod lantern;
mod pump_gasket;
mod stained_glass;

use crate::Example;

pub(super) const ABOUT: &str = "Finds every flat area that the curves of a sketch enclose. Where curves cross, each part \
                                is an area of its own, and areas can be taken one by one or several as one.";

pub(super) const EXAMPLES: &[Example] =
    &[stained_glass::EXAMPLE, floor_plan::EXAMPLE, pump_gasket::EXAMPLE, lantern::EXAMPLE];
