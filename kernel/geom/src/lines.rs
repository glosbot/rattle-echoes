// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The lines of a surface with a fixed u or v, as pieces of curves. They are the edges of its rectangular pieces.

use crate::cloth::with_length;
use crate::{Curve, Frame, Segment, Surface};
use num::Vec3;
use std::sync::Arc;

impl Surface {
    /// The line with this v from one u to another. The curve is the same for all u. `None` where the line is a point:
    /// at the tip of a cone, at a pole, and where a side of a spline surface has no length.
    pub fn line_at_v(&self, v: f64, u: (f64, f64)) -> Option<Segment> {
        let frame = match self {
            Surface::Plane { frame } => {
                let curve = Curve::Line { origin: frame.origin + frame.y * v, direction: frame.x };
                return Some(Segment { curve, start: u.0, end: u.1 });
            }
            Surface::Cylinder { frame, .. }
            | Surface::Cone { frame, .. }
            | Surface::Sphere { frame, .. }
            | Surface::Torus { frame, .. } => frame,
            Surface::Spline(surface) => return with_length(surface.line_at_v(v), u),
        };
        let (radius, height) = self.outline(v);
        if radius.abs() < 1e-6 {
            return None;
        }
        let side = if radius < 0.0 { -1.0 } else { 1.0 };
        let origin = frame.origin + frame.z * height;
        let frame = Frame { origin, x: frame.x * side, y: frame.y * side, z: frame.z };
        Some(Segment { curve: Curve::Circle { frame, radius: radius.abs() }, start: u.0, end: u.1 })
    }

    /// The line with this u from one v to another. On a cone its parameter is v / cos(half_angle), otherwise v. On a
    /// spline surface it can have no length.
    pub fn line_at_u(&self, u: f64, v: (f64, f64)) -> Segment {
        let outwards = |frame: &Frame| frame.x * u.cos() + frame.y * u.sin();
        // Around the middle of the tube or the sphere, from the outside towards the axis.
        let arc = |frame: &Frame, major: f64, radius: f64| {
            let x = outwards(frame);
            let frame = Frame { origin: frame.origin + x * major, x, y: frame.z, z: x.cross(frame.z) };
            Segment { curve: Curve::Circle { frame, radius }, start: v.0, end: v.1 }
        };
        let line = |direction: Vec3, stretch: f64| {
            let curve = Curve::Line { origin: self.point(u, 0.0), direction };
            Segment { curve, start: v.0 * stretch, end: v.1 * stretch }
        };
        match self {
            Surface::Plane { frame } => line(frame.y, 1.0),
            Surface::Cylinder { frame, .. } => line(frame.z, 1.0),
            Surface::Cone { frame, half_angle, .. } => {
                let (sin, cos) = half_angle.sin_cos();
                line(outwards(frame) * sin + frame.z * cos, 1.0 / cos)
            }
            Surface::Sphere { frame, radius } => arc(frame, 0.0, *radius),
            Surface::Torus { frame, major, minor } => arc(frame, *major, *minor),
            Surface::Spline(surface) => {
                Segment { curve: Curve::Spline(Arc::new(surface.line_at_u(u))), start: v.0, end: v.1 }
            }
        }
    }
}
