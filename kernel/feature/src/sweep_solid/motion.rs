// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! One stretch of the way of the body: a shift along a piece of the path, or a turn around an axis.

use crate::moved::{Axis, turn};
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::sync::Arc;

/// Lengths below this are nothing, in mm, and sines of angles between directions below it, too.
const SAME: f64 = 1e-6;
const ALIGNED: f64 = 1e-9;

pub(super) enum Motion {
    /// Without turning, by the way along this piece.
    Shift(Segment),
    /// Around an axis, right-handed, by an angle in radians of at most half a turn.
    Turn { origin: Vec3, axis: Vec3, angle: f64 },
}

pub(super) fn shift(by: Vec3) -> Matrix {
    Matrix { origin: by, ..Matrix::IDENTITY }
}

fn around(origin: Vec3, axis: Vec3) -> Result<Frame> {
    Frame::around(origin, axis).ok_or_else(|| Error::broken("an axis without a direction"))
}

fn spline(u: usize, v: usize, knots: [Vec<f64>; 2], points: Vec<Vec3>, weights: Vec<f64>) -> Surface {
    let [knots_u, knots_v] = knots;
    Surface::Spline(Arc::new(SplineSurface { degree_u: u, degree_v: v, knots_u, knots_v, points, weights }))
}

impl Motion {
    /// From where the body is at the start of the stretch to where it is at its end.
    pub fn matrix(&self) -> Result<Matrix> {
        Ok(match self {
            Motion::Shift(path) => shift(path.end_point() - path.start_point()),
            Motion::Turn { origin, axis, angle } => turn(&Axis { origin: *origin, direction: *axis }, *angle)?,
        })
    }

    /// The direction in which the point `p` of the body moves, at the start of the stretch (`at` 0) up to its end (1).
    pub fn velocity(&self, p: Vec3, at: f64) -> Vec3 {
        match self {
            Motion::Shift(path) => {
                let t = path.start + (path.end - path.start) * at;
                path.curve.derivatives(t)[1] * (path.end - path.start).signum()
            }
            Motion::Turn { origin, axis, angle } => axis.cross(p - *origin) * angle.signum(),
        }
    }

    /// Where the point `p` is in the middle of a shift, and its way there. For a turn, at its start: there the
    /// direction of the curve through `p` is still the one it has.
    pub fn halfway(&self, p: Vec3) -> (Vec3, Vec3) {
        match self {
            Motion::Shift(path) => {
                let middle = path.curve.point((path.start + path.end) / 2.0);
                (p + middle - path.start_point(), self.velocity(p, 0.5))
            }
            Motion::Turn { .. } => (p, self.velocity(p, 0.0)),
        }
    }

    /// The way of one point; `None` when it stays where it is.
    pub fn track(&self, p: Vec3) -> Option<Segment> {
        match self {
            Motion::Shift(path) => path.moved(&shift(p - path.start_point())),
            Motion::Turn { origin, axis, angle } => {
                let foot = *origin + *axis * (p - *origin).dot(*axis);
                let out = p - foot;
                let radius = out.length();
                if radius <= SAME {
                    return None;
                }
                let z = *axis * angle.signum();
                let x = out / radius;
                let frame = Frame { origin: foot, x, y: z.cross(x), z };
                Some(Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: angle.abs() })
            }
        }
    }

    /// The surface that a curve of the body leaves on this stretch; `None` when it only slides along itself or stands.
    /// It depends on the curve and the stretch alone, so two faces with a common edge get the same one.
    pub fn surface(&self, edge: &Segment) -> Result<Option<Surface>> {
        match self {
            Motion::Shift(path) => shifted(edge, path),
            Motion::Turn { origin, axis, angle } => turned(edge, *origin, *axis, *angle),
        }
    }
}

