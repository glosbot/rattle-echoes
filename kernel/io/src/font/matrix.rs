// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How a part of a letter that is put together is stretched and turned.

use super::bytes::Bytes;
use super::program::{Pair, WHOLE, ratio};
use super::{Result, error};
use num::Vec2;

/// The number 1 in a file, which has 14 bits after the point.
const ONE: i32 = 1 << 14;

/// `x' = a x + c y` and `y' = b x + d y`, with the numbers as they stand in the file.
#[derive(Clone, Copy, Debug)]
pub(super) struct Matrix {
    a: i32,
    b: i32,
    c: i32,
    d: i32,
}

impl Matrix {
    /// Reads as many numbers as the part has: one for both directions, one for each, or all four.
    pub fn read(data: Bytes<'_>, at: &mut usize, count: usize) -> Result<Matrix> {
        let mut next = || {
            let value = data.i16(*at).map(i32::from);
            *at += 2;
            value
        };
        Ok(match count {
            1 => {
                let both = next()?;
                Matrix { a: both, b: 0, c: 0, d: both }
            }
            2 => Matrix { a: next()?, b: 0, c: 0, d: next()? },
            _ => Matrix { a: next()?, b: next()?, c: next()?, d: next()? },
        })
    }

    /// The exact place of a point.
    pub fn applied(self, p: Vec2) -> Vec2 {
        let [a, b, c, d] = [self.a, self.b, self.c, self.d].map(|v| f64::from(v) / f64::from(ONE));
        Vec2::new(a * p.x + c * p.y, b * p.x + d * p.y)
    }

    /// Windows' way, in two steps. The part is stretched first, and its program sees it so: the larger number for x and the
    /// one for y. What is left of the matrix comes after the program.
    pub fn split(self) -> Result<(Pair, Rest)> {
        let (x, y) = (self.a.abs().max(self.b.abs()), self.c.abs().max(self.d.abs()));
        if x == 0 || y == 0 {
            return error("the font has a letter with a part that is pressed flat");
        }
        let share = |value: i32, by: i32| {
            let (value, by) = (i64::from(value), i64::from(by));
            (value * 2 * i64::from(WHOLE) + by).div_euclid(2 * by) as i32
        };
        let rest = Rest { a: share(self.a, x), b: share(self.b, x), c: share(self.c, y), d: share(self.d, y) };
        Ok(([x * (WHOLE / ONE), y * (WHOLE / ONE)], rest))
    }
}

/// What is left of a matrix when the stretch is taken out. No number in it is larger than [`WHOLE`].
#[derive(Clone, Copy, Debug)]
pub(super) struct Rest {
    a: i32,
    b: i32,
    c: i32,
    d: i32,
}

impl Rest {
    /// Every product is rounded for itself.
    pub fn applied(self, [x, y]: Pair) -> Pair {
        let part = |along_x: i32, along_y: i32| ratio(x, along_x, WHOLE).wrapping_add(ratio(y, along_y, WHOLE));
        [part(self.a, self.c), part(self.b, self.d)]
    }
}
