// Written by prove.py from digits.rt, which also has the contracts. Change that file, not this one.

// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sums that also know what rounding took from them.

/// a1 b1 + a2 b2 + ... with about twice the usual digits: the rounded sum, and what the rounding left out.
///
/// For sums whose terms nearly cancel, where the plain sum would keep only a few right digits.
pub fn sum_of_products(terms: &[(f64, f64)]) -> (f64, f64) {
    let mut sum = 0.0f64;
    let mut rest = 0.0f64;
    for &(a, b) in terms {
        let product = a * b;
        let (next, lost) = add(sum, product);
        sum = next;
        rest += lost + a.mul_add(b, -product);
    }
    add(sum, rest)
}

/// a + b as a rounded number and the exact remainder: together they are the sum without any error (Knuth's two-sum).
/// The sum must not overflow.
pub fn add(a: f64, b: f64) -> (f64, f64) {
    let sum = a + b;
    let part = sum - a;
    (sum, (a - (sum - part)) + (b - part))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_differences_of_large_products_survive() {
        let e = 2.0f64.powi(-40);
        assert_eq!(sum_of_products(&[(1.0 + e, 1.0 + e), (-1.0, 1.0 + 2.0 * e)]), (e * e, 0.0));
        assert_eq!(sum_of_products(&[(1e10, 1e10), (1.0, 1e-3), (-1e10, 1e10)]).0, 1e-3);
        assert_eq!(sum_of_products(&[]), (0.0, 0.0));
        assert_eq!(add(1.0, 1e-30), (1.0, 1e-30));
    }
}
