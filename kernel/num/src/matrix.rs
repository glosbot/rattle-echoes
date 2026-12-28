// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Moving, turning, mirroring and scaling.

use crate::Vec3;

/// Moves, turns, mirrors or scales points: where the three axes and the origin go. A point (a, b, c) goes to
/// a x + b y + c z + origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix {
    /// Where the direction (1, 0, 0) goes.
    pub x: Vec3,
    /// Where the direction (0, 1, 0) goes.
    pub y: Vec3,
    /// Where the direction (0, 0, 1) goes.
    pub z: Vec3,
    /// Where the point (0, 0, 0) goes, in millimetres.
    pub origin: Vec3,
}

impl Matrix {
    /// Leaves everything where it is.
    pub const IDENTITY: Matrix = Matrix { x: Vec3::X, y: Vec3::Y, z: Vec3::Z, origin: Vec3::ZERO };

    /// Where a point goes.
    pub fn point(&self, p: Vec3) -> Vec3 {
        self.vector(p) + self.origin
    }

    /// Where a direction goes: the origin plays no part.
    pub fn vector(&self, v: Vec3) -> Vec3 {
        self.x * v.x + self.y * v.y + self.z * v.z
    }

    /// First `self`, then `next`.
    pub fn then(&self, next: &Matrix) -> Matrix {
        Matrix {
            x: next.vector(self.x),
            y: next.vector(self.y),
            z: next.vector(self.z),
            origin: next.point(self.origin),
        }
    }

    /// The factor by which volumes grow; negative for a mirror.
    pub fn determinant(&self) -> f64 {
        self.x.dot(self.y.cross(self.z))
    }

    /// The factor by which all lengths grow, negative for a mirror: 1 when the matrix only moves and turns. `None`
    /// when it does not keep the shape of things: lengths grow unevenly or right angles are lost by more than 1e-10,
    /// which is 5e-7 mm at 5 m.
    pub fn even_scale(&self) -> Option<f64> {
        let (x, y, z) = (self.x.length(), self.y.length(), self.z.length());
        let limit = 1e-10 * x;
        let even = x > 0.0 && x.is_finite() && (y - x).abs() <= limit && (z - x).abs() <= limit;
        let square = |a: Vec3, b: Vec3| a.dot(b).abs() <= limit * x;
        if !(even && square(self.x, self.y) && square(self.y, self.z) && square(self.z, self.x)) {
            return None;
        }
        // Turning leaves a rest in the last digits. It must not change a radius.
        let scale = if (x - 1.0).abs() <= 1e-12 { 1.0 } else { x };
        Some(if self.determinant() < 0.0 { -scale } else { scale })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn then_applies_the_first_one_first() {
        let turn = Matrix { x: Vec3::Y, y: -Vec3::X, z: Vec3::Z, origin: Vec3::ZERO };
        let shift = Matrix { origin: Vec3::new(10.0, 0.0, 0.0), ..Matrix::IDENTITY };
        let p = Vec3::new(1.0, 2.0, 3.0);
        assert_eq!(turn.then(&shift).point(p), shift.point(turn.point(p)));
        assert_eq!(turn.then(&shift).point(p), Vec3::new(8.0, 1.0, 3.0));
        assert_eq!(turn.determinant(), 1.0);
    }

    #[test]
    fn only_even_matrices_have_a_scale() {
        let scaled =
            |x: f64, y: f64, z: f64| Matrix { x: Vec3::X * x, y: Vec3::Y * y, z: Vec3::Z * z, origin: Vec3::X };
        assert_eq!(Matrix::IDENTITY.even_scale(), Some(1.0));
        assert_eq!(scaled(0.1, 0.1, -0.1).even_scale(), Some(-0.1));
        assert_eq!(scaled(-1.0, -1.0, 1.0).even_scale(), Some(1.0));
        assert_eq!(scaled(1.0, 1.0, 1.0 + 1e-9).even_scale(), None);
        assert_eq!(scaled(0.0, 0.0, 0.0).even_scale(), None);
        assert_eq!(scaled(1.0, 1.0, f64::NAN).even_scale(), None);
        assert_eq!(Matrix { y: Vec3::new(1e-9, 1.0, 0.0), ..Matrix::IDENTITY }.even_scale(), None);
    }
}
