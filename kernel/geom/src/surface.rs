// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::Frame;
use crate::angle::angle;
use num::{Vec3, sum_of_products};
use std::f64::consts::PI;
use std::sync::Arc;

/// A whole surface, without borders. The z axis of the frame is the axis of the surface; angles count from x towards y.
#[derive(Clone, Debug, PartialEq)]
pub enum Surface {
    /// The plane through x and y; its normal is z.
    Plane {
        /// Any point of the plane, and its normal as z.
        frame: Frame,
    },
    /// A round wall of equal width.
    Cylinder {
        /// Any point of the axis, and the axis as z.
        frame: Frame,
        /// In millimetres, above 0.
        radius: f64,
    },
    /// `radius` is measured at the origin; at height h it is radius + h tan(half_angle).
    Cone {
        /// Any point of the axis, and the axis as z.
        frame: Frame,
        /// In millimetres; 0 when the origin is the tip.
        radius: f64,
        /// Between the axis and the wall, in radians, from -π/2 to π/2 without the ends. Above 0 it opens along z.
        half_angle: f64,
    },
    /// All points at one distance from the origin.
    Sphere {
        /// The centre, and the poles along z.
        frame: Frame,
        /// In millimetres, above 0.
        radius: f64,
    },
    /// `major` runs from the axis to the middle of the tube, `minor` is the tube's radius.
    Torus {
        /// The centre, and the axis of the ring as z.
        frame: Frame,
        /// In millimetres.
        major: f64,
        /// In millimetres, above 0.
        minor: f64,
    },
    /// The only surface with an end: it goes from its first to its last knot.
    Spline(Arc<SplineSurface>),
}

/// A spline surface (NURBS).
#[derive(Clone, Debug, PartialEq)]
pub struct SplineSurface {
    /// The degree along u, from 1 to 25.
    pub degree_u: usize,
    /// The degree along v, from 1 to 25.
    pub degree_v: usize,
    /// Every knot as often as it counts, as in `Spline`.
    pub knots_u: Vec<f64>,
    /// The same along v.
    pub knots_v: Vec<f64>,
    /// `points[i * count_v + j]` belongs to the i-th step along u and the j-th along v.
    pub points: Vec<Vec3>,
    /// One per point, or empty when all are 1.
    pub weights: Vec<f64>,
}

/// Where a surface is nearest to a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foot {
    /// The parameters of the point on the surface.
    pub u: f64,
    /// See `u`.
    pub v: f64,
    /// From the surface to the point, in millimetres: positive on the side to which the normal points.
    pub distance: f64,
}

/// A point of a surface with the first and second derivatives along u and v.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Derivatives {
    /// The point itself.
    pub point: Vec3,
    /// How it moves when u grows, per unit of u.
    pub u: Vec3,
    /// How it moves when v grows, per unit of v.
    pub v: Vec3,
    /// How `u` changes with u.
    pub uu: Vec3,
    /// How `u` changes with v, which is how `v` changes with u.
    pub uv: Vec3,
    /// How `v` changes with v.
    pub vv: Vec3,
}

/// The parameters u and v, both in millimetres or radians:
///
/// | | u | v |
/// | --- | --- | --- |
/// | plane | along x | along y |
/// | cylinder, cone | angle | height along the axis, also for the cone |
/// | sphere | angle | angle above the plane of x and y, from -π/2 to π/2 |
/// | torus | angle | angle around the tube, 0 on the outside, π/2 on the side of z |
///
/// A cone goes on behind its tip, and a torus whose tube is thicker than its ring crosses itself; both parts count as
/// the surface. There the point lies across the axis from the direction u.
///
/// Normals have length 1. They point along z on a plane, away from the axis on a cylinder and a cone, and out of the
/// sphere and the tube.
impl Surface {
    /// The point that belongs to two parameters.
    pub fn point(&self, u: f64, v: f64) -> Vec3 {
        match self {
            Surface::Plane { frame } => frame.origin + frame.x * u + frame.y * v,
            Surface::Cylinder { frame, radius } => around(frame, u, *radius, v),
            Surface::Cone { frame, radius, half_angle } => around(frame, u, radius + v * half_angle.tan(), v),
            Surface::Sphere { frame, radius } => {
                let (sin, cos) = v.sin_cos();
                around(frame, u, radius * cos, radius * sin)
            }
            Surface::Torus { frame, major, minor } => {
                let (sin, cos) = v.sin_cos();
                around(frame, u, major + minor * cos, minor * sin)
            }
            Surface::Spline(spline) => spline.point(u, v),
        }
    }

