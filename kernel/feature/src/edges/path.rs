// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use geom::Frame;
use num::{Vec2, Vec3};

/// How a cross-section moves along an edge.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Path {
    /// Along the z axis of the frame, with the parameter as height. The cross-section lies in x and y.
    Line(Frame),
    /// Around the z axis, with the parameter as angle. The cross-section has the distance from the axis as x and the
    /// height as y.
    Circle(Frame),
}

impl Path {
    pub fn point(&self, at: f64, q: Vec2) -> Vec3 {
        match self {
            Path::Line(frame) => frame.point(Vec3::new(q.x, q.y, at)),
            Path::Circle(frame) => {
                let (sin, cos) = at.sin_cos();
                frame.point(Vec3::new(q.x * cos, q.x * sin, q.y))
            }
        }
    }

    /// The parameter and the place in the cross-section, the other way round. Angles are in [-π, π].
    pub fn place(&self, p: Vec3) -> (f64, Vec2) {
        match self {
            Path::Line(frame) => {
                let local = frame.local(p);
                (local.z, Vec2::new(local.x, local.y))
            }
            Path::Circle(frame) => {
                let local = frame.local(p);
                (local.y.atan2(local.x), Vec2::new(local.x.hypot(local.y), local.z))
            }
        }
    }

    /// The part of a direction that lies in the cross-section.
    pub fn across(&self, at: f64, v: Vec3) -> Vec2 {
        match self {
            Path::Line(frame) => Vec2::new(v.dot(frame.x), v.dot(frame.y)),
            Path::Circle(frame) => {
                let (sin, cos) = at.sin_cos();
                Vec2::new(v.dot(frame.x * cos + frame.y * sin), v.dot(frame.z))
            }
        }
    }

    /// The direction in which the parameter grows.
    pub fn along(&self, at: f64) -> Vec3 {
        match self {
            Path::Line(frame) => frame.z,
            Path::Circle(frame) => {
                let (sin, cos) = at.sin_cos();
                frame.y * cos - frame.x * sin
            }
        }
    }

    pub fn frame(&self) -> &Frame {
        match self {
            Path::Line(frame) | Path::Circle(frame) => frame,
        }
    }
}
