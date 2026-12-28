// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The numbers of a font's programs: lengths in 64ths of a pixel, directions in 16384ths, and their rounding.
//!
//! The description of the format leaves the last 64th open. Which way a half goes was found by letting Windows draw some
//! ten thousand invented letters, and it differs from step to step.

/// One pixel, in 64ths.
pub(super) const PIXEL: i32 = 64;

/// The length of a direction, in 16384ths.
pub(super) const UNIT: i32 = 0x4000;

/// A 64th of a pixel, in 16384ths.
const LEAST: i32 = UNIT / PIXEL;

/// Two lengths, or a direction: x and y.
pub(in crate::font) type Pair = [i32; 2];

/// The number 1 for a stretch, which has 16 bits after the point.
pub(in crate::font) const WHOLE: i32 = 1 << 16;

/// `a` times `b` divided by `c`, rounded to the nearest number, halves away from 0. A division by 0 gives the largest one.
pub(in crate::font) fn ratio(a: i32, b: i32, c: i32) -> i32 {
    let (product, by) = (i64::from(a) * i64::from(b), i64::from(c).abs());
    if by == 0 {
        return if product < 0 { -i32::MAX } else { i32::MAX };
    }
    let size = (product.abs() + by / 2) / by;
    clamp(if (product < 0) != (c < 0) { -size } else { size })
}

/// A length times a part of a direction, halves up.
pub(super) fn share(length: i32, part: i32) -> i32 {
    clamp((i64::from(length) * i64::from(part) + i64::from(UNIT) / 2) >> 14)
}

/// A place or a step in a letter that is stretched in x and in y, halves up.
pub(in crate::font) fn stretched(step: Pair, stretch: Pair) -> Pair {
    let part = |i: usize| {
        let product = i64::from(step[i]) * i64::from(stretch[i]);
        clamp((product + i64::from(WHOLE) / 2) >> 16)
    };
    [part(0), part(1)]
}

/// How far a step leads in a direction. Its two parts are rounded each for itself.
pub(super) fn along(step: Pair, direction: Pair) -> i32 {
    share(step[0], direction[0]).wrapping_add(share(step[1], direction[1]))
}

/// The direction of a step, `None` for a step of no length.
pub(super) fn direction(step: Pair) -> Option<Pair> {
    let (x, y) = (f64::from(step[0]), f64::from(step[1]));
    let length = x.hypot(y);
    let part = |v: f64| (v / length * f64::from(UNIT)).round() as i32;
    (length > 0.0).then(|| [part(x), part(y)])
}

pub(super) fn minus(a: Pair, b: Pair) -> Pair {
    [a[0].wrapping_sub(b[0]), a[1].wrapping_sub(b[1])]
}

pub(super) fn clamp(value: i64) -> i32 {
    value.clamp(-i64::from(i32::MAX), i64::from(i32::MAX)) as i32
}

/// How lengths are rounded: to the numbers `phase`, `phase + period`, `phase + 2 period` and so on. `threshold` is what is
/// added before the length is rounded down to one of them. All in 16384ths of a pixel; a period of 0 rounds nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rounding {
    pub period: i32,
    pub phase: i32,
    pub threshold: i32,
}

impl Rounding {
    pub const OFF: Rounding = Rounding { period: 0, phase: 0, threshold: 0 };
    pub const TO_GRID: Rounding = Rounding { period: UNIT, phase: 0, threshold: UNIT / 2 };
    pub const TO_HALF_GRID: Rounding = Rounding { period: UNIT, phase: UNIT / 2, threshold: UNIT / 2 };
    pub const TO_DOUBLE_GRID: Rounding = Rounding { period: UNIT / 2, phase: 0, threshold: UNIT / 4 };
    pub const DOWN_TO_GRID: Rounding = Rounding { period: UNIT, phase: 0, threshold: 0 };
    pub const UP_TO_GRID: Rounding = Rounding { period: UNIT, phase: 0, threshold: UNIT - LEAST };

    /// The rounding that a program describes in one byte (SROUND and S45ROUND). `grid` is a pixel in 16384ths, or half the
    /// diagonal of one. `None` for the period that the format keeps for later: Windows then takes what it finds.
    pub fn described(byte: i32, grid: i32) -> Option<Rounding> {
        let period = match byte >> 6 & 3 {
            0 => grid / 2,
            1 => grid,
            2 => grid * 2,
            _ => return None,
        };
        let phase = period * (byte >> 4 & 3) / 4;
        let threshold = match byte & 15 {
            0 => period - 1,
            steps => (steps - 4) * period / 8,
        };
        Some(Rounding { period, phase, threshold })
    }

    /// The rounded length. It never gets the other sign; but 0 has none, and may become a negative one.
    pub fn of(self, length: i32) -> i32 {
        if self.period <= 0 {
            return length;
        }
        let (period, phase, least) = (i64::from(self.period), i64::from(self.phase), i64::from(LEAST));
        let size = i64::from(length).abs() * least - phase + i64::from(self.threshold);
        let rounded = size.div_euclid(period) * period + phase;
        let rounded = if rounded < 0 && length != 0 { phase } else { rounded };
        let rounded = clamp((rounded + least / 2).div_euclid(least));
        if length < 0 { -rounded } else { rounded }
    }
}
