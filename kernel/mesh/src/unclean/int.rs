// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whole numbers with up to 1088 binary digits, for signs that no rounding may change.

use std::cmp::Ordering;

/// Pieces of 64 binary digits. The largest number that `place` makes has 963 digits, see there.
const PIECES: usize = 17;

/// A whole number: its size in pieces, the lowest first, and its sign.
#[derive(Clone, Copy)]
pub struct Int {
    pieces: [u64; PIECES],
    /// So many of them are used; the last one of these is not 0.
    used: usize,
    minus: bool,
}

impl Int {
    pub const ZERO: Int = Int { pieces: [0; PIECES], used: 0, minus: false };

    pub fn is_zero(&self) -> bool {
        self.used == 0
    }

    /// Below 0, 0 or above.
    pub fn sign(&self) -> Ordering {
        match (self.used, self.minus) {
            (0, _) => Ordering::Equal,
            (_, true) => Ordering::Less,
            _ => Ordering::Greater,
        }
    }

    pub fn negated(mut self) -> Int {
        self.minus = !self.minus && self.used > 0;
        self
    }

    pub fn plus(&self, other: &Int) -> Int {
        if self.minus == other.minus {
            let mut sum = *self;
            let mut carry = 0u128;
            let count = self.used.max(other.used);
            for i in 0..PIECES {
                if i >= count && carry == 0 {
                    break;
                }
                carry += u128::from(self.pieces[i]) + u128::from(other.pieces[i]);
                sum.pieces[i] = carry as u64;
                carry >>= 64;
            }
            sum.used = (count + 1).min(PIECES);
            return sum.trimmed();
        }
        match self.compare_size(other) {
            Ordering::Equal => Int::ZERO,
            Ordering::Greater => self.less(other),
            Ordering::Less => other.less(self),
        }
    }

    pub fn minus(&self, other: &Int) -> Int {
        self.plus(&other.negated())
    }

    pub fn times(&self, other: &Int) -> Int {
        if self.used == 0 || other.used == 0 {
            return Int::ZERO;
        }
        let mut product = Int { minus: self.minus != other.minus, ..Int::ZERO };
        for i in 0..self.used {
            let mut carry = 0u128;
            for j in 0..other.used.min(PIECES - i) {
                carry += u128::from(product.pieces[i + j]) + u128::from(self.pieces[i]) * u128::from(other.pieces[j]);
                product.pieces[i + j] = carry as u64;
                carry >>= 64;
            }
            if i + other.used < PIECES {
                product.pieces[i + other.used] = carry as u64;
            }
        }
        product.used = (self.used + other.used).min(PIECES);
        product.trimmed()
    }

    /// The nearest number of 64 bits, right to two units in its last place, as a part from 1 to 2 and a power of two.
    /// (0, 0) for 0.
    pub fn split(&self) -> (f64, i32) {
        if self.used == 0 {
            return (0.0, 0);
        }
        let top = self.used - 1;
        let shift = self.pieces[top].leading_zeros();
        let below = if top > 0 && shift > 0 { self.pieces[top - 1] >> (64 - shift) } else { 0 };
        let digits = self.pieces[top] << shift | below;
        let part = digits as f64 / (1u64 << 63) as f64;
        (if self.minus { -part } else { part }, 63 - shift as i32 + 64 * top as i32)
    }

    fn compare_size(&self, other: &Int) -> Ordering {
        self.used.cmp(&other.used).then_with(|| {
            (0..self.used)
                .rev()
                .map(|i| self.pieces[i].cmp(&other.pieces[i]))
                .find(|order| order.is_ne())
                .unwrap_or(Ordering::Equal)
        })
    }

    /// The sign of `self` and the size of the difference, for a smaller `other`.
    fn less(&self, other: &Int) -> Int {
        let mut left = *self;
        let mut borrow = false;
        for i in 0..self.used {
            let (one, under) = self.pieces[i].overflowing_sub(other.pieces[i]);
            let (two, again) = one.overflowing_sub(u64::from(borrow));
            left.pieces[i] = two;
            borrow = under || again;
        }
        left.trimmed()
    }

    fn trimmed(mut self) -> Int {
        while self.used > 0 && self.pieces[self.used - 1] == 0 {
            self.used -= 1;
        }
        self.minus &= self.used > 0;
        self
    }
}

impl From<i128> for Int {
    fn from(number: i128) -> Int {
        let size = number.unsigned_abs();
        let mut pieces = [0; PIECES];
        (pieces[0], pieces[1]) = (size as u64, (size >> 64) as u64);
        Int { pieces, used: 2, minus: number < 0 }.trimmed()
    }
}

/// The determinant of three rows.
pub fn determinant(rows: [[&Int; 3]; 3]) -> Int {
    let [a, b, c] = rows;
    let minor = |i: usize, j: usize| b[i].times(c[j]).minus(&b[j].times(c[i]));
    a[0].times(&minor(1, 2)).plus(&a[1].times(&minor(2, 0))).plus(&a[2].times(&minor(0, 1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers of any size from a small rule that repeats.
    fn numbers() -> Vec<i128> {
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let mut all = vec![0, 1, -1, i128::from(u64::MAX), -i128::from(u64::MAX) - 1];
        all.extend((0..60).map(|i| (i128::from(next() as i64) << (i % 50)) >> (i % 7)));
        all
    }

    #[test]
    fn sums_and_products_are_those_of_whole_numbers() {
        for &a in &numbers() {
            for &b in &numbers() {
                let (x, y) = (Int::from(a), Int::from(b));
                assert!(x.plus(&y).minus(&Int::from(a + b)).is_zero(), "{a} + {b}");
                assert_eq!(x.minus(&y).sign(), a.cmp(&b), "{a} - {b}");
                // (a + b)² = a² + 2 a b + b²
                let sum = x.plus(&y);
                let parts = x.times(&x).plus(&y.times(&y)).plus(&x.times(&y).times(&Int::from(2)));
                assert!(sum.times(&sum).minus(&parts).is_zero(), "({a} + {b})²");
                if let Some(product) = a.checked_mul(b) {
                    assert!(x.times(&y).minus(&Int::from(product)).is_zero(), "{a} * {b}");
                }
            }
        }
    }

    #[test]
    fn a_large_number_is_split_into_part_and_power() {
        let mut large = Int::from(3);
        for _ in 0..500 {
            large = large.times(&Int::from(-2));
        }
        assert_eq!(large.split(), (1.5, 501));
        assert_eq!(large.negated().split(), (-1.5, 501));
        assert_eq!(Int::ZERO.split(), (0.0, 0));
    }

    #[test]
    fn a_determinant_by_hand() {
        let rows = [[2, 0, 1], [1, 3, -1], [0, 5, 4]].map(|row| row.map(|n: i128| Int::from(n)));
        let [a, b, c] = &rows;
        // 2 (12 + 5) - 0 + 1 (5 - 0)
        let found = determinant([[&a[0], &a[1], &a[2]], [&b[0], &b[1], &b[2]], [&c[0], &c[1], &c[2]]]);
        assert!(found.minus(&Int::from(39)).is_zero());
    }
}
