//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//
//
// Double-precision 2^x function.
//
// Copyright (c) 2018, Arm Limited.
// SPDX-License-Identifier: MIT
//
// Correctly-rounded power function for two binary64 values.
//
// Copyright (c) 2022-2025 CERN and Inria
// Authors: Tom Hubrecht and Paul Zimmermann
//
// This file is part of the CORE-MATH project
// (https://core-math.gitlabpages.inria.fr/).
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.
// Modified by Anthropic, 2026-12-14
// From Rattle (https://github.com/anthropics/rattle), commit 3237c1496bb7, library/core/src/num/elementary/exp.rt.
// Changed for this kernel on 2026-12-23: plain Rust and functions of its own, without the contracts.

//! The exponential, and the hyperbolic functions that are made of it.
//!
//! A table has 128 powers of two, and a short series covers the gap between them.

use super::pair::{Double, sum};
use super::powers::power;
use super::shared::{SMALL, WHOLE, is_between, rounded};
use std::f64::consts::{LN_2, LOG2_E};

/// Below this size, neither e^x nor its error leaves the normal floats.
const MODERATE: f64 = 660.0;

/// A step is ln(2) / 128. These are its reciprocal, the float nearest to its negative, and what that leaves.
const PER_STEP: f64 = 184.6649652337873;
const STEP_BACK: f64 = -0.0054152123481245725;
const STEP_BACK_LOW: f64 = -1.8117553233174215e-19;

/// The coefficients of r^2 to r^5 in a polynomial that is fitted to e^r, for r up to half a step in size.
const SECOND: f64 = 0.49999999999996786;
const THIRD: f64 = 0.16666666666666013;
const FOURTH: f64 = 0.041666680840901874;
const FIFTH: f64 = 0.008333335661017795;

/// 2^-300
const LEAST_SQUARE: f64 = 4.909093465297727e-91;

/// `e^x`. It is infinite above 709.78 and 0 below -745.13.
pub fn exp(x: f64) -> f64 {
    if x.abs() < 700.0 {
        exp_near(x)
    } else if x < -746.0 {
        0.0
    } else if x >= 800.0 {
        f64::INFINITY
    } else {
        let (value, k) = exp_parts(x);
        scale(value, k)
    }
}

/// The hyperbolic sine, `(e^x - e^-x) / 2`.
pub fn sinh(x: f64) -> f64 {
    let size = x.abs();
    if size < SMALL {
        return x;
    }
    let value = if is_between(x, SMALL, MODERATE) {
        let (up, down) = halves(size);
        let (high, low) = sum(up.high, -down.high);
        high + (low + (up.low - down.low))
    } else {
        half_exp(size)
    };
    if x.is_sign_negative() { -value } else { value }
}

/// The hyperbolic cosine, `(e^x + e^-x) / 2`.
pub fn cosh(x: f64) -> f64 {
    let size = x.abs();
    if size < SMALL {
        1.0
    } else if size < MODERATE {
        cosh_near(size)
    } else {
        half_exp(size)
    }
}

/// An exponent of e as a whole number of steps, and a rest of at most half a step.
struct Steps {
    count: f64,
    /// Its low bits are those of the count.
    bits: u64,
    /// It lacks `count * STEP_BACK_LOW`.
    rough: f64,
}

#[inline]
fn steps_in(x: f64) -> Steps {
    let shifted = x.mul_add(PER_STEP, WHOLE);
    let count = shifted - WHOLE;
    Steps { count, bits: shifted.to_bits(), rough: count.mul_add(STEP_BACK, x) }
}

/// The rows of 2^(k/128) / 2 and 2^(-k/128) / 2, where the low bits of `steps` are those of k.
#[inline]
fn half_powers(steps: u64) -> ((f64, f64), (f64, f64)) {
    (power(steps.wrapping_sub(128)), power(0u64.wrapping_sub(128).wrapping_sub(steps)))
}

/// r^2 + 2^-300. Without the second term, the square of a tiny r would be subnormal, which is very slow.
#[inline]
fn normal_square(r: f64) -> f64 {
    r.mul_add(r, LEAST_SQUARE)
}

/// e^x, where that is normal.
#[inline]
fn exp_near(x: f64) -> f64 {
    let Steps { count, bits, rough } = steps_in(x);
    let (start, offset) = power(bits);
    let r = count.mul_add(STEP_BACK_LOW, rough);
    // `rough` is within 2^-41 of r, which is enough for the terms that need few good bits.
    let (lower, upper) = (rough.mul_add(THIRD, SECOND), rough.mul_add(FIFTH, FOURTH));
    let growth = normal_square(r).mul_add(normal_square(rough).mul_add(upper, lower), r + offset);
    start.mul_add(growth, start)
}

