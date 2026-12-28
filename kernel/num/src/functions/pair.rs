// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A number of about 100 bits as the sum of two floats, and arithmetic that loses nothing.
//!
//! The steps are Dekker's, "A floating-point technique for extending the available precision", Numerische Mathematik 18
//! (1971), but `mul_add` gives the error of a product at once. The sum of two numbers in any order is Knuth's, `crate::add`.

use crate::add;

/// `high + low`. After `sum` and `mul`, `high` is the float nearest to that.
#[derive(Clone, Copy)]
pub(super) struct Double {
    pub(super) high: f64,
    pub(super) low: f64,
}

impl Double {
    #[inline]
    pub(super) fn new(high: f64, low: f64) -> Double {
        Double { high, low }
    }

    /// `a + b`, whichever is larger.
    #[inline]
    pub(super) fn sum(a: f64, b: f64) -> Double {
        let (high, low) = add(a, b);
        Double { high, low }
    }

    /// The product but for the two low parts' own, which is too small to count.
    #[inline]
    pub(super) fn mul(self, other: Double) -> Double {
        let (first, lost) = product(self.high, other.high);
        let cross = self.high * other.low + self.low * other.high;
        let (high, low) = sum(first, cross + lost);
        Double { high, low }
    }
}

/// `large + small` as the nearest float and what that leaves out. It holds where the size of `large` is not below that of
/// `small`, and where `large` is a whole number of `small`'s last places.
#[inline]
pub(super) fn sum(large: f64, small: f64) -> (f64, f64) {
    let total = large + small;
    (total, small + (large - total))
}

/// `a * b` as the nearest float and what that leaves out.
#[inline]
pub(super) fn product(a: f64, b: f64) -> (f64, f64) {
    let nearest = a * b;
    (nearest, a.mul_add(b, -nearest))
}
