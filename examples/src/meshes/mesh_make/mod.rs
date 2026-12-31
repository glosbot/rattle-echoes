// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Triangles for a body.

mod facets;
mod handwheel_three_ways;
mod knob;
mod lamp_foot_levels;
mod lifting_lug_strength;
mod nozzle;
mod pinion;

use crate::Example;

pub(super) const ABOUT: &str = "Every body carries a closed mesh of triangles that stays within 0.002 mm of its exact \
                                surfaces. It is what one sees on the screen and what a printer is given.";

pub(super) const EXAMPLES: &[Example] = &[
    knob::EXAMPLE,
    pinion::EXAMPLE,
    nozzle::EXAMPLE,
    handwheel_three_ways::EXAMPLE,
    lifting_lug_strength::EXAMPLE,
    lamp_foot_levels::EXAMPLE,
];
