// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The units of length that a file can have.

/// A unit of length.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unit {
    /// 25.4 mm. A file that says nothing means these.
    Inch,
    /// What the kernel has.
    #[default]
    Millimetre,
    /// 304.8 mm.
    Foot,
    /// 5280 feet.
    Mile,
    /// 1000 mm.
    Metre,
    /// 1000 m.
    Kilometre,
    /// A thousandth of an inch.
    Mil,
    /// A thousandth of a millimetre.
    Micron,
    /// 10 mm.
    Centimetre,
    /// A millionth of an inch.
    Microinch,
}

/// The unit, its flag, its name in a file, and how many millimetres it has.
const UNITS: [(Unit, i64, &str, f64); 10] = [
    (Unit::Inch, 1, "IN", 25.4),
    (Unit::Millimetre, 2, "MM", 1.0),
    (Unit::Foot, 4, "FT", 304.8),
    (Unit::Mile, 5, "MI", 1_609_344.0),
    (Unit::Metre, 6, "M", 1000.0),
    (Unit::Kilometre, 7, "KM", 1e6),
    (Unit::Mil, 8, "MIL", 0.0254),
    (Unit::Micron, 9, "UM", 0.001),
    (Unit::Centimetre, 10, "CM", 10.0),
    (Unit::Microinch, 11, "UIN", 2.54e-5),
];

impl Unit {
    /// How many millimetres one of it has.
    pub fn millimetres(self) -> f64 {
        self.row().3
    }

    /// Its number and its name in a file.
    pub(super) fn words(self) -> (i64, &'static str) {
        (self.row().1, self.row().2)
    }

    fn row(self) -> &'static (Unit, i64, &'static str, f64) {
        UNITS.iter().find(|row| row.0 == self).unwrap_or(&UNITS[1])
    }

    pub(super) fn from_flag(flag: f64) -> Option<Unit> {
        UNITS.iter().find(|row| row.1 as f64 == flag).map(|row| row.0)
    }

    pub(super) fn from_name(name: &str) -> Option<Unit> {
        let name = name.trim().to_ascii_uppercase();
        let name = if name == "INCH" { "IN" } else { &name };
        UNITS.iter().find(|row| row.2 == name).map(|row| row.0)
    }
}
