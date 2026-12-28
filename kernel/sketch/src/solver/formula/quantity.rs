// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A value with its unit: millimetres to a power times radians to a power.

use num::{Error, Result};

/// The largest power of a length or an angle that a unit may reach; beyond it a formula is surely a mistake.
const MAX_POWER: i32 = 100;

/// The unit of a value: the powers of millimetres and of radians in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Unit {
    /// Power of the millimetre: 1 for a length, 2 for an area.
    pub length: i32,
    /// Power of the radian: 1 for an angle.
    pub angle: i32,
}

impl Unit {
    /// A bare number.
    pub const NUMBER: Unit = Unit { length: 0, angle: 0 };
    /// A length, in millimetres.
    pub const LENGTH: Unit = Unit { length: 1, angle: 0 };
    /// An angle, in radians.
    pub const ANGLE: Unit = Unit { length: 0, angle: 1 };

    /// The unit for people: "a number", "a length", "mm^2".
    pub(crate) fn describe(self) -> String {
        match (self.length, self.angle) {
            (0, 0) => "a number".to_string(),
            (1, 0) => "a length".to_string(),
            (0, 1) => "an angle".to_string(),
            (l, 0) => format!("a value in mm^{l}"),
            (0, a) => format!("a value in rad^{a}"),
            (l, a) => format!("a value in mm^{l} rad^{a}"),
        }
    }

    /// The unit of `self` to the power of `of` plus `other` to the power of `times`.
    pub(crate) fn combine(self, of: i32, other: Unit, times: i32) -> Result<Unit> {
        let power = |a: i32, b: i32| {
            let sum = i64::from(a) * i64::from(of) + i64::from(b) * i64::from(times);
            match i32::try_from(sum) {
                Ok(p) if (-MAX_POWER..=MAX_POWER).contains(&p) => Ok(p),
                _ => Err(Error::refused("the power of a unit gets too large")),
            }
        };
        Ok(Unit { length: power(self.length, other.length)?, angle: power(self.angle, other.angle)? })
    }
}

/// A value with its unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quantity {
    /// The value in millimetres to the power `unit.length` times radians to the power `unit.angle`.
    pub value: f64,
    /// Its unit.
    pub unit: Unit,
}

impl Quantity {
    /// The value in millimetres. A bare number is taken as millimetres, as in a dimension field. Any other unit is
    /// refused.
    pub fn length(self) -> Result<f64> {
        match self.unit {
            Unit::LENGTH | Unit::NUMBER => Ok(self.value),
            u => Err(Error::refused(format!("a length is needed, not {}", u.describe()))),
        }
    }

    /// The value in radians. A bare number is taken as degrees, as in a dimension field. Any other unit is refused.
    pub fn angle(self) -> Result<f64> {
        match self.unit {
            Unit::ANGLE => Ok(self.value),
            Unit::NUMBER => Ok(self.value.to_radians()),
            u => Err(Error::refused(format!("an angle is needed, not {}", u.describe()))),
        }
    }

    /// The value of a bare number. A length or an angle is refused.
    pub fn number(self) -> Result<f64> {
        match self.unit {
            Unit::NUMBER => Ok(self.value),
            u => Err(Error::refused(format!("a number is needed, not {}", u.describe()))),
        }
    }

    /// The value in millimetres and degrees, the units that people read.
    pub(crate) fn shown(self) -> f64 {
        self.value * (180.0 / std::f64::consts::PI).powi(self.unit.angle)
    }
}

/// The factor to millimetres or radians of a unit written after a number, and its kind.
pub(crate) fn suffix(name: &str) -> Option<(f64, Unit)> {
    let length = |f: f64| Some((f, Unit::LENGTH));
    match name {
        "mm" => length(1.0),
        "cm" => length(10.0),
        "m" => length(1000.0),
        "um" => length(0.001),
        "in" => length(25.4),
        "ft" => length(304.8),
        "deg" => Some((std::f64::consts::PI / 180.0, Unit::ANGLE)),
        "rad" => Some((1.0, Unit::ANGLE)),
        _ => None,
    }
}
