// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::table::table;
use crate::table::{Class, call, call_class};
use crate::vector::SAME;
use crate::{BASE, Base, Error, Give, Matrix3D, Object, Result};
use num::{Matrix, Vec3};

class!(
    /// Moves or turns things on a plane.
    Matrix2D: Base, MATRIX_2D
);

pub static MATRIX_2D: Class = table!(
    core,
    "Matrix2D",
    Some(&BASE),
    &[
        call("asArray", &[], |o, _| Matrix2D::of(o).as_array().give()),
        call_class("create", &[], |_, _, _| Matrix2D::create().give()),
        call("setWithArray", &["cells"], |o, a| Matrix2D::of(o).set_with_array(&a.at::<Vec<f64>>(0)?).give())
    ]
);

impl Matrix2D {
    /// One that moves nothing.
    pub fn create() -> Result<Matrix2D> {
        Ok(Matrix2D::of(&Base::free::<Matrix2D>(Matrix3D::create()?.item().clone())))
    }

    /// Its 9 numbers row by row. The move stands in the numbers 2 and 5.
    pub fn as_array(&self) -> Result<Vec<f64>> {
        let Matrix { x, y, origin: o, .. } = Matrix3D::of(self.base()).matrix()?;
        Ok(vec![x.x, y.x, o.x, x.y, y.y, o.y, 0.0, 0.0, 1.0])
    }

    /// Sets all nine numbers, row by row.
    pub fn set_with_array(&self, cells: &[f64]) -> Result<bool> {
        let &[a, b, c, d, e, f, 0.0, 0.0, 1.0] = cells else {
            return Err(Error::argument("a flat matrix has 9 numbers and ends with 0, 0, 1"));
        };
        let flat = |x: f64, y: f64| Vec3::new(x, y, 0.0);
        Matrix3D::of(self.base()).set_matrix(Matrix {
            x: flat(a, d),
            y: flat(b, e),
            z: Vec3::Z,
            origin: flat(c, f),
        })?;
        Ok(true)
    }
}

impl Matrix3D {
    /// Another one with the same numbers.
    pub fn copy(&self) -> Result<Matrix3D> {
        Ok(Matrix3D::from_cm(self.matrix()?))
    }

    /// The number in this row and column, both from 0.
    pub fn get_cell(&self, row: i64, column: i64) -> Result<f64> {
        match (row, column) {
            (0..4, 0..4) => Ok(self.as_array()?[(row * 4 + column) as usize]),
            _ => Err(Error::argument(format!("a matrix has 4 rows and 4 columns, there is no {row}, {column}"))),
        }
    }

    /// Every number within 1e-6. How exactly Fusion compares is not known.
    pub fn is_equal_to(&self, matrix: &Matrix3D) -> Result<bool> {
        let (a, b) = (self.as_array()?, matrix.as_array()?);
        Ok(a.iter().zip(&b).all(|(a, b)| (a - b).abs() <= SAME))
    }

    /// From 16 numbers, in the order of `asArray`.
    pub fn set_with_array(&self, cells: &[f64]) -> Result<bool> {
        let &[a, b, c, x, d, e, f, y, g, h, i, z, 0.0, 0.0, 0.0, 1.0] = cells else {
            return Err(Error::argument("a matrix has 16 numbers and ends with 0, 0, 0, 1"));
        };
        let [first, second, third] = [Vec3::new(a, d, g), Vec3::new(b, e, h), Vec3::new(c, f, i)];
        self.set_matrix(Matrix { x: first, y: second, z: third, origin: Vec3::new(x, y, z) })?;
        Ok(true)
    }
}
