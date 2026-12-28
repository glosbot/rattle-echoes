// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Curve beside a curve.

use crate::Example;

mod model_railway;
mod neon_sign;
mod spiral_stair;

pub(super) const ABOUT: &str = "Makes a curve that runs beside another one at the same distance everywhere, in a plane \
                                or in space. Two of them are the rails of a track, the tubes of a sign or the \
                                handrail of a stair.";

pub(super) const EXAMPLES: &[Example] = &[model_railway::EXAMPLE, spiral_stair::EXAMPLE, neon_sign::EXAMPLE];
