// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the designs of this folder need: a screw to look at, and the volume of a round disc.

use crate::draw::{at, level, raise, rounded_rectangle};
use echoes_kernel::{
    Body, Result, Shapes, Vec3, cut,
    hole::{Head, seat, thread},
    join,
    solid::{End, cone},
};
use std::f64::consts::PI;

/// The volume of a round disc or bar.
pub(super) fn disc(diameter: f64, height: f64) -> f64 {
    PI * diameter * diameter / 4.0 * height
}

/// A screw of this size that stands upright, the upper side of its head at the origin and its shank of this length
/// downwards. It is a little thinner than its seat, so that it does not touch it.
pub(super) fn screw(shapes: &mut Shapes, size: &str, head: Head, length: f64) -> Result<Body> {
    let nominal = thread(size)?.diameter;
    let sunk = seat(size, head)?;
    let wide = sunk.diameter / 2.0 - 0.2;
    let height = if sunk.angle > 0.0 { (sunk.diameter - nominal) / 2.0 / (sunk.angle / 2.0).tan() } else { nominal };
    let neck = Vec3::Z * -height;
    let lower = if sunk.angle > 0.0 { nominal / 2.0 } else { wide };
    let top = cone(shapes, End { centre: neck, radius: lower }, End { centre: Vec3::ZERO, radius: wide })?;
    let tip = Vec3::Z * -(height + length);
    let shank = cone(shapes, End { centre: tip, radius: nominal / 2.0 }, End { centre: neck, radius: nominal / 2.0 })?;
    let whole = join(shapes, &[&shank, &top])?;
    // A slot for the screwdriver.
    let slot = rounded_rectangle(at(-wide, -0.25), at(wide, 0.25), 0.2)?;
    let slot = raise(shapes, &level(-0.45 * nominal), &[slot], nominal)?;
    cut(shapes, &whole, &[&slot])
}