/// Every point of the curve moved by every step of the path: the sum of two splines is a spline, exactly.
fn shifted(edge: &Segment, path: &Segment) -> Result<Option<Surface>> {
    match (&edge.curve, &path.curve) {
        (Curve::Line { direction: a, .. }, Curve::Line { direction: b, .. }) if a.cross(*b).length() <= ALIGNED => {
            return Ok(None);
        }
        (Curve::Circle { frame, radius }, Curve::Line { direction, .. })
            if frame.z.cross(*direction).length() <= ALIGNED =>
        {
            return Ok(Some(Surface::Cylinder { frame: *frame, radius: *radius }));
        }
        (Curve::Line { direction, .. }, Curve::Circle { frame, radius })
            if frame.z.cross(*direction).length() <= ALIGNED =>
        {
            let origin = frame.origin + edge.start_point() - path.start_point();
            return Ok(Some(Surface::Cylinder { frame: Frame { origin, ..*frame }, radius: *radius }));
        }
        _ => {}
    }
    let (one, two) = (edge.to_spline(), path.to_spline());
    let from = path.start_point();
    let weight = |weights: &[f64], i: usize| weights.get(i).copied().unwrap_or(1.0);
    let mut points = Vec::with_capacity(one.points.len() * two.points.len());
    let mut weights = Vec::with_capacity(points.capacity());
    for (i, a) in one.points.iter().enumerate() {
        for (j, b) in two.points.iter().enumerate() {
            points.push(*a + *b - from);
            weights.push(weight(&one.weights, i) * weight(&two.weights, j));
        }
    }
    if one.weights.is_empty() && two.weights.is_empty() {
        weights.clear();
    }
    Ok(Some(spline(one.degree, two.degree, [one.knots, two.knots], points, weights)))
}

fn turned(edge: &Segment, origin: Vec3, axis: Vec3, angle: f64) -> Result<Option<Surface>> {
    let off = |p: Vec3| (p - origin) - axis * (p - origin).dot(axis);
    let foot = |p: Vec3| origin + axis * (p - origin).dot(axis);
    let a = edge.start_point();
    match &edge.curve {
        Curve::Line { direction: d, .. } => {
            let across = d.cross(axis);
            if across.length() <= ALIGNED {
                let radius = off(a).length();
                if radius <= SAME {
                    return Ok(None);
                }
                return Ok(Some(Surface::Cylinder { frame: around(origin, axis)?, radius }));
            }
            if d.dot(axis).abs() <= ALIGNED {
                return Ok(Some(Surface::Plane { frame: around(foot(a), axis)? }));
            }
            // A line that meets the axis leaves a cone
            if (a - origin).dot(across).abs() / across.length() <= SAME {
                let along = d.dot(axis);
                let away = *d - axis * along;
                let tip = a - *d * (off(a).dot(away) / away.dot(away));
                let up = axis * along.signum();
                let half_angle = away.length().atan2(along.abs());
                let height = (a - tip).dot(up).abs().max((edge.end_point() - tip).dot(up).abs());
                let middle = foot(tip) + up * height.copysign((a + edge.end_point() - tip * 2.0).dot(up));
                let radius = height * half_angle.tan();
                let way = up * height.copysign((a + edge.end_point() - tip * 2.0).dot(up)).signum();
                return Ok(Some(Surface::Cone { frame: around(middle, way)?, radius, half_angle }));
            }
        }
        Curve::Circle { frame, radius } => {
            if frame.z.cross(axis).length() <= ALIGNED && off(frame.origin).length() <= SAME {
                return Ok(None);
            }
            // A circle in a plane through the axis leaves a ball or a ring
            let meridian = frame.z.dot(axis).abs() <= ALIGNED && (origin - frame.origin).dot(frame.z).abs() <= SAME;
            let major = off(frame.origin).length();
            if meridian && major <= SAME {
                return Ok(Some(Surface::Sphere { frame: around(frame.origin, axis)?, radius: *radius }));
            }
            if meridian && major > *radius + SAME {
                let frame = around(foot(frame.origin), axis)?;
                return Ok(Some(Surface::Torus { frame, major, minor: *radius }));
            }
        }
        _ => {}
    }
    let frame = around(origin, axis * angle.signum())?;
    let surface = SplineSurface::revolved(&edge.to_spline(), &frame, 0.0, angle.abs());
    Ok(Some(Surface::Spline(Arc::new(surface))))
}
