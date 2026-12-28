// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bend, length and direction of curves and surfaces.

use crate::Example;

mod cam_comb;
mod mountain_road;
mod roller_coaster;
mod shell_roof;

pub(super) const ABOUT: &str = "Tells for any place on a curve or a surface where it is, which way it runs and how much \
                                it bends. It measures lengths along curves and finds the sharpest and the flattest \
                                places.";

pub(super) const EXAMPLES: &[Example] =
    &[roller_coaster::EXAMPLE, cam_comb::EXAMPLE, mountain_road::EXAMPLE, shell_roof::EXAMPLE];
