// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The places for the number plates: a carrier before the opening for the air in front, and a deep place in the rear bumper.
//! A plate of 520 x 110 mm fits into each. The plates themselves are not there.

use crate::drawing::{Axis, Drawing};
use crate::form::{front_floor, rear_bumper};
use crate::kit::{Car, Stage, tag};
use crate::looks::Look;
use crate::panels::cut_of;
use crate::skin::{BACK, FACE};
use crate::solids::{less, one};
use echoes_kernel::{Result, Shapes};

/// The middle of the rear number plate over the ground.
const REAR: f64 = 792.0;
/// The groups of the parts, those of the two bumpers.
const GROUPS: (u32, u32) = (49, 72);

/// The place in the rear bumper, 570 x 135 mm.
pub fn outline(less: f64) -> Drawing {
    let (y, z) = (285.0 - less, 67.5 - less);
    Drawing::rectangle((-y, REAR - z), (y, REAR + z), 18.0 - less)
}

/// The inner edge of a carrier with its middle at a height, and `more` beyond it.
fn field(middle: f64, more: f64) -> Drawing {
    Drawing::rectangle((-261.0 - more, middle - 56.0 - more), (261.0 + more, middle + 56.0 + more), 5.0 + more)
}

/// The front carrier stands with its middle at a height on two of the bars, whose faces lie at the level `bars`.
pub fn front(car: &mut Car, middle: f64, bars: f64) -> Result<()> {
    let rays = |u: f64, v: f64| FACE.straight(272.0 * (2.0 * u - 1.0), 540.0 + 140.0 * v);
    let feet = [-1.0, 1.0].into_iter().flat_map(|y| [-1.0, 1.0].map(|z| (190.0 * y, middle + 21.6 * z)));
    let slice = |shapes: &mut Shapes, levels: (f64, f64), drawing: &Drawing| {
        cut_of(shapes, front_floor, levels, &rays, Axis::X, std::slice::from_ref(drawing), (-1_100.0, -500.0))
    };
    // One slab with a sunk field: a rim and a floor would each have a back of their own, and the two backs would lie on
    // each other almost
    let slab = slice(&mut car.shapes, (0.0, -9.0), &field(middle, 3.0))?;
    let sunk = slice(&mut car.shapes, (6.0, -4.0), &field(middle, 0.0))?;
    let mut all = vec![less(&car.shapes, &slab, &[sunk])?];
    for (y, z) in feet {
        let foot = Drawing::rectangle((y - 30.0, z - 3.5), (y + 30.0, z + 3.5), 1.0);
        all.push(slice(&mut car.shapes, (-8.0, bars), &foot)?);
    }
    let made = one(&car.shapes, &all)?;
    car.add(tag("plate carrier", Look::Black, Stage::Trim, GROUPS.0), &made)
}

/// The rear place has a frame, a back, and a carrier with a rim, in which the plate lies.
pub fn rear(car: &mut Car) -> Result<()> {
    let rays = |u: f64, v: f64| BACK.straight(290.0 * (2.0 * u - 1.0), REAR - 76.0 + 152.0 * v);
    let mut slice = |levels: (f64, f64), drawings: &[Drawing]| {
        cut_of(&mut car.shapes, rear_bumper, levels, &rays, Axis::X, drawings, (3_600.0, 4_300.0))
    };
    let frame = slice((-1.0, -30.0), &[outline(0.3), outline(4.5)])?;
    let back = slice((-26.0, -30.0), &[outline(5.0)])?;
    let slab = slice((-16.5, -25.5), &[field(REAR, 3.0)])?;
    let sunk = slice((-10.0, -20.5), &[field(REAR, 0.0)])?;
    let part = |name, look| tag(name, look, Stage::Trim, GROUPS.1);
    car.add(part("plate frame", Look::Piano), &frame)?;
    car.add(part("plate field", Look::Black), &back)?;
    let carrier = less(&car.shapes, &slab, &[sunk])?;
    car.add(part("plate carrier", Look::Black), &carrier)
}
