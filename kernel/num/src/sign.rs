// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Signs that are always right. The plain result counts when it is larger than its possible error; the others are
//! computed with all their digits.

use crate::{Vec2, Vec3};
use std::cmp::Ordering;

/// On which side of the line from `a` to `b` does `c` lie? `Greater`: on the left, so a, b, c turn counter-clockwise.
/// `Less`: on the right. `Equal`: exactly on the line, or `a` and `b` are the same point.
///
/// Wants finite numbers and is right for all of them. Panics when it meets another one, so check numbers from outside
/// before they become points.
pub fn side_of_line(a: Vec2, b: Vec2, c: Vec2) -> Ordering {
    let (u, v) = (b - a, c - a);
    let (left, right) = (u.x * v.y, u.y * v.x);
    let sum = left - right;
    // The rounding errors are below 3.34e-16 of the products, or below 1e-300 where a product is almost 0.
    if sum.abs() > 3.4e-16 * (left.abs() + right.abs()) + 1e-300 {
        return if sum > 0.0 { Ordering::Greater } else { Ordering::Less };
    }
    // A difference is 0 only between equal numbers, so this is exact.
    if u.x == 0.0 && v.x == 0.0 || u.y == 0.0 && v.y == 0.0 {
        return Ordering::Equal;
    }
    sign_of_sum(&[
        [a.x, b.y, 1.0],
        [-a.y, b.x, 1.0],
        [b.x, c.y, 1.0],
        [-b.y, c.x, 1.0],
        [c.x, a.y, 1.0],
        [-c.y, a.x, 1.0],
    ])
}

/// On which side of the plane through `a`, `b` and `c` does `d` lie? `Greater`: on the side from which a, b, c turn
/// counter-clockwise, to which (b - a) x (c - a) points. `Less`: on the other one. `Equal`: exactly in the plane, or
/// `a`, `b` and `c` lie on one line.
///
/// Wants finite numbers and is right for all of them. Panics when it meets another one, so check numbers from outside
/// before they become points.
pub fn side_of_plane(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> Ordering {
    let (u, v, w) = (b - a, c - a, d - a);
    let (yz, zy) = (u.y * v.z, u.z * v.y);
    let (zx, xz) = (u.z * v.x, u.x * v.z);
    let (xy, yx) = (u.x * v.y, u.y * v.x);
    let sum = w.x * (yz - zy) + w.y * (zx - xz) + w.z * (xy - yx);
    let (x, y, z) = (w.x.abs(), w.y.abs(), w.z.abs());
    let size = x * (yz.abs() + zy.abs()) + y * (zx.abs() + xz.abs()) + z * (xy.abs() + yx.abs());
    // The rounding errors are below 7.78e-16 of the products, or below 1e-200 where a product is almost 0.
    if sum.abs() > 8e-16 * size + 1e-200 && x.max(y).max(z) < 1e100 {
        return if sum > 0.0 { Ordering::Greater } else { Ordering::Less };
    }
    if u.x == 0.0 && v.x == 0.0 && w.x == 0.0
        || u.y == 0.0 && v.y == 0.0 && w.y == 0.0
        || u.z == 0.0 && v.z == 0.0 && w.z == 0.0
    {
        return Ordering::Equal;
    }
    // The determinant of the differences, multiplied out: b c d - a c d + a b d - a b c.
    let parts = [(1.0, b, c, d), (-1.0, a, c, d), (1.0, a, b, d), (-1.0, a, b, c)];
    let terms = parts.map(|(sign, p, q, r)| {
        [
            [sign * p.x, q.y, r.z],
            [-sign * p.x, q.z, r.y],
            [sign * p.y, q.z, r.x],
            [-sign * p.y, q.x, r.z],
            [sign * p.z, q.x, r.y],
            [-sign * p.z, q.y, r.x],
        ]
    });
    sign_of_sum(terms.as_flattened())
}

/// Is a sum of products a b c greater than 0, less or equal? Exact, for at most a million terms.
///
/// Wants finite numbers. Panics when one is not, so check numbers from outside before they come here.
pub fn sign_of_sum(terms: &[[f64; 3]]) -> Ordering {
    let (mut above, mut below) = (Total::new(), Total::new());
    for &[a, b, c] in terms {
        let ((a, a_power, a_minus), (b, b_power, b_minus), (c, c_power, c_minus)) = (parts(a), parts(b), parts(c));
        if a == 0 || b == 0 || c == 0 {
            continue;
        }
        let total = if a_minus ^ b_minus ^ c_minus { &mut below } else { &mut above };
        total.add(a, b, c, a_power + b_power + c_power);
    }
    // The highest digit that differs decides.
    above.digits.iter().rev().cmp(below.digits.iter().rev())
}

/// A finite number is digits times 2^(power - 1074), with a sign.
fn parts(number: f64) -> (u64, usize, bool) {
    let bits = number.to_bits();
    let exponent = (bits >> 52 & 0x7ff) as usize;
    assert!(exponent != 0x7ff, "the sign of a sum needs finite numbers, got {number}");
    let digits = bits & ((1 << 52) - 1);
    let minus = bits >> 63 != 0;
    if exponent == 0 { (digits, 0, minus) } else { (digits | 1 << 52, exponent - 1, minus) }
}

/// A sum in units of 2^(-3 * 1074), the smallest product of three numbers. The largest product stays below
/// 2^(3 * 1024), so 6294 of the 6400 binary digits are enough for one, and the rest for the carries.
struct Total {
    digits: [u64; 100],
}

impl Total {
    fn new() -> Total {
        Total { digits: [0; 100] }
    }

    /// Adds a b c 2^power. Each factor has at most 53 binary digits.
    fn add(&mut self, a: u64, b: u64, c: u64, power: usize) {
        let ab = a as u128 * b as u128;
        let low = (ab as u64) as u128 * c as u128;
        let high = (ab >> 64) * c as u128 + (low >> 64);
        let product = [low as u64, high as u64, (high >> 64) as u64, 0];
        let (first, shift) = (power / 64, power % 64);
        let (mut carry, mut above) = (0u128, 0u64);
        for (i, digit) in self.digits[first..].iter_mut().enumerate() {
            let mut sum = *digit as u128 + carry;
            if i < 4 {
                sum += (((product[i] as u128) << shift) as u64 | above) as u128;
                above = ((product[i] as u128) << shift >> 64) as u64;
            } else if carry == 0 {
                return;
            }
            *digit = sum as u64;
            carry = sum >> 64;
        }
    }
}
