// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves in the parameters of a surface.

use crate::spline::basis::{smooth_parts, span_before};
use crate::{Curve, Segment, Spline, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::sync::Arc;

/// So often a step of the drawn curve can be halved. A kink of the surface under the curve needs about 25.
const HALVINGS: u32 = 40;

/// The parts of a step at which the new curve is compared with the true one.
const LOOKS: [f64; 7] = [0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875];

/// How far a drawn curve may leave the range of a spline surface, as a part of that range: rounding, no more.
const OUTSIDE: f64 = 1e-12;

impl Surface {
    /// The curve in space of a curve that is drawn in the parameters of the surface: u is its x, v its y, z is 0. It
    /// starts and ends where the drawn one does. On a plane it is exact; elsewhere it is a spline of degree 3 that runs
    /// within `limit` millimetres of the true curve and has its direction at every knot. Compared are seven places
    /// between each two knots.
    ///
    /// Refused: a drawn curve that leaves the range of a spline surface, or that is not flat; a limit below 1e-9 mm. A
    /// `Limit`: one that stands still on the surface, for instance in a pole, or that cannot be followed so closely.
    pub fn drawn(&self, path: &Segment, limit: f64) -> Result<Segment> {
        self.check().map_err(Error::refused)?;
        if limit.is_nan() || limit < 1e-9 {
            return Err(Error::refused("a curve on a surface needs a limit of at least 1e-9 mm"));
        }
        if !(path.start.is_finite() && path.end.is_finite() && path.start != path.end) {
            return Err(Error::refused("a drawn curve has no length"));
        }
        if let Surface::Plane { frame } = self {
            let put = Matrix { x: frame.x, y: frame.y, z: frame.z, origin: frame.origin };
            return path.moved(&put).ok_or_else(|| Error::broken("a plane without a frame"));
        }
        let mut stops = vec![path.start];
        if let Curve::Spline(spline) = &path.curve {
            let mut inner: Vec<f64> = spline.knots.clone();
            inner.dedup();
            let (low, high) = (path.start.min(path.end), path.start.max(path.end));
            inner.retain(|t| *t > low && *t < high);
            if path.end < path.start {
                inner.reverse();
            }
            stops.extend(inner);
        } else {
            let parts = if path.curve.period().is_some() { ((path.end - path.start).abs() / 0.8).ceil() } else { 1.0 };
            stops.extend((1..parts as usize).map(|i| path.start + (path.end - path.start) * i as f64 / parts));
        }
        stops.push(path.end);
        let kinks = match &path.curve {
            Curve::Spline(spline) => smooth_parts(&spline.knots, spline.degree),
            _ => Vec::new(),
        };
        let mut steps: Vec<[End; 2]> = Vec::with_capacity(stops.len());
        for step in stops.windows(2) {
            self.divide(path, [step[0], step[1]], limit, HALVINGS, &mut steps)?;
        }
        // The new curve has the drawn one's parameter, from low to high
        if path.end < path.start {
            steps.reverse();
            for step in &mut steps {
                step.reverse();
            }
        }
        let mut knots = vec![steps[0][0].t; 4];
        let mut points = vec![steps[0][0].point];
        for (i, [a, b]) in steps.iter().enumerate() {
            let third = (b.t - a.t) / 3.0;
            points.extend([a.point + a.way * third, b.point - b.way * third]);
            let last = i + 1 == steps.len();
            // Without a kink the point between two steps lies on the line between its neighbours
            let kink = !last && kinks.contains(&b.t);
            if last || kink {
                points.push(b.point);
            }
            knots.extend(vec![b.t; if last { 4 } else { 2 + usize::from(kink) }]);
        }
        let curve = Spline { degree: 3, knots, points, weights: Vec::new() };
        Ok(Segment { curve: Curve::Spline(Arc::new(curve)), start: path.start, end: path.end })
    }

    /// The steps between two parameters of the drawn curve, short enough for the limit.
    fn divide(&self, path: &Segment, at: [f64; 2], limit: f64, left: u32, steps: &mut Vec<[End; 2]>) -> Result<()> {
        // From inside the step, so that at a kink each side has its own direction
        let ends = [self.end(path, at[0], at[1])?, self.end(path, at[1], at[0])?];
        let [a, b] = ends;
        let width = at[1] - at[0];
        let mut off: f64 = 0.0;
        for s in LOOKS {
            let (r, square) = (1.0 - s, s * s);
            let whole = a.point * (r * r * (1.0 + 2.0 * s))
                + b.point * (square * (3.0 - 2.0 * s))
                + (a.way * (s * r * r) - b.way * (square * r)) * width;
            off = off.max((whole - self.over(path, at[0] + width * s)?).length());
        }
        // Between the seven places the error of a cubic is at most a little larger than at them
        if off <= 0.8 * limit {
            steps.push(ends);
            return Ok(());
        }
        let middle = (at[0] + at[1]) * 0.5;
        if left == 0 || off.is_nan() || middle == at[0] || middle == at[1] {
            return Err(Error::limit(format!("a curve on a surface could not be followed to {limit} mm")));
        }
        self.divide(path, [at[0], middle], limit, left - 1, steps)?;
        self.divide(path, [middle, at[1]], limit, left - 1, steps)
    }

    /// Point and derivative at t, as they are on the side of `inside`.
    fn end(&self, path: &Segment, t: f64, inside: f64) -> Result<End> {
        let [_, way, _] = match &path.curve {
            Curve::Spline(spline) if inside < t => {
                spline.derivatives_in(span_before(&spline.knots, spline.degree, t), t)
            }
            curve => curve.derivatives(t),
        };
        let at = self.inside(path.curve.point(t))?;
        let there = self.derivatives(at.x, at.y);
        let way = there.u * way.x + there.v * way.y;
        if way.length() == 0.0 {
            return Err(Error::limit("a curve on a surface stands still"));
        }
        Ok(End { t, point: there.point, way })
    }

    fn over(&self, path: &Segment, t: f64) -> Result<Vec3> {
        let at = self.inside(path.curve.point(t))?;
        Ok(self.point(at.x, at.y))
    }

    /// The parameters, moved into the range of the surface where only rounding took them out.
    fn inside(&self, at: Vec3) -> Result<Vec3> {
        if at.z != 0.0 {
            return Err(Error::refused("a curve in the parameters of a surface needs z = 0"));
        }
        let Surface::Spline(spline) = self else { return Ok(at) };
        let mut result = [at.x, at.y];
        for (t, (first, last)) in result.iter_mut().zip([spline.domain_u(), spline.domain_v()]) {
            let slack = OUTSIDE * (last - first);
            if !(*t >= first - slack && *t <= last + slack) {
                return Err(Error::refused(format!(
                    "a drawn curve leaves its surface: {t} is not in {first} to {last}"
                )));
            }
            *t = t.clamp(first, last);
        }
        Ok(Vec3::new(result[0], result[1], 0.0))
    }
}

/// The end of a step.
#[derive(Clone, Copy)]
struct End {
    /// The parameter of the drawn curve.
    t: f64,
    point: Vec3,
    /// The derivative by t.
    way: Vec3,
}
