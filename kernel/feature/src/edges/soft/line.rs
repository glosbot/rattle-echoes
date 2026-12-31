// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The lines around a soft corner.

use super::super::smooth::bezier;
use geom::{Curve, Frame, Segment};
use num::Vec3;
use std::sync::Arc;

/// A line with the parameter 0 at its start and 1 at its end.
#[derive(Clone, Debug)]
pub(super) enum Line {
    /// From `centre + from` to the place that is turned by `width` towards `side`, which has the length of `from`.
    Arc { centre: Vec3, from: Vec3, side: Vec3, width: f64 },
    /// A Bézier curve.
    Bezier(Vec<Vec3>),
}

impl Line {
    pub fn point(&self, s: f64) -> Vec3 {
        self.derivative(s, 0)
    }

    /// The point, the first or the second derivative.
    pub fn derivative(&self, s: f64, order: usize) -> Vec3 {
        match self {
            Line::Arc { centre, from, side, width } => {
                let (sin, cos) = (s * width).sin_cos();
                match order {
                    0 => *centre + *from * cos + *side * sin,
                    1 => (*side * cos - *from * sin) * *width,
                    _ => (*from * cos + *side * sin) * (-width * width),
                }
            }
            Line::Bezier(points) => {
                let mut points = points.clone();
                for _ in 0..order {
                    let degree = points.len() as f64 - 1.0;
                    points = points.windows(2).map(|pair| (pair[1] - pair[0]) * degree).collect();
                }
                while points.len() > 1 {
                    points = points.windows(2).map(|pair| pair[0] * (1.0 - s) + pair[1] * s).collect();
                }
                points[0]
            }
        }
    }

    /// The same as a curve of the geometry.
    pub fn segment(&self) -> Option<Segment> {
        Some(match self {
            Line::Arc { centre, from, side, width } => {
                let radius = from.length();
                let frame = Frame::new(*centre, from.cross(*side).unit()?, *from)?;
                Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: *width }
            }
            Line::Bezier(points) => {
                Segment { curve: Curve::Spline(Arc::new(bezier(points.clone()))), start: 0.0, end: 1.0 }
            }
        })
    }
}
