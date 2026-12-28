// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Coil.

mod balance;
mod clock;
mod flashlight;
mod peg;
mod pen;

use crate::Example;
use std::f64::consts::{PI, TAU};

pub(super) const ABOUT: &str = "Winds an outline around an axis: a spring of round, square or triangular wire, a flat \
                                spiral, or the springs of catalogues with closed ends, hooks and legs.";

pub(super) const EXAMPLES: &[Example] =
    &[pen::EXAMPLE, flashlight::EXAMPLE, clock::EXAMPLE, balance::EXAMPLE, peg::EXAMPLE];

/// The height from turn to turn at which the middles of two turns of a coil of this radius are `apart` from each other
/// at their nearest places. A tension spring and a torsion spring are wound so, with a little air between the turns.
fn close_pitch(radius: f64, apart: f64) -> f64 {
    // The distance from a point to the turn above it, `angle` before the place straight above.
    let nearest = |pitch: f64| {
        let climb = pitch / TAU;
        let far = |a: f64| (2.0 * radius * (a / 2.0).sin()).hypot(pitch - climb * a);
        let (mut low, mut high) = (0.0, PI / 2.0);
        for _ in 0..200 {
            let third = (high - low) / 3.0;
            if far(low + third) < far(high - third) {
                high -= third;
            } else {
                low += third;
            }
        }
        far(low)
    };
    let (mut low, mut high) = (apart, 2.0 * apart);
    for _ in 0..100 {
        let middle = (low + high) / 2.0;
        if nearest(middle) < apart {
            low = middle;
        } else {
            high = middle;
        }
    }
    high
}
