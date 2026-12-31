// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The sum of the squares of the distances of a point from many planes, each times the size of its triangle (M. Garland,
//! P. Heckbert, "Surface simplification using quadric error metrics", 1997).

use num::Vec3;
use std::ops::AddAssign;

/// x² + 2 b x + c with a symmetric matrix, whose numbers come row by row from its diagonal on.
#[derive(Clone, Copy, Debug)]
pub struct Quadric {
    a: [f64; 6],
    b: Vec3,
    c: f64,
    /// The sum of the sizes.
    pub weight: f64,
}

impl AddAssign for Quadric {
    fn add_assign(&mut self, other: Quadric) {
        (0..6).for_each(|i| self.a[i] += other.a[i]);
        self.b = self.b + other.b;
        self.c += other.c;
        self.weight += other.weight;
    }
}

impl Quadric {
    /// No plane.
    pub const ZERO: Quadric = Quadric { a: [0.0; 6], b: Vec3::ZERO, c: 0.0, weight: 0.0 };

    /// The plane through `p` with this unit normal.
    pub fn plane(p: Vec3, n: Vec3, weight: f64) -> Quadric {
        let d = -p.dot(n);
        Quadric {
            a: [n.x * n.x, n.x * n.y, n.x * n.z, n.y * n.y, n.y * n.z, n.z * n.z].map(|x| x * weight),
            b: n * (d * weight),
            c: d * d * weight,
            weight,
        }
    }

    fn times(&self, p: Vec3) -> Vec3 {
        let [xx, xy, xz, yy, yz, zz] = self.a;
        Vec3::new(xx * p.x + xy * p.y + xz * p.z, xy * p.x + yy * p.y + yz * p.z, xz * p.x + yz * p.y + zz * p.z)
    }

    /// The sum at a point. Rounding can make it a little less than 0.
    pub fn at(&self, p: Vec3) -> f64 {
        p.dot(self.times(p)) + 2.0 * self.b.dot(p) + self.c
    }

    /// The point with the smallest sum; where the planes leave a choice, the one nearest to `from`.
    pub fn lowest(&self, from: Vec3) -> Option<Vec3> {
        let [xx, xy, xz, yy, yz, zz] = self.a;
        // A little of the distance from `from` holds the point where the planes do not
        let hold = 1e-6 * (xx + yy + zz);
        let down = -(self.times(from) + self.b);
        let rows = [[xx + hold, xy, xz], [xy, yy + hold, yz], [xz, yz, zz + hold]];
        let [x, y, z] = num::solve(rows, [down.x, down.y, down.z])?;
        Some(from + Vec3::new(x, y, z)).filter(|p| p.is_finite())
    }
}
