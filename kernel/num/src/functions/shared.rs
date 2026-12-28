// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0
// From Rattle (https://github.com/anthropics/rattle), commit 3237c1496bb7, library/core/src/num/elementary/common.rt.
// Changed for this kernel on 2026-12-23: plain Rust and functions of its own, without the contracts.

//! What the functions share.

use super::pair::Double;

/// 2^-30. Below it, an odd function that starts with `x + x^3` rounds to `x`.
pub(super) const SMALL: f64 = 9.313225746154785e-10;

/// 2^-60, the same for a function that starts with `x + x^2`.
pub(super) const TINY: f64 = 8.673617379884035e-19;

/// Adding this, 1.5 * 2^52, rounds to a whole number, which is then in the low bits.
pub(super) const WHOLE: f64 = 6755399441055744.0;

/// Whether the size of `x` is from `low` up to `high`, which have few digits. On bits, that takes one comparison.
#[inline(always)]
pub(super) fn is_between(x: f64, low: f64, high: f64) -> bool {
    leading_bits(x).wrapping_sub(leading_bits(low)) < leading_bits(high).wrapping_sub(leading_bits(low))
}

/// The 32 bits after the sign.
#[inline(always)]
fn leading_bits(x: f64) -> u32 {
    (x.to_bits() >> 31) as u32
}

#[inline]
pub(super) fn rounded(x: Double) -> f64 {
    x.high + x.low
}

/// `a + b * x + c * x^2 + d * x^3`
#[inline]
pub(super) fn cubic(x: f64, a: f64, b: f64, c: f64, d: f64) -> f64 {
    (x * x).mul_add(x.mul_add(d, c), x.mul_add(b, a))
}

/// 1 or -1, with the sign of `x`.
#[inline]
pub(super) fn sign(x: f64) -> f64 {
    1f64.copysign(x)
}

/// A number of this size with the sign of `x`.
#[inline]
pub(super) fn signed(x: f64, size: f64) -> f64 {
    1f64.copysign(x) * size
}