/// `cosh(a) * cosh(r) + sinh(a) * sinh(r)`, where `a` is the whole steps of an `x` that is at least 0.
#[inline]
fn cosh_near(x: f64) -> f64 {
    let Steps { count, bits, rough } = steps_in(x);
    let ((up, up_offset), (down, down_offset)) = half_powers(bits);
    let r = count.mul_add(STEP_BACK_LOW, rough);
    let square = r * r;

    let (cosh, error) = sum(up, down);
    let slope = (up - down) * r;
    let even = cosh * square.mul_add(FOURTH, SECOND);
    let curve = slope.mul_add(square.mul_add(FIFTH, THIRD), even);
    let offsets = down.mul_add(down_offset, up * up_offset);
    cosh + square.mul_add(curve, offsets + (error + slope))
}

/// Like `Steps`, for a result that needs two floats. It is `k * ln(2) / 128 + high + low`, where `high` is at most half a
/// step and `low` is below 2^-43.
struct Reduced {
    /// Its low bits are those of k.
    steps: u64,
    high: f64,
    low: f64,
}

/// `x.low` is below 2^-42.
#[inline]
fn reduce(x: Double) -> Reduced {
    let Steps { count, bits, rough } = steps_in(x.high);
    Reduced { steps: bits, high: rough, low: count.mul_add(STEP_BACK_LOW, x.low) }
}

/// `start * (1 + high + tail)` as a sum that isn't normalized.
#[inline]
fn grown(start: f64, high: f64, tail: f64) -> Double {
    let head = start.mul_add(high, start);
    Double::new(head, start.mul_add(tail, start.mul_add(high, start - head)))
}

/// The exponential, with about 68 good bits.
#[inline]
fn evaluate(x: Reduced) -> Double {
    let (start, offset) = power(x.steps);
    let (r, low) = (x.high, x.low + offset);
    let square = r * r;
    let lower = r.mul_add(0.16666666666666666, 0.5);
    let middle = r.mul_add(0.008333333333333333, 0.041666666666666664);
    let curve = square.mul_add(square.mul_add(0.001388888888888889, middle), lower);

    // The low part adds `low * e^r`, for which a few terms are enough.
    let small = low.mul_add(square.mul_add(lower, r), low);
    grown(start, r, square.mul_add(curve, small))
}

/// e^x / 2 and e^-x / 2, from the terms of e^r up to r^6 / 6!.
#[inline]
fn halves(x: f64) -> (Double, Double) {
    let x = reduce(Double::new(x, 0.0));
    let ((up, up_offset), (down, down_offset)) = half_powers(x.steps);
    let r = x.high + x.low;
    let square = r * r;
    let odd = r * square.mul_add(0.008333333333333333, 0.16666666666666666);
    let even = square.mul_add(square.mul_add(0.001388888888888889, 0.041666666666666664), 0.5);
    let rising = square.mul_add(even + odd, up_offset.mul_add(x.high, up_offset) + x.low);
    let falling = square.mul_add(even - odd, down_offset.mul_add(-x.high, down_offset) - x.low);
    (grown(up, x.high, rising), grown(down, -x.high, falling))
}

/// 2^exponent, which is whole and from -1022 to 1023.
#[inline]
fn power_of_two(exponent: f64) -> f64 {
    // Above 2^52 the low bits are the whole number, here with its bias of 1023.
    f64::from_bits((exponent + 4503599627371519.0).to_bits() << 52)
}

/// For a size below 2^51.
#[inline]
fn nearest_whole(x: f64) -> f64 {
    (x + WHOLE) - WHOLE
}

/// `value * 2^exponent`, in two steps since it may overflow or be subnormal.
fn scale(value: f64, exponent: f64) -> f64 {
    let half = nearest_whole(exponent * 0.5);
    value * power_of_two(half) * power_of_two(exponent - half)
}

/// e^x as `value * 2^k`, for an `x` of any size.
fn exp_parts(x: f64) -> (f64, f64) {
    // Beyond these it overflows, or rounds to 0. A NaN stays one.
    let high = if x > 800.0 { 800.0 } else { x };
    let high = if high < -800.0 { -800.0 } else { high };
    let ln_2 = Double::new(LN_2, 2.3190468138462996e-17);
    let k = nearest_whole(high * LOG2_E);
    let rest = Double::new(k.mul_add(-ln_2.high, high), k.mul_add(-ln_2.low, 0.0));
    (rounded(evaluate(reduce(rest))), k)
}

/// e^x / 2
fn half_exp(x: f64) -> f64 {
    let (value, k) = exp_parts(x);
    scale(value, k - 1.0)
}
