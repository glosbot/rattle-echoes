// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Points and directions in the plane and in space. As points their numbers are millimetres.

use std::ops::{Add, Div, Mul, Neg, Sub};

/// A point or a direction in a plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec2 {
    /// Along the first axis.
    pub x: f64,
    /// Along the second axis, which lies to the left of the first.
    pub y: f64,
}

/// A point or a direction in space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    /// Along the first axis.
    pub x: f64,
    /// Along the second axis.
    pub y: f64,
    /// Along the third axis. The three are right-handed.
    pub z: f64,
}

impl Vec2 {
    /// The origin, or no direction at all.
    pub const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };

    /// From its two numbers.
    pub const fn new(x: f64, y: f64) -> Vec2 {
        Vec2 { x, y }
    }

    /// The product of both lengths and the cosine of the angle between them: 0 at a right angle.
    pub fn dot(self, other: Vec2) -> f64 {
        self.x * other.x + self.y * other.y
    }

    /// The product of both lengths and the sine of the angle from `self` to `other`: positive when `other` lies to the
    /// left. Twice the area of the triangle between them.
    pub fn cross(self, other: Vec2) -> f64 {
        self.x * other.y - self.y * other.x
    }

    /// The length, never below 0. It neither overflows nor vanishes where the squares would.
    pub fn length(self) -> f64 {
        self.x.hypot(self.y)
    }

    /// The same direction with length 1, or `None` for a vector without a direction.
    pub fn unit(self) -> Option<Vec2> {
        let length = self.length();
        if length > 0.0 && length.is_finite() { Some(self / length) } else { None }
    }
}

impl Vec3 {
    /// The origin, or no direction at all.
    pub const ZERO: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
    /// The direction of the first axis, with length 1.
    pub const X: Vec3 = Vec3 { x: 1.0, y: 0.0, z: 0.0 };
    /// The direction of the second axis, with length 1.
    pub const Y: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };
    /// The direction of the third axis, with length 1.
    pub const Z: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

    /// From its three numbers.
    pub const fn new(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3 { x, y, z }
    }

    /// The product of both lengths and the cosine of the angle between them: 0 at a right angle.
    pub fn dot(self, other: Vec3) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// At a right angle to both, as long as the area between them. Seen from its tip, `self` turns counter-clockwise to
    /// `other`. Zero when both run along one line.
    pub fn cross(self, other: Vec3) -> Vec3 {
        Vec3 {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }

    /// The length, never below 0. It neither overflows nor vanishes where the squares would.
    pub fn length(self) -> f64 {
        self.x.hypot(self.y).hypot(self.z)
    }

    /// Whether no coordinate is infinite or not a number.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    /// The same direction with length 1, or `None` for a vector without a direction.
    pub fn unit(self) -> Option<Vec3> {
        let length = self.length();
        if length > 0.0 && length.is_finite() { Some(self / length) } else { None }
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, other: Vec2) -> Vec2 {
        Vec2 { x: self.x + other.x, y: self.y + other.y }
    }
}

impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, other: Vec2) -> Vec2 {
        Vec2 { x: self.x - other.x, y: self.y - other.y }
    }
}

impl Neg for Vec2 {
    type Output = Vec2;
    fn neg(self) -> Vec2 {
        Vec2 { x: -self.x, y: -self.y }
    }
}

impl Mul<f64> for Vec2 {
    type Output = Vec2;
    fn mul(self, factor: f64) -> Vec2 {
        Vec2 { x: self.x * factor, y: self.y * factor }
    }
}

impl Div<f64> for Vec2 {
    type Output = Vec2;
    fn div(self, divisor: f64) -> Vec2 {
        Vec2 { x: self.x / divisor, y: self.y / divisor }
    }
}

impl Add for Vec3 {
    type Output = Vec3;
    fn add(self, other: Vec3) -> Vec3 {
        Vec3 { x: self.x + other.x, y: self.y + other.y, z: self.z + other.z }
    }
}

impl Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, other: Vec3) -> Vec3 {
        Vec3 { x: self.x - other.x, y: self.y - other.y, z: self.z - other.z }
    }
}

impl Neg for Vec3 {
    type Output = Vec3;
    fn neg(self) -> Vec3 {
        Vec3 { x: -self.x, y: -self.y, z: -self.z }
    }
}

impl Mul<f64> for Vec3 {
    type Output = Vec3;
    fn mul(self, factor: f64) -> Vec3 {
        Vec3 { x: self.x * factor, y: self.y * factor, z: self.z * factor }
    }
}

impl Div<f64> for Vec3 {
    type Output = Vec3;
    fn div(self, divisor: f64) -> Vec3 {
        Vec3 { x: self.x / divisor, y: self.y / divisor, z: self.z / divisor }
    }
}
