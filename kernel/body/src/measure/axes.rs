// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The main axes of a symmetric matrix.

use num::Vec3;

/// A symmetric 3 x 3 matrix.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Symmetric {
    pub xx: f64,
    pub yy: f64,
    pub zz: f64,
    pub xy: f64,
    pub yz: f64,
    pub zx: f64,
}

impl Symmetric {
    /// Adds `weight` times the product of v with itself.
    pub fn add(&mut self, v: Vec3, weight: f64) {
        self.xx += weight * v.x * v.x;
        self.yy += weight * v.y * v.y;
        self.zz += weight * v.z * v.z;
        self.xy += weight * v.x * v.y;
        self.yz += weight * v.y * v.z;
        self.zx += weight * v.z * v.x;
    }

    /// Adds another one.
    pub fn join(&mut self, other: &Symmetric) {
        let Symmetric { xx, yy, zz, xy, yz, zx } = other;
        self.xx += xx;
        self.yy += yy;
        self.zz += zz;
        self.xy += xy;
        self.yz += yz;
        self.zx += zx;
    }

    /// The three axes at right angles to each other along which the matrix only stretches, with the factors,
    /// smallest first. The axes are right-handed.
    pub fn axes(&self) -> [(f64, Vec3); 3] {
        // Jacobi's method: turn away one entry beside the diagonal after the other until none is left.
        let mut m = [[self.xx, self.xy, self.zx], [self.xy, self.yy, self.yz], [self.zx, self.yz, self.zz]];
        let mut axes = [Vec3::X, Vec3::Y, Vec3::Z];
        for _ in 0..50 {
            if m[0][1] == 0.0 && m[1][2] == 0.0 && m[0][2] == 0.0 {
                break;
            }
            for (i, j, k) in [(0usize, 1usize, 2usize), (1, 2, 0), (0, 2, 1)] {
                let beside = m[i][j];
                if beside == 0.0 {
                    continue;
                }
                let half = (m[j][j] - m[i][i]) / (2.0 * beside);
                let tan = if half >= 0.0 { 1.0 } else { -1.0 } / (half.abs() + (half * half + 1.0).sqrt());
                let cos = 1.0 / (tan * tan + 1.0).sqrt();
                let sin = tan * cos;
                m[i][i] -= tan * beside;
                m[j][j] += tan * beside;
                // Too small to change the diagonal: gone for good, so the loop ends.
                m[i][j] = 0.0;
                m[j][i] = 0.0;
                let (ik, jk) = (m[i][k], m[j][k]);
                m[i][k] = cos * ik - sin * jk;
                m[k][i] = m[i][k];
                m[j][k] = sin * ik + cos * jk;
                m[k][j] = m[j][k];
                let (a, b) = (axes[i], axes[j]);
                axes[i] = a * cos - b * sin;
                axes[j] = a * sin + b * cos;
            }
        }
        let mut result = [(m[0][0], axes[0]), (m[1][1], axes[1]), (m[2][2], axes[2])];
        result.sort_by(|a, b| a.0.total_cmp(&b.0));
        result[2].1 = result[0].1.cross(result[1].1);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axes_of_a_matrix_with_known_factors() {
        // The axes are (1, 2, 2) / 3, (2, 1, -2) / 3 and (2, -2, 1) / 3, in every order of size.
        let known = [Vec3::new(1.0, 2.0, 2.0), Vec3::new(2.0, 1.0, -2.0), Vec3::new(2.0, -2.0, 1.0)].map(|v| v / 3.0);
        for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
            let factors = [2.0, 3.0, 7.0];
            let mut m = Symmetric::default();
            for i in 0..3 {
                m.add(known[order[i]], factors[i]);
            }
            let axes = m.axes();
            for i in 0..3 {
                assert!((axes[i].0 - factors[i]).abs() < 1e-14, "{axes:?}");
                assert!((axes[i].1.dot(known[order[i]]).abs() - 1.0).abs() < 1e-14, "{axes:?}");
            }
            assert!((axes[0].1.cross(axes[1].1).dot(axes[2].1) - 1.0).abs() < 1e-14, "{axes:?}");
        }
    }
}
