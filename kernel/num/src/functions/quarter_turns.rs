// Copyright 2018 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
//===-- Trig range reduction and evaluation using integer-only --*- C++ -*-===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//
//
// This file is a part of Julia. Except for the rem_pio2_kernel, and
// cody_waite_* methods (see below) license is MIT: https://julialang.org/license
//
// rem_pio2_kernel and cody_waite_* methods are heavily based on FDLIBM code:
// __ieee754_rem_pio2, that is made available under the following licence:
//
// Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
//
// Developed at SunPro, a Sun Microsystems, Inc. business.
// Permission to use, copy, modify, and distribute this
// software is freely granted, provided that this notice
// is preserved.
// Modified by Anthropic, 2026-12-14
// From Rattle (https://github.com/anthropics/rattle), commit 3237c1496bb7, library/core/src/num/elementary/quarter_turns.rt.
// Changed for this kernel on 2026-12-23: plain Rust and functions of its own, without the contracts.

//! An angle as a whole number of quarter turns, and what is left.

use super::pair::{Double, product, sum};
use super::shared::WHOLE;
use std::f64::consts::{FRAC_2_PI, FRAC_PI_2};

/// The binary digits of 2 / pi, after a word for those before its point.
const TWO_OVER_PI: [u64; 21] = [
    0x0000_0000_0000_0000,
    0xa2f9_836e_4e44_1529,
    0xfc27_57d1_f534_ddc0,
    0xdb62_9599_3c43_9041,
    0xfe51_63ab_debb_c561,
    0xb724_6e3a_424d_d2e0,
    0x0649_2eea_09d1_921c,
    0xfe1d_eb1c_b129_a73e,
    0xe882_35f5_2ebb_4484,
    0xe99c_7026_b45f_7e41,
    0x3991_d639_8353_39f4,
    0x9c84_5f8b_bdf9_283b,
    0x1ff8_97ff_de05_980f,
    0xef2f_118b_5a0a_6d1f,
    0x6d36_7ecf_27cb_09b7,
    0x4f46_3f66_9e5f_ea2d,
    0x7527_bac7_ebe5_f17b,
    0x3d07_39f7_8a52_92ea,
    0x6bfb_5fb1_1f8d_5d08,
    0x5603_3046_fc7b_6bab,
    0xf0cf_bc20_9af4_361d,
];

/// pi / 2
#[inline]
pub(super) fn quarter_turn() -> Double {
    Double::new(FRAC_PI_2, 6.123233995736766e-17)
}

/// The nearest number of quarter turns, modulo 4, and a rest of about pi / 4 at most. The angle is at
/// least 0, and the rest of an infinite one is a NaN. No float is within 2^-62 of a quarter turn's
/// multiples but 0, so the rest always has about 64 good bits.
#[inline(always)]
pub(super) fn reduce(angle: f64) -> (u64, Double) {
    if (1e9..=f64::MAX).contains(&angle) {
        return reduce_large(angle.to_bits());
    }
    reduce_small(angle)
}

#[inline]
fn reduce_small(angle: f64) -> (u64, Double) {
    let shifted = angle * FRAC_2_PI + WHOLE;
    let turns = shifted - WHOLE;

    // Subtracts three parts of pi / 2. Only the last step rounds.
    let first = turns.mul_add(-quarter_turn().high, angle);
    let (second, error) = product(turns, -quarter_turn().low);
    let (high, low) = sum(first, second);
    // An infinite angle has no turns, whatever the bits of the NaN are.
    let bits = if shifted.is_nan() { 0 } else { shifted.to_bits() % 4 };
    (bits, Double::new(high, low + (error + turns * 1.4973849048591698e-33)))
}

/// The angle with these bits in quarter turns: the significand times the 192 digits of 2 / pi that decide the product modulo 4.
fn turns_of(bits: u64) -> u128 {
    let significand = ((bits & 0xf_ffff_ffff_ffff) | (1 << 52)) as u128;
    let start = (bits >> 52).saturating_sub(1013);
    let low = significand.wrapping_mul(digits(start + 128));
    let middle = significand.wrapping_mul(digits(start + 64)).wrapping_add(low >> 64);
    (significand.wrapping_mul(digits(start)) << 64).wrapping_add(middle)
}

fn reduce_large(bits: u64) -> (u64, Double) {
    // It has 126 digits after its point. They count down from the next turn if the first is 1.
    let turns = turns_of(bits);
    let nearest = turns.wrapping_add(1 << 125) >> 126;
    let fraction = turns << 2;
    let top = (fraction as i128 >> 86) as i64;

    // A part has 42 digits, so their units are 2^-42, 2^-84 and 2^-126.
    let first = top as f64 * 2.2737367544323206e-13;
    let second = part(fraction >> 44) * 5.169878828456423e-26;
    let third = part(fraction >> 2) * 1.1754943508222875e-38;
    let (high, low) = sum(first, second);
    (nearest as u64, Double::sum(high, low + third).mul(quarter_turn()))
}

fn part(digits: u128) -> f64 {
    (digits as u64 % (1 << 42)) as f64
}

/// The 64 digits from this position in the table, which is below 1280.
fn digits(position: u64) -> u128 {
    let (index, offset) = ((position / 64) as usize, position % 64);
    ((TWO_OVER_PI[index] << offset) | (TWO_OVER_PI[index + 1] >> 1 >> (63 - offset))) as u128
}
