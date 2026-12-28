// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use std::ops::{Add, Div, Mul, Neg, Sub};

/// No equation depends on more positions and sizes than this.
pub const WIDTH: usize = 12;

/// A value together with its derivatives by the few unknowns that its equation depends on.
#[derive(Clone, Copy, Debug)]
pub struct Number {
    pub value: f64,
    pub slope: [f64; WIDTH],
}

impl Number {
    pub fn constant(value: f64) -> Number {
        Number { value, slope: [0.0; WIDTH] }
    }

    /// `value`, whose derivatives are `a` times those of `self` plus `b` times those of `other`.
    fn chain(self, a: f64, other: Number, b: f64, value: f64) -> Number {
        let mut slope = [0.0; WIDTH];
        for i in 0..WIDTH {
            slope[i] = a * self.slope[i] + b * other.slope[i];
        }
        Number { value, slope }
    }

    fn map(self, value: f64, factor: f64) -> Number {
        self.chain(factor, self, 0.0, value)
    }

    pub fn sqrt(self) -> Number {
        let root = self.value.sqrt();
        self.map(root, 0.5 / root)
    }

    pub fn sin(self) -> Number {
        self.map(self.value.sin(), self.value.cos())
    }

    pub fn cos(self) -> Number {
        self.map(self.value.cos(), -self.value.sin())
    }
}

impl Add for Number {
    type Output = Number;
    fn add(self, other: Number) -> Number {
        self.chain(1.0, other, 1.0, self.value + other.value)
    }
}

impl Sub for Number {
    type Output = Number;
    fn sub(self, other: Number) -> Number {
        self.chain(1.0, other, -1.0, self.value - other.value)
    }
}

impl Mul for Number {
    type Output = Number;
    fn mul(self, other: Number) -> Number {
        self.chain(other.value, other, self.value, self.value * other.value)
    }
}

impl Mul<f64> for Number {
    type Output = Number;
    fn mul(self, factor: f64) -> Number {
        self.map(self.value * factor, factor)
    }
}

impl Div for Number {
    type Output = Number;
    fn div(self, other: Number) -> Number {
        let ratio = self.value / other.value;
        self.chain(1.0 / other.value, other, -ratio / other.value, ratio)
    }
}

impl Neg for Number {
    type Output = Number;
    fn neg(self) -> Number {
        self.map(-self.value, -1.0)
    }
}

/// A position or a direction made of two such numbers.
#[derive(Clone, Copy, Debug)]
pub struct Pair {
    pub x: Number,
    pub y: Number,
}

impl Pair {
    pub fn dot(self, other: Pair) -> Number {
        self.x * other.x + self.y * other.y
    }

    /// Positive when `other` lies to the left.
    pub fn cross(self, other: Pair) -> Number {
        self.x * other.y - self.y * other.x
    }

    /// A pair without length counts as pointing along x, so that two points on one spot can be pulled apart.
    pub fn length(self) -> Number {
        let length = self.x.value.hypot(self.y.value);
        let (a, b) = if length > 0.0 { (self.x.value / length, self.y.value / length) } else { (1.0, 0.0) };
        self.x.chain(a, self.y, b, length)
    }

    /// Its direction as an angle from -pi to pi.
    pub fn angle(self) -> Number {
        let (x, y) = (self.x.value, self.y.value);
        let square = x * x + y * y;
        self.x.chain(-y / square, self.y, x / square, y.atan2(x))
    }

    /// A quarter turn to the left.
    pub fn left(self) -> Pair {
        Pair { x: -self.y, y: self.x }
    }

    pub fn times(self, factor: Number) -> Pair {
        Pair { x: self.x * factor, y: self.y * factor }
    }

    /// Mirrored at the line through zero along `axis`.
    pub fn mirrored(self, axis: Pair) -> Pair {
        axis.times(self.dot(axis) * 2.0 / axis.dot(axis)) - self
    }
}

impl Add for Pair {
    type Output = Pair;
    fn add(self, other: Pair) -> Pair {
        Pair { x: self.x + other.x, y: self.y + other.y }
    }
}

impl Sub for Pair {
    type Output = Pair;
    fn sub(self, other: Pair) -> Pair {
        Pair { x: self.x - other.x, y: self.y - other.y }
    }
}
