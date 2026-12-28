// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Digits and signs made of straight bars, as on the display of a calculator.

use crate::draw::{at, polygon, raise};
use echoes_kernel::{Body, Frame, Result, Shapes, Vec3};

/// Where a bar can lie, from one end to the other: the seven of a digit from top to bottom, then those of the signs.
const BARS: [[f64; 4]; 17] = [
    [-1.0, 2.0, 1.0, 2.0],
    [-1.0, 0.0, -1.0, 2.0],
    [1.0, 0.0, 1.0, 2.0],
    [-1.0, 0.0, 1.0, 0.0],
    [-1.0, -2.0, -1.0, 0.0],
    [1.0, -2.0, 1.0, 0.0],
    [-1.0, -2.0, 1.0, -2.0],
    [0.0, 0.3, 0.0, 1.3],
    [0.0, -1.3, 0.0, -0.3],
    [-1.0, 0.6, 1.0, 0.6],
    [-1.0, -0.6, 1.0, -0.6],
    [-0.8, -1.5, 0.8, 1.5],
    [-0.9, -0.9, -0.15, -0.15],
    [0.15, 0.15, 0.9, 0.9],
    [-0.9, 0.9, -0.15, 0.15],
    [0.15, -0.15, 0.9, -0.9],
    [-0.35, -1.6, 0.35, -1.6],
];
/// The bars of the digits from 0 to 9.
pub(super) const DIGITS: [&[usize]; 10] = [
    &[0, 1, 2, 4, 5, 6],
    &[2, 5],
    &[0, 2, 3, 4, 6],
    &[0, 2, 3, 5, 6],
    &[1, 2, 3, 5],
    &[0, 1, 3, 5, 6],
    &[0, 1, 3, 4, 5, 6],
    &[0, 2, 5],
    &[0, 1, 2, 3, 4, 5, 6],
    &[0, 1, 2, 3, 5, 6],
];
/// Clear, clear the entry, divide, times, minus, plus and the point.
pub(super) const SIGNS: [&[usize]; 7] =
    [&[0, 1, 4, 6], &[0, 1, 3, 4, 6], &[11], &[12, 13, 14, 15], &[3], &[3, 7, 8], &[16]];
/// The equals sign.
pub(super) const EQUAL: &[usize] = &[9, 10];

/// Some of the bars above, lying around a point. They do not touch.
pub(super) fn sign(shapes: &mut Shapes, bars: &[usize], middle: Vec3, height: f64) -> Result<Vec<Body>> {
    let (h, t) = (height / 4.0, height / 14.0);
    let one = |bar: &usize| {
        let [a, b, c, d] = BARS[*bar];
        let (from, to) = (at(a, b) * h, at(c, d) * h);
        let along = (to - from).unit().unwrap_or(Vec3::X);
        // Pointed at both ends, so that neighbours meet like tiles with a joint.
        let (from, to, side) = (from + along * (0.2 * t), to - along * (0.2 * t), along.cross(Vec3::Z) * t);
        let (a, b) = (from + along * t, to - along * t);
        let place = Frame { origin: middle, ..Frame::WORLD };
        raise(shapes, &place, &[polygon(&[from, a + side, b + side, to, b - side, a - side])?], 0.3)
    };
    bars.iter().map(one).collect()
}