    /// The point with its first and second derivatives there.
    pub fn derivatives(&self, u: f64, v: f64) -> Derivatives {
        // All but the plane turn an outline around z: distance from the axis and height, with their derivatives by v.
        let (frame, out, height) = match self {
            Surface::Plane { frame } => {
                return Derivatives {
                    point: self.point(u, v),
                    u: frame.x,
                    v: frame.y,
                    uu: Vec3::ZERO,
                    uv: Vec3::ZERO,
                    vv: Vec3::ZERO,
                };
            }
            Surface::Cylinder { frame, radius } => (frame, [*radius, 0.0, 0.0], [v, 1.0, 0.0]),
            Surface::Cone { frame, radius, half_angle } => {
                let slope = half_angle.tan();
                (frame, [radius + v * slope, slope, 0.0], [v, 1.0, 0.0])
            }
            Surface::Sphere { frame, radius } => {
                let (sin, cos) = v.sin_cos();
                (frame, [radius * cos, -radius * sin, -radius * cos], [radius * sin, radius * cos, -radius * sin])
            }
            Surface::Torus { frame, major, minor } => {
                let (sin, cos) = v.sin_cos();
                (frame, [major + minor * cos, -minor * sin, -minor * cos], [minor * sin, minor * cos, -minor * sin])
            }
            Surface::Spline(spline) => return spline.derivatives(u, v),
        };
        let (sin, cos) = u.sin_cos();
        let outwards = frame.x * cos + frame.y * sin;
        let sideways = frame.y * cos - frame.x * sin;
        Derivatives {
            point: self.point(u, v),
            u: sideways * out[0],
            v: outwards * out[1] + frame.z * height[1],
            uu: -outwards * out[0],
            uv: sideways * out[1],
            vv: outwards * out[2] + frame.z * height[2],
        }
    }

    /// `point` and `normal` together. On a spline surface that costs half as much as one after the other.
    pub fn point_and_normal(&self, u: f64, v: f64) -> (Vec3, Option<Vec3>) {
        match self {
            Surface::Spline(spline) => spline.point_and_normal(u, v),
            _ => (self.point(u, v), self.normal(u, v)),
        }
    }

    /// The normal, with length 1. `None` only where a spline surface has none.
    pub fn normal(&self, u: f64, v: f64) -> Option<Vec3> {
        let (frame, out, height) = match self {
            Surface::Plane { frame } => return Some(frame.z),
            Surface::Cylinder { frame, .. } => (frame, 1.0, 0.0),
            Surface::Cone { frame, radius, half_angle } => {
                let (sin, cos) = half_angle.sin_cos();
                if radius * cos + v * sin < 0.0 { (frame, -cos, sin) } else { (frame, cos, -sin) }
            }
            Surface::Sphere { frame, .. } | Surface::Torus { frame, .. } => {
                let (sin, cos) = v.sin_cos();
                (frame, cos, sin)
            }
            Surface::Spline(spline) => return spline.normal(u, v),
        };
        let (sin, cos) = u.sin_cos();
        Some(frame.x * (out * cos) + frame.y * (out * sin) + frame.z * height)
    }

    /// The nearest point: its parameters, with angles in (-π, π], and the distance. Where many points are equally
    /// near (on an axis, in the middle of a sphere or a tube), it is always the same one, with the angle 0.
    pub fn nearest(&self, p: Vec3) -> Foot {
        match self {
            Surface::Plane { frame } => {
                let local = frame.local(p);
                Foot { u: local.x, v: local.y, distance: local.z }
            }
            Surface::Cylinder { frame, radius } => {
                let local = frame.local(p);
                Foot { u: angle(local.x, local.y), v: local.z, distance: local.x.hypot(local.y) - radius }
            }
            Surface::Cone { frame, radius, half_angle } => {
                let local = frame.local(p);
                let (sin, cos) = half_angle.sin_cos();
                let out = local.x.hypot(local.y);
                // Beside the part behind the tip, the radius at this height is negative.
                let (u, out, side) = if radius * cos + local.z * sin < 0.0 {
                    (angle(-local.x, -local.y), -out, -1.0)
                } else {
                    (angle(local.x, local.y), out, 1.0)
                };
                let v = ((out - radius) * sin + local.z * cos) * cos;
                Foot { u, v, distance: side * ((out - radius) * cos - local.z * sin) }
            }
            Surface::Sphere { frame, radius } => {
                let local = frame.local(p);
                let out = local.x.hypot(local.y);
                Foot { u: angle(local.x, local.y), v: angle(out, local.z), distance: out.hypot(local.z) - radius }
            }
            Surface::Torus { frame, major, minor } => {
                let local = frame.local(p);
                let out = local.x.hypot(local.y);
                let u = angle(local.x, local.y);
                let mut beside = out - major;
                if beside.abs() + local.z.abs() < 1e-3 * (out + major) {
                    // Close to the middle of the tube the plain difference has too few right digits.
                    let (x, x_rest) = frame.along_exactly(p, frame.x);
                    let (y, y_rest) = frame.along_exactly(p, frame.y);
                    let squares = [(x, x), (y, y), (-major, *major), (2.0 * x, x_rest), (2.0 * y, y_rest)];
                    beside = sum_of_products(&squares).0 / (out + major);
                }
                let distance = beside.hypot(local.z) - minor;
                // Only a tube that crosses the axis can be nearer on the other side.
                let across = (out + major).hypot(local.z) - minor;
                if minor > major && across.abs() < distance.abs() {
                    let u = if u > 0.0 { u - PI } else { u + PI };
                    return Foot { u, v: angle(-out - major, local.z), distance: across };
                }
                Foot { u, v: angle(beside, local.z), distance }
            }
            Surface::Spline(spline) => spline.nearest(p),
        }
    }
}

fn around(frame: &Frame, angle: f64, out: f64, height: f64) -> Vec3 {
    let (sin, cos) = angle.sin_cos();
    frame.origin + frame.x * (out * cos) + frame.y * (out * sin) + frame.z * height
}
