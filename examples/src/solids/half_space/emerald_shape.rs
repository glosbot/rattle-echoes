// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The sizes of the emerald: its rows and sides, and its volume without the kernel.

use super::emerald::{BAND, CORNER, Facet, WIDE};
use echoes_kernel::Vec3;
use std::f64::consts::SQRT_2;

/// The rows from the middle outwards: each ends `inset` further in, and climbs at a slope that goes from steep to flat.
pub(super) fn rows(count: u32, inset: f64, steep: f64, flat: f64) -> Vec<(f64, f64)> {
    let mut height = 0.0;
    (1..=count)
        .map(|row| {
            let share = if count == 1 { 0.5 } else { f64::from(row - 1) / f64::from(count - 1) };
            let slope = (steep + (flat - steep) * share).to_radians();
            height += inset / f64::from(count) * slope.tan();
            (inset * f64::from(row) / f64::from(count), height)
        })
        .collect()
}

/// The eight sides seen from above: the way each looks and how far it is from the axis.
pub(super) fn girdle(half: f64) -> Vec<Facet> {
    let diagonal = (half + WIDE - CORNER) / SQRT_2;
    let corner = |x: f64, y: f64| (Vec3::new(x, y, 0.0) * (1.0 / SQRT_2), diagonal);
    vec![
        (Vec3::X, half),
        (-Vec3::X, half),
        (Vec3::Y, WIDE),
        (-Vec3::Y, WIDE),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
    ]
}

/// The volume of the gem from the areas of its level sections. Every section is a rectangle with four corners cut off,
/// its area a polynomial of the second degree in the inset, so Simpson's rule is exact between two kinks.
pub(super) fn expected(half: f64, upper: &[(f64, f64)], lower: &[(f64, f64)]) -> f64 {
    let narrowing = 2.0 - SQRT_2;
    let area = |s: f64| 4.0 * (half - s) * (WIDE - s) - 2.0 * (CORNER - narrowing * s).max(0.0).powi(2);
    let kink = CORNER / narrowing;
    let mut volume = 2.0 * BAND * area(0.0);
    for rows in [upper, lower] {
        let mut from = (0.0, 0.0);
        for &(inset, rise) in rows {
            let steep = (rise - from.1) / (inset - from.0);
            let cuts = [from.0, kink.clamp(from.0, inset), inset];
            for piece in cuts.windows(2) {
                let (a, b) = (piece[0], piece[1]);
                volume += steep * (b - a) / 6.0 * (area(a) + 4.0 * area((a + b) / 2.0) + area(b));
            }
            from = (inset, rise);
        }
    }
    volume
}
