// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::angle::angle;
use crate::{Frame, ellipse};
use num::{Vec2, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// A whole curve. A `Segment` is a piece of it.
#[derive(Clone, Debug, PartialEq)]
pub enum Curve {
    /// The parameter is the length from the origin; the direction has length 1.
    Line {
        /// The point at 0.
        origin: Vec3,
        /// Where the parameter grows.
        direction: Vec3,
    },
    /// Around the z axis of its frame. The parameter is the angle from the x axis towards the y axis.
    Circle {
        /// The centre and the axis.
        frame: Frame,
        /// In millimetres, above 0.
        radius: f64,
    },
    /// The major radius lies along x. The point at t is x major cos t + y minor sin t.
    Ellipse {
        /// The centre and both axes.
        frame: Frame,
        /// The larger radius, in millimetres.
        major: f64,
        /// The smaller radius, above 0.
        minor: f64,
    },
    /// The parameter is that of the knots.
    Spline(Arc<Spline>),
}

/// The piece of a curve between two parameters, walked from `start` to `end`. With `end` below `start` it runs against
/// the direction of the curve. A piece of a circle may cover any number of turns.
#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    /// The whole curve.
    pub curve: Curve,
    /// The parameter where the piece begins.
    pub start: f64,
    /// The parameter where it ends.
    pub end: f64,
}

/// A spline curve (NURBS).
#[derive(Clone, Debug, PartialEq)]
pub struct Spline {
    /// 1 for straight pieces, at most 25.
    pub degree: usize,
    /// Every knot as often as it counts: `points.len() + degree + 1` numbers that never fall.
    pub knots: Vec<f64>,
    /// The points that pull the curve, in millimetres.
    pub points: Vec<Vec3>,
    /// One per point, or empty when all are 1.
    pub weights: Vec<f64>,
}

impl Curve {
    /// The point that belongs to a parameter.
    pub fn point(&self, t: f64) -> Vec3 {
        match self {
            Curve::Line { origin, direction } => *origin + *direction * t,
            Curve::Circle { frame, radius } => ellipse_point(frame, *radius, *radius, t),
            Curve::Ellipse { frame, major, minor } => ellipse_point(frame, *major, *minor, t),
            Curve::Spline(spline) => spline.point(t),
        }
    }

    /// The point with the first and the second derivative there.
    pub fn derivatives(&self, t: f64) -> [Vec3; 3] {
        match self {
            Curve::Line { origin, direction } => [*origin + *direction * t, *direction, Vec3::ZERO],
            Curve::Circle { frame, radius } => ellipse_derivatives(frame, *radius, *radius, t),
            Curve::Ellipse { frame, major, minor } => ellipse_derivatives(frame, *major, *minor, t),
            Curve::Spline(spline) => spline.derivatives(t),
        }
    }

    /// The direction in which the curve runs, with length 1. `None` where it stands still.
    pub fn tangent(&self, t: f64) -> Option<Vec3> {
        self.derivatives(t)[1].unit()
    }

    /// The parameter of the nearest point. Angles are in (-π, π]. Where several points are equally near, it is always
    /// the same one: the point at angle 0 for the axis of a circle, the side of +y for the major axis of an ellipse.
    pub fn nearest(&self, p: Vec3) -> f64 {
        match self {
            Curve::Line { origin, direction } => (p - *origin).dot(*direction),
            Curve::Circle { frame, .. } => {
                let local = frame.local(p);
                angle(local.x, local.y)
            }
            Curve::Ellipse { frame, major, minor } => {
                let local = frame.local(p);
                ellipse::nearest(*major, *minor, Vec2::new(local.x, local.y))[0]
            }
            Curve::Spline(spline) => spline.nearest(p),
        }
    }

    /// The step after which the parameter starts over: 2π for a circle and an ellipse.
    pub fn period(&self) -> Option<f64> {
        match self {
            Curve::Line { .. } => None,
            Curve::Circle { .. } | Curve::Ellipse { .. } => Some(TAU),
            Curve::Spline(_) => None,
        }
    }
}

fn ellipse_point(frame: &Frame, a: f64, b: f64, t: f64) -> Vec3 {
    let (sin, cos) = t.sin_cos();
    frame.origin + frame.x * (a * cos) + frame.y * (b * sin)
}

fn ellipse_derivatives(frame: &Frame, a: f64, b: f64, t: f64) -> [Vec3; 3] {
    let (sin, cos) = t.sin_cos();
    let (x, y) = (frame.x * (a * cos), frame.y * (b * sin));
    [frame.origin + x + y, frame.y * (b * cos) - frame.x * (a * sin), -(x + y)]
}

impl Segment {
    /// Where the piece begins.
    pub fn start_point(&self) -> Vec3 {
        self.curve.point(self.start)
    }

    /// Where the piece ends.
    pub fn end_point(&self) -> Vec3 {
        self.curve.point(self.end)
    }

    /// The same piece walked the other way.
    pub fn reversed(&self) -> Segment {
        Segment { curve: self.curve.clone(), start: self.end, end: self.start }
    }

    /// The parameter of the nearest point of the piece, between `start` and `end`.
    pub fn nearest(&self, p: Vec3) -> f64 {
        let (low, high) = if self.start <= self.end { (self.start, self.end) } else { (self.end, self.start) };
        let candidates = match &self.curve {
            Curve::Ellipse { frame, major, minor } => {
                let local = frame.local(p);
                ellipse::nearest(*major, *minor, Vec2::new(local.x, local.y))
            }
            Curve::Spline(spline) => {
                let t = if low < high { spline.nearest_between(p, low, high) } else { low };
                [t, t]
            }
            curve => {
                let t = curve.nearest(p);
                [t, t]
            }
        };
        let period = self.curve.period();
        let mut best = self.start;
        let mut least = (self.start_point() - p).length();
        let mut consider = |t: f64| {
            let distance = (self.curve.point(t) - p).length();
            if distance < least {
                (best, least) = (t, distance);
            }
        };
        consider(self.end);
        for t in candidates {
            let t = if let Some(period) = period { low + (t - low).rem_euclid(period) } else { t };
            if low < t && t < high {
                consider(t);
            }
        }
        best
    }
}
