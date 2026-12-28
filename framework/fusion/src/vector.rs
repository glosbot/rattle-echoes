// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::table::table;
use crate::table::{Class, get_set};
use crate::{BASE, Base, Give, Object, Point2D, Point3D, Result, Vector3D};
use num::Vec3;

/// Points closer together than this are one point for Fusion, in centimetres.
pub(crate) const SAME: f64 = 1e-6;

impl Point3D {
    /// x, y and z.
    pub fn as_array(&self) -> Result<Vec<f64>> {
        let Vec3 { x, y, z } = self.cm()?;
        Ok(vec![x, y, z])
    }

    /// The direction from the origin to it.
    pub fn as_vector(&self) -> Result<Vector3D> {
        Ok(Vector3D::from_cm(self.cm()?))
    }

    /// How far it is to another place, in centimetres.
    pub fn distance_to(&self, point: &Point3D) -> Result<f64> {
        Ok((point.cm()? - self.cm()?).length())
    }

    /// Whether they are the same place, within 1e-6 cm.
    pub fn is_equal_to(&self, point: &Point3D) -> Result<bool> {
        self.is_equal_to_by_tolerance(point, SAME)
    }

    /// Whether another place is not farther away than that.
    pub fn is_equal_to_by_tolerance(&self, point: &Point3D, tolerance: f64) -> Result<bool> {
        Ok(self.distance_to(point)? <= tolerance)
    }
}

impl Vector3D {
    /// Changes the vector itself, as the next two do.
    pub fn add(&self, vector: &Vector3D) -> Result<bool> {
        self.set_cm(self.cm()? + vector.cm()?)?;
        Ok(true)
    }

    /// Takes another vector away from it.
    pub fn subtract(&self, vector: &Vector3D) -> Result<bool> {
        self.set_cm(self.cm()? - vector.cm()?)?;
        Ok(true)
    }

    /// Makes it that many times longer.
    pub fn scale_by(&self, scale: f64) -> Result<bool> {
        self.set_cm(self.cm()? * scale)?;
        Ok(true)
    }

    /// The product of the two lengths and of the cosine between them.
    pub fn dot_product(&self, vector: &Vector3D) -> Result<f64> {
        Ok(self.cm()?.dot(vector.cm()?))
    }

    /// x, y and z.
    pub fn as_array(&self) -> Result<Vec<f64>> {
        let Vec3 { x, y, z } = self.cm()?;
        Ok(vec![x, y, z])
    }

    /// The place where it ends when it begins at the origin.
    pub fn as_point(&self) -> Result<Point3D> {
        Ok(Point3D::from_cm(self.cm()?))
    }
}

class!(
    /// The smallest rectangle around something flat.
    BoundingBox2D: Base, BOUNDING_BOX_2D
);

pub static BOUNDING_BOX_2D: Class = table!(
    core,
    "BoundingBox2D",
    Some(&BASE),
    &[
        get_set(
            "maxPoint",
            |o| BoundingBox2D::of(o).max_point().give(),
            |o, a| BoundingBox2D::of(o).set_max_point(&a.at(0)?)
        ),
        get_set(
            "minPoint",
            |o| BoundingBox2D::of(o).min_point().give(),
            |o, a| BoundingBox2D::of(o).set_min_point(&a.at(0)?)
        )
    ]
);

impl BoundingBox2D {
    /// The corner with the smallest coordinates.
    pub fn min_point(&self) -> Result<Point2D> {
        self.field("minPoint")
    }

    /// Sets the corner with the smallest coordinates.
    pub fn set_min_point(&self, min_point: &Point2D) -> Result<()> {
        self.set_field("minPoint", min_point.clone())
    }

    /// The corner with the largest coordinates.
    pub fn max_point(&self) -> Result<Point2D> {
        self.field("maxPoint")
    }

    /// Sets the corner with the largest coordinates.
    pub fn set_max_point(&self, max_point: &Point2D) -> Result<()> {
        self.set_field("maxPoint", max_point.clone())
    }
}
