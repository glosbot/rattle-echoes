// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Areas on a round wall, to check what the drills and punches of the lamp took.

use std::f64::consts::PI;

/// The area that a drill of this radius takes from the wall: every strip of the hole, seen along the drill, is longer
/// on the round wall by r / sqrt(r^2 - y^2).
pub(super) fn hole_area(round: f64, radius: f64) -> f64 {
    sum(|t| 2.0 * radius * radius * t.cos().powi(2) * round / (round * round - (radius * t.sin()).powi(2)).sqrt())
}

/// The area of an arched window on the wall: the straight part is a strip of the wall, the arch half a drill hole.
pub(super) fn window_area(round: f64, half: f64, straight: f64) -> f64 {
    2.0 * round * (half / round).asin() * straight + hole_area(round, half) / 2.0
}

/// The integral over a quarter turn on each side, by the middle of many small steps.
fn sum(of: impl Fn(f64) -> f64) -> f64 {
    let steps = 2000;
    let width = PI / f64::from(steps);
    (0..steps).map(|i| of((f64::from(i) + 0.5) * width - PI / 2.0)).sum::<f64>() * width
}
