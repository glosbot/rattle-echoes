// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Numbers with a unit: what a formula gives and a setting takes.

use num::{Error, Result};
use std::f64::consts::PI;
use std::fmt;

/// A number in millimetres and radians, and how often each of the two units is in it: 1 and 0 for a length, 2 and 0 for an
/// area, 0 and 1 for an angle, 0 and 0 for a plain number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quantity {
    /// In millimetres and radians.
    pub value: f64,
    /// The power of the length.
    pub length: i32,
    /// The power of the angle.
    pub angle: i32,
}

/// What one unit is worth in millimetres or radians, with the powers of length and angle.
const UNITS: &[(&str, f64, i32, i32)] = &[
    ("mm", 1.0, 1, 0),
    ("cm", 10.0, 1, 0),
    ("dm", 100.0, 1, 0),
    ("m", 1000.0, 1, 0),
    ("um", 0.001, 1, 0),
    ("µm", 0.001, 1, 0),
    ("in", 25.4, 1, 0),
    ("ft", 304.8, 1, 0),
    ("mil", 0.0254, 1, 0),
    ("deg", PI / 180.0, 0, 1),
    ("°", PI / 180.0, 0, 1),
    ("rad", 1.0, 0, 1),
    ("mm²", 1.0, 2, 0),
    ("mm³", 1.0, 3, 0),
];

impl Quantity {
    /// A number without a unit.
    pub fn plain(value: f64) -> Quantity {
        Quantity { value, length: 0, angle: 0 }
    }

    /// A length in millimetres.
    pub fn length(value: f64) -> Quantity {
        Quantity { value, length: 1, angle: 0 }
    }

    /// An angle in radians.
    pub fn angle(value: f64) -> Quantity {
        Quantity { value, length: 0, angle: 1 }
    }

    /// So many of a unit. `None` for a unit that is not known; the empty text is a plain number.
    pub fn of(value: f64, unit: &str) -> Option<Quantity> {
        if unit.is_empty() {
            return Some(Quantity::plain(value));
        }
        let (_, worth, length, angle) = UNITS.iter().find(|(name, ..)| *name == unit)?;
        Some(Quantity { value: value * worth, length: *length, angle: *angle })
    }

    /// The number in this unit. Refused when the unit measures something else.
    pub fn in_unit(&self, unit: &str) -> Result<f64> {
        let one = Quantity::of(1.0, unit).ok_or_else(|| Error::argument(format!("there is no unit {unit}")))?;
        if !self.is_like(&one) {
            return Err(Error::argument(format!("{} is no number of {}", self.kind(), one.kind())));
        }
        Ok(self.value / one.value)
    }

    /// Whether both measure the same.
    pub fn is_like(&self, other: &Quantity) -> bool {
        (self.length, self.angle) == (other.length, other.angle)
    }

    /// Whether it has no unit.
    pub fn is_plain(&self) -> bool {
        (self.length, self.angle) == (0, 0)
    }

    /// What it measures, in words.
    pub fn kind(&self) -> String {
        match (self.length, self.angle) {
            (0, 0) => "a plain number".into(),
            (1, 0) => "a length".into(),
            (2, 0) => "an area".into(),
            (3, 0) => "a volume".into(),
            (0, 1) => "an angle".into(),
            (length, angle) => format!("mm^{length} rad^{angle}"),
        }
    }
}

impl fmt::Display for Quantity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.length, self.angle) {
            (0, 0) => write!(f, "{}", self.value),
            (1, 0) => write!(f, "{} mm", self.value),
            (2, 0) => write!(f, "{} mm²", self.value),
            (3, 0) => write!(f, "{} mm³", self.value),
            (0, 1) => write!(f, "{} deg", self.value * 180.0 / PI),
            (length, angle) => write!(f, "{} mm^{length} rad^{angle}", self.value),
        }
    }
}
