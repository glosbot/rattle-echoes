// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The sheet of paper that is wrapped around the lighthouse.

use super::smooth;
use crate::draw::at;
use echoes_kernel::{Result, Vec3, curve::Segment};
use std::f64::consts::{PI, TAU};

/// The unrolled wall of the tower: a piece of a ring around the tip of the cone.
pub(super) struct Sheet {
    /// From the tip to the foot along the wall, and the length of the wall.
    pub tip: f64,
    pub long: f64,
    /// The sine of the angle between wall and axis: a full turn gets smaller by it when the wall is unrolled.
    pub sine: f64,
}

impl Sheet {
    /// A place on the sheet: how far up the wall, and how far around in radians.
    pub fn place(&self, up: f64, around: f64) -> Vec3 {
        let (sin, cos) = (around * self.sine).sin_cos();
        at((self.tip - up) * sin, self.tip - (self.tip - up) * cos)
    }

    /// How far up the wall a stripe is at a part of its way: from above the door to below the balcony.
    pub fn high(&self, part: f64) -> f64 {
        18.0 + (self.long - 21.0) * part
    }

    /// One stripe between two parts of its way.
    pub fn stripe(&self, begin: f64, turns: f64, [from, to]: [f64; 2], back: f64) -> Result<Segment> {
        let place = |step: i32| {
            let part = from + (to - from) * f64::from(step) / 16.0;
            self.place(self.high(part), begin + turns * TAU * part - back)
        };
        smooth(&(0..=16).map(place).collect::<Vec<_>>())
    }

    /// The frame of a round door on the sheet, from the ground over the top and back to the ground.
    pub fn door(&self) -> Result<Segment> {
        let place = |step: i32| {
            let (sin, cos) = (PI * f64::from(step) / 12.0).sin_cos();
            self.place(1.0, 0.0) + at(4.0 * cos, 12.0 * sin)
        };
        smooth(&(0..=12).map(place).collect::<Vec<_>>())
    }
}
