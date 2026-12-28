// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Boxes around a mesh.

use super::check::check;
use crate::Mesh;
use geom::Frame;
use num::{Error, Result, Vec3};

/// A box, by its lowest and its highest corner in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// The corner with the smallest x, y and z.
    pub min: Vec3,
    /// The corner with the largest x, y and z.
    pub max: Vec3,
}

/// The smallest box around the mesh whose sides run along the axes of the frame, in coordinates of the frame. With
/// `Frame::WORLD` it is the usual box; with any other frame it is an oriented one. On a curved surface it can be too
/// small by the distance of the facets, 0.002 mm. A mesh without triangles is refused, a frame that is none is an `Argument`.
pub fn bounds(mesh: &Mesh, frame: &Frame) -> Result<Bounds> {
    check(mesh)?;
    frame.check().map_err(Error::argument)?;
    let mut bounds = Bounds::NOTHING;
    for triangle in &mesh.triangles {
        for &point in triangle {
            let p = mesh.points[point as usize] - frame.origin;
            bounds.add(Vec3::new(p.dot(frame.x), p.dot(frame.y), p.dot(frame.z)));
        }
    }
    Ok(bounds)
}

impl Bounds {
    pub(super) const NOTHING: Bounds = Bounds {
        min: Vec3 { x: f64::INFINITY, y: f64::INFINITY, z: f64::INFINITY },
        max: Vec3 { x: f64::NEG_INFINITY, y: f64::NEG_INFINITY, z: f64::NEG_INFINITY },
    };

    /// Length, width and height.
    pub fn size(&self) -> Vec3 {
        self.max - self.min
    }

    /// The point halfway between the two corners.
    pub fn middle(&self) -> Vec3 {
        self.min + self.size() / 2.0
    }

    pub(super) fn add(&mut self, p: Vec3) {
        self.min = Vec3::new(self.min.x.min(p.x), self.min.y.min(p.y), self.min.z.min(p.z));
        self.max = Vec3::new(self.max.x.max(p.x), self.max.y.max(p.y), self.max.z.max(p.z));
    }

    pub(super) fn of(points: &[Vec3]) -> Bounds {
        let mut bounds = Bounds::NOTHING;
        for &p in points {
            bounds.add(p);
        }
        bounds
    }

    /// The square of the distance between two boxes, 0 when they touch or overlap. No points in them are closer.
    pub(super) fn square_to(&self, other: &Bounds) -> f64 {
        let x = (other.min.x - self.max.x).max(self.min.x - other.max.x).max(0.0);
        let y = (other.min.y - self.max.y).max(self.min.y - other.max.y).max(0.0);
        let z = (other.min.z - self.max.z).max(self.min.z - other.max.z).max(0.0);
        x * x + y * y + z * z
    }

    /// The square of the distance to a point, 0 inside the box.
    pub(super) fn square_from(&self, p: Vec3) -> f64 {
        self.square_to(&Bounds { min: p, max: p })
    }
}
