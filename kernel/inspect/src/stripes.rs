// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Reflections as numbers: what a polished body would show of a room with striped walls.

use crate::Spot;
use num::{Error, Result, Vec3};
use std::f64::consts::PI;

/// Bright and dark stripes on a ball far away around the body, like the circles of latitude of a globe. A kink between two
/// faces breaks the stripes in their reflection, a jump of the bend gives them a corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stripes {
    /// From the body to the eye, which is far away. It may have any length.
    pub eye: Vec3,
    /// The poles of the ball. It may have any length.
    pub axis: Vec3,
    /// How many stripes there are from pole to pole, bright and dark ones together.
    pub count: f64,
}

impl Stripes {
    /// The number of the stripe that one sees in a place, counted from the pole against `axis`, with the part of it that is
    /// passed: 3.25 is a quarter into the fourth stripe. The value goes on without a jump where the direction of the skin
    /// does. An `Argument` for a direction without a length and a count that is not above 0.
    pub fn at(&self, spot: &Spot) -> Result<f64> {
        let wrong = || Error::argument("stripes need two directions and a number above 0");
        let (eye, axis) = (self.eye.unit().ok_or_else(wrong)?, self.axis.unit().ok_or_else(wrong)?);
        if !(self.count > 0.0) || !self.count.is_finite() {
            return Err(wrong());
        }
        // The look that leaves the eye comes back from the skin in this direction.
        let back = spot.normal * (2.0 * spot.normal.dot(eye)) - eye;
        let from_pole = back.cross(axis).length().atan2(-back.dot(axis));
        Ok(self.count * from_pole / PI)
    }

    /// Whether the stripe in a place is a bright one. The first one is dark.
    pub fn is_bright(&self, spot: &Spot) -> Result<bool> {
        Ok((self.at(spot)?.floor() as i64).rem_euclid(2) == 1)
    }
}
