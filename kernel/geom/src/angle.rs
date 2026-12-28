// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use std::f64::consts::{PI, TAU};

/// The angle of the direction (x, y), in (-π, π]; 0 when it has no direction.
pub(crate) fn angle(x: f64, y: f64) -> f64 {
    // Adding 0 makes 0 of -0, which atan2 would answer with π.
    let angle = (y + 0.0).atan2(x + 0.0);
    if angle > -PI { angle } else { PI }
}

/// The same angle, moved by whole turns to at most half a turn from `other`.
pub fn angle_near(angle: f64, other: f64) -> f64 {
    angle - ((angle - other) / TAU).round() * TAU
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_a_turn_is_always_positive() {
        assert_eq!(angle(-1.0, 0.0), PI);
        assert_eq!(angle(-1.0, -0.0), PI);
        assert_eq!(angle(-1.0, -1e-30), PI);
        assert_eq!(angle(-0.0, 0.0), 0.0);
        assert_eq!(angle(0.0, -1.0), -PI / 2.0);
    }

    #[test]
    fn near_moves_by_whole_turns() {
        assert_eq!(angle_near(0.5, 0.0), 0.5);
        assert_eq!(angle_near(0.5, TAU), 0.5 + TAU);
        assert_eq!(angle_near(-3.0, 3.0), TAU - 3.0);
    }
}
