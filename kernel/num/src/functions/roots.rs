// SPDX-License-Identifier: MIT
// origin: core-math/src/binary64/hypot/hypot.c
// Copyright (c) 2022 Alexei Sibidanov.
// Ported to Rust in 2025, TG
// Approximate CORE-MATH commit: 8ea8ea35c518
//
// Correctly-rounded Euclidean distance function (hypot) for binary64 values.
//
// Copyright (c) 2022-2026 Alexei Sibidanov <sibid@uvic.ca>.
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
//
//===-- Implementation header for hypot -------------------------*- C++ -*-===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//
// Modified by Anthropic, 2026-12-14
// From Rattle (https://github.com/anthropics/rattle), commit 3237c1496bb7, library/core/src/num/elementary/roots.rt.
// Changed for this kernel on 2026-12-23: plain Rust and functions of its own, without the contracts.

//! Cube roots, and the roots of sums of squares.

use super::cube_roots::cube_row;
use super::pair::{product, sum};
use super::shared::signed;

/// The cube root of the normal float above 0 that has these bits, times 2^(bias - 682), is
/// `start * cbrt(1 + gap)`. This gives `(start, gap)`, and the gap is below 1/64 in size.
#[inline]
fn cube_parts(bits: u64, bias: u64) -> (f64, f64) {
    // The exponent's own bias of 1023 is 3 * 341, so 1 starts a round of the table.
    let part = bits >> 47;
    let (root, inverse) = cube_row(part);
    let significand = f64::from_bits(bits % (1 << 52) + (1023 << 52));
    (root * f64::from_bits((part / 96 + bias) * (1 << 52)), significand.mul_add(inverse, -1.0))
}

/// The root that `cube_parts` describes, with the sign of `x`.
#[inline]
fn normal_cbrt(x: f64, bits: u64, bias: u64) -> f64 {
    // The polynomial is fitted to (cbrt(1 + gap) - 1) / gap.
    let (start, gap) = cube_parts(bits, bias);
    let square = gap * gap;
    let first = gap.mul_add(-0.11111111111115342, 0.3333333333333333);
    let second = gap.mul_add(-0.04115226232317699, 0.06172839506225153);
    let third = square.mul_add(0.019015302555059194, gap.mul_add(-0.02347945924268857, 0.03017832200933618));
    let series = (square * square).mul_add(third, square.mul_add(second, first));
    let start = signed(x, start);
    (start * gap).mul_add(series, start)
}

/// The root of the rounded sum of the squares, mended by a step of Newton's method with what its own square lacks.
#[inline]
fn diagonal(long: f64, short: f64) -> f64 {
    let (long_square, long_error) = product(long, long);
    let (short_square, short_error) = product(short, short);
    let (squares, error) = sum(long_square, short_square);
    let root = squares.sqrt();
    let rest = root.mul_add(-root, squares) + (error + long_error + short_error);
    rest.mul_add(0.5 / root, root)
}

/// A factor of 2^700 brings the squares in range. An infinity hides a NaN.
fn scaled_diagonal(long: f64, short: f64) -> f64 {
    let (up, down): (f64, f64) = (5.260135901548374e210, 1.90109156629516e-211);
    if long > f64::MAX {
        long
    } else if short > f64::MAX || long == 0.0 {
        short
    } else if long > 1.0 {
        diagonal(long * down, short * down) * up
    } else {
        diagonal(long * up, short * up) * down
    }
}

/// The cube root, also of a negative number.
pub fn cbrt(x: f64) -> f64 {
    let size = x.abs();
    if (f64::MIN_POSITIVE..=f64::MAX).contains(&size) {
        normal_cbrt(x, size.to_bits(), 682)
    } else if size > 0.0 && size <= f64::MAX {
        // The cube root of 2^54 is 2^18.
        normal_cbrt(x, (size * 18014398509481984.0).to_bits(), 664)
    } else {
        x
    }
}

/// The length of (`x`, `y`): `sqrt(x^2 + y^2)`, which overflows only if the result does.
pub fn hypot(x: f64, y: f64) -> f64 {
    let (x, y) = (x.abs(), y.abs());
    let (long, short) = if x > y { (x, y) } else { (y, x) };
    // From 2^-300 to 2^300, the squares are in range.
    if long > 4.909093465297727e-91 && long < 2.037035976334486e90 {
        diagonal(long, short)
    } else {
        scaled_diagonal(long, short)
    }
}
