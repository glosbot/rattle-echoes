// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Numbers that are random and the same on every computer: xorshift.

use num::{Matrix, Vec3};
use std::f64::consts::TAU;

/// The dice and the factor of all sizes.
pub struct Dice(u64, f64);

impl Dice {
    pub fn new(seed: u64, scale: f64) -> Dice {
        // Seeds beside each other begin far from each other
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, scale);
        for _ in 0..8 {
            dice.next();
        }
        dice
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// From `low` to `high`, to a tenth as a size in a drawing has it.
    pub fn size(&mut self, low: f64, high: f64) -> f64 {
        (self.real(low, high) * self.1 * 10.0).round() / 10.0
    }

    /// The factor of all sizes: 1, or 0.25 for the small bodies of the quick test.
    pub fn scale(&self) -> f64 {
        self.1
    }

    pub fn real(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * ((self.next() >> 11) as f64 / (1u64 << 53) as f64)
    }

    /// From 0 to `count` - 1.
    pub fn whole(&mut self, count: u32) -> u32 {
        (self.next() % u64::from(count)) as u32
    }

    pub fn coin(&mut self) -> bool {
        self.whole(2) == 1
    }

    /// Any direction, of length 1.
    pub fn direction(&mut self) -> Vec3 {
        let z = self.real(-1.0, 1.0);
        let (sin, cos) = self.real(0.0, TAU).sin_cos();
        let wide = (1.0 - z * z).sqrt();
        Vec3::new(wide * cos, wide * sin, z)
    }

    /// Any turn about the origin.
    pub fn rotation(&mut self) -> Matrix {
        let z = self.direction();
        let mut x = self.direction();
        while z.cross(x).length() < 0.1 {
            x = self.direction();
        }
        let y = z.cross(x).unit().unwrap();
        Matrix { x: y.cross(z).unit().unwrap(), y, z, origin: Vec3::ZERO }
    }
}
