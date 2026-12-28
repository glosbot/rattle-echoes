// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The round piece of ground on which the car stands. It counts as a part, so that a film has a place for its shadow.

use crate::drawing::{Drawing, at};
use crate::kit::{Car, Stage, tag};
use crate::looks::Look;
use crate::plan::GROUND;
use echoes_kernel::{Result, Vec3};

/// Build it.
pub fn build(car: &mut Car) -> Result<()> {
    let (middle, radius, deep) = GROUND;
    let outline = Drawing::sharp(&[(0.0, 0.0), (0.0, deep), (radius, deep), (radius, 0.0)]);
    car.spin(tag("ground", Look::Ground, Stage::Ground, 0), at(middle, 0.0, -deep), Vec3::Z, &outline)
}
