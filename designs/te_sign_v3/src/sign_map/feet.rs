// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Lengths in feet and inches.

use crate::artwork::INCH;
use cad::python;

/// A length in millimetres as `6'-9 3/4"`, to the nearest 32nd of an inch.
pub fn feet_and_inches(length: f64) -> String {
    let inches = length / INCH;
    let (feet, inches) = ((inches / 12.0).floor(), inches % 12.0);
    let whole = inches.floor();
    let mut part = (python::round((inches - whole) * 32.0, 0) as i64, 32);
    while part.0 > 0 && part.0 % 2 == 0 {
        part = (part.0 / 2, part.1 / 2);
    }
    // A part of 32/32 is an inch more. The original does not carry twelve inches over to the feet, and eight feet come
    // out of the division a hair below 96 inches, so it writes 7'-12" for them.
    let inches = match part {
        (0, _) => format!("{whole}"),
        (1, 1) => format!("{}", whole + 1.0),
        (over, under) if whole == 0.0 => format!("{over}/{under}"),
        (over, under) => format!("{whole} {over}/{under}"),
    };
    format!("{feet}'-{inches}\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_are_shortened() {
        let written = |feet: f64, inches: f64| feet_and_inches((feet * 12.0 + inches) * INCH);
        assert_eq!(written(6.0, 9.75), "6'-9 3/4\"");
        assert_eq!(written(6.0, 5.6625), "6'-5 21/32\"");
        assert_eq!(written(8.0, 2.8), "8'-2 13/16\"");
        assert_eq!(written(3.0, 0.5), "3'-1/2\"");
        assert_eq!(written(8.0, 0.0), "7'-12\"");
        assert_eq!(written(5.0, 0.0), "5'-0\"");
        assert_eq!(written(2.0, 6.99), "2'-7\"");
    }
}
