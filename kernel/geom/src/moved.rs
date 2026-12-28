// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves and surfaces where a matrix puts them. All answer `None` when the matrix does not keep shapes
//! (`Matrix::even_scale`): a circle that is stretched in one direction is no circle any more.

use crate::{Curve, Frame, Segment, Surface};
use num::Matrix;
use std::sync::Arc;

impl Curve {
    /// Angles stay with their points, also in a mirror. The parameter of a line grows with the scale.
    pub fn moved(&self, matrix: &Matrix) -> Option<Curve> {
        // Turned over by a mirror, so that x and y go where the matrix puts them.
        let put = |frame: &Frame| {
            let (frame, scale) = frame.moved(matrix)?;
            let frame = if scale < 0.0 { Frame { y: -frame.y, z: -frame.z, ..frame } } else { frame };
            Some((frame, scale.abs()))
        };
        Some(match self {
            Curve::Line { origin, direction } => {
                matrix.even_scale()?;
                Curve::Line { origin: matrix.point(*origin), direction: matrix.vector(*direction).unit()? }
            }
            Curve::Circle { frame, radius } => {
                let (frame, scale) = put(frame)?;
                Curve::Circle { frame, radius: radius * scale }
            }
            Curve::Ellipse { frame, major, minor } => {
                let (frame, scale) = put(frame)?;
                Curve::Ellipse { frame, major: major * scale, minor: minor * scale }
            }
            Curve::Spline(spline) => {
                matrix.even_scale()?;
                Curve::Spline(Arc::new(spline.moved(matrix)))
            }
        })
    }
}

impl Segment {
    /// The piece where the matrix puts it, walked in the same direction.
    pub fn moved(&self, matrix: &Matrix) -> Option<Segment> {
        let scale = if let Curve::Line { .. } = self.curve { matrix.even_scale()?.abs() } else { 1.0 };
        Some(Segment { curve: self.curve.moved(matrix)?, start: self.start * scale, end: self.end * scale })
    }
}

impl Surface {
    /// The normal moves along: what lay outside the surface lies outside afterwards, also in a mirror. The parameters
    /// stay with their points, but lengths grow with the scale, and a mirror turns the sign of the angle u, or of v on
    /// a plane. On a spline surface a mirror turns u round: it becomes first + last - u.
    pub fn moved(&self, matrix: &Matrix) -> Option<Surface> {
        let put = |frame: &Frame| frame.moved(matrix).map(|(frame, scale)| (frame, scale.abs()));
        Some(match self {
            Surface::Plane { frame } => Surface::Plane { frame: put(frame)?.0 },
            Surface::Cylinder { frame, radius } => {
                let (frame, scale) = put(frame)?;
                Surface::Cylinder { frame, radius: radius * scale }
            }
            Surface::Cone { frame, radius, half_angle } => {
                let (frame, scale) = put(frame)?;
                Surface::Cone { frame, radius: radius * scale, half_angle: *half_angle }
            }
            Surface::Sphere { frame, radius } => {
                let (frame, scale) = put(frame)?;
                Surface::Sphere { frame, radius: radius * scale }
            }
            Surface::Torus { frame, major, minor } => {
                let (frame, scale) = put(frame)?;
                Surface::Torus { frame, major: major * scale, minor: minor * scale }
            }
            Surface::Spline(surface) => {
                let mirrored = matrix.even_scale()? < 0.0;
                let surface = surface.moved(matrix);
                Surface::Spline(Arc::new(if mirrored { surface.reversed_u() } else { surface }))
            }
        })
    }
}
