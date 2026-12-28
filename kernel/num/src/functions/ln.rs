//===-- Double-precision log10(x) function --------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//
//
// Double-precision x^y function.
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
// From Rattle (https://github.com/anthropics/rattle), commit 3237c1496bb7, library/core/src/num/elementary/log.rt.
// Changed for this kernel on 2026-12-23: plain Rust and functions of its own, without the contracts.

//! The logarithm.

use super::pair::{Double, product, sum};
use super::reciprocals::reciprocal;

/// The bits of the first part of the table, 0.708984375.
const FIRST: u64 = 0x3fe6_b000_0000_0000;

/// The natural logarithm. It is minus infinity at 0 and not a number below it.
pub fn ln(x: f64) -> f64 {
    if x.is_normal() && x > 0.0 {
        let log = evaluate(reduce(x.to_bits(), 1023.0));
        log.high + log.low
    } else if x == 0.0 {
        f64::NEG_INFINITY
    } else if x > 0.0 && x < f64::INFINITY {
        // A factor of 2^54 makes it normal.
        evaluate_wide(reduce((x * 18014398509481984.0).to_bits(), 1077.0)).high
    } else {
        // Like this, it keeps infinity, and gives a NaN below 0.
        x.sqrt()
    }
}

/// A logarithm as `whole + small + ln(1 + rest)`, where `rest` is below 2^-7.5 in size.
struct Reduced {
    whole: f64,
    small: f64,
    rest: f64,
}

/// For a normal number above 0. It is `2^k * m`, and a part of the table has m. A bias above 1023 undoes a scaling.
#[inline]
fn reduce(bits: u64, bias: f64) -> Reduced {
    let shifted = bits.wrapping_add((1023 << 52) - FIRST);
    let k = f64::from((shifted >> 52) as u32) - bias;
    let m = f64::from_bits(shifted % (1 << 52) + FIRST);
    let [number, high, low] = reciprocal(shifted >> 45);

    // The first part of ln(2) has 42 places, as `high` has, so only `small` is rounded.
    Reduced {
        whole: k.mul_add(0.6931471805598903, high),
        small: k.mul_add(5.497923018708371e-14, low),
        rest: m.mul_add(number, -1.0),
    }
}

/// It has about 58 good bits, in parts that may overlap.
#[inline]
fn evaluate(x: Reduced) -> Double {
    // ln(1 + r) is r - r^2 / 2 + .. + r^7 / 7, where a larger sixth term makes up for most of the eighth.
    let r = x.rest;
    let square = r * r;
    let lower = square.mul_add(r.mul_add(0.3333333333333333, -0.5), x.small);
    let upper = square.mul_add(r.mul_add(0.14285714285714285, -0.16666988095238094), r.mul_add(0.2, -0.25));

    let (high, error) = sum(x.whole, r);
    Double::new(high, (square * square).mul_add(upper, lower + error))
}

/// The same with about 68 good bits, and normalized.
fn evaluate_wide(x: Reduced) -> Double {
    // The series goes on to r^9 / 9, and r^2 / 2 is exact.
    let r = x.rest;
    let square = r * r;
    let first = r.mul_add(-0.25, 0.3333333333333333);
    let second = r.mul_add(-0.16666666666666666, 0.2);
    let third = square.mul_add(0.1111111111111111, r.mul_add(-0.125, 0.14285714285714285));
    let series = (square * square).mul_add(third, square.mul_add(second, first));

    let (high, error) = sum(x.whole, r);
    let (half, half_error) = product(r * -0.5, r);
    let (high, more) = sum(high, half);
    let (high, low) = sum(high, (square * r).mul_add(series, x.small + error + (half_error + more)));
    Double::new(high, low)
}
