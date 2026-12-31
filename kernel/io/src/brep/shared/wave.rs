// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves as files have them, each with the parameter of the file.

use super::fit;
use geom::{Curve, Frame, Hyperbola, Parabola, Segment, Spline};
use num::{Matrix, Vec3};
use std::sync::Arc;

/// A curve that keeps the parameter that the file gives it. A curve in u and v has z = 0.
#[derive(Clone, Debug)]
pub enum Wave {
    /// One of ours, with the same parameter.
    Own(Curve),
    /// x = t² / 4f along the axis of the frame.
    Parabola(Parabola),
    /// The branch on the side of x.
    Hyperbola(Hyperbola),
    /// Beside another one: `by` times the direction of the curve × `normal`.
    Beside(Box<Wave>, Vec3, f64),
    /// Another one whose parameter is a t + b.
    Scaled(Box<Wave>, f64, f64),
    /// Another one between two of its parameters.
    Part(Box<Wave>, f64, f64),
}

/// So exact is a curve that has to be put together from places, in millimetres.
const EXACT: f64 = 1e-7;

impl Wave {
    /// The point at t and the direction there, per unit of t.
    pub fn at(&self, t: f64) -> (Vec3, Vec3) {
        match self {
            Wave::Own(curve) => {
                let [p, way, _] = curve.derivatives(t);
                (p, way)
            }
            Wave::Parabola(curve) => {
                let [p, way, _] = curve.derivatives(t);
                (p, way)
            }
            Wave::Hyperbola(curve) => {
                let [p, way, _] = curve.derivatives(t);
                (p, way)
            }
            Wave::Beside(base, normal, by) => {
                let (p, way, bend) = base.second(t);
                let side = way.cross(*normal);
                let (length, turn) = (side.length(), bend.cross(*normal));
                if length == 0.0 {
                    return (p, way);
                }
                let unit = side / length;
                (p + unit * *by, way + (turn - unit * unit.dot(turn)) * (*by / length))
            }
            Wave::Scaled(base, a, b) => {
                let (p, way) = base.at(a * t + b);
                (p, way * *a)
            }
            Wave::Part(base, ..) => base.at(t),
        }
    }

    /// The curve below, when only its shape counts.
    pub fn shape(&self) -> &Wave {
        match self {
            Wave::Scaled(base, ..) | Wave::Part(base, ..) => base.shape(),
            _ => self,
        }
    }

    fn second(&self, t: f64) -> (Vec3, Vec3, Vec3) {
        let own = |[p, a, b]: [Vec3; 3]| (p, a, b);
        match self {
            Wave::Own(curve) => own(curve.derivatives(t)),
            Wave::Parabola(curve) => own(curve.derivatives(t)),
            Wave::Hyperbola(curve) => own(curve.derivatives(t)),
            Wave::Scaled(base, a, b) => {
                let (p, way, bend) = base.second(a * t + b);
                (p, way * *a, bend * (a * a))
            }
            Wave::Part(base, ..) => base.second(t),
            Wave::Beside(..) => {
                let (p, way) = self.at(t);
                let step = 1e-6 * (1.0 + t.abs());
                (p, way, (self.at(t + step).1 - self.at(t - step).1) / (2.0 * step))
            }
        }
    }

    /// The first and the last parameter of a curve that has ends, or one turn.
    pub fn range(&self) -> Option<(f64, f64)> {
        match self {
            Wave::Own(Curve::Line { .. }) | Wave::Parabola(_) | Wave::Hyperbola(_) => None,
            Wave::Own(Curve::Spline(spline)) => Some(spline.domain()),
            Wave::Own(_) => Some((0.0, std::f64::consts::TAU)),
            Wave::Beside(base, ..) => base.range(),
            Wave::Part(_, from, to) => Some((from.min(*to), from.max(*to))),
            Wave::Scaled(base, a, b) => {
                let (low, high) = base.range()?;
                let (low, high) = ((low - b) / a, (high - b) / a);
                Some((low.min(high), low.max(high)))
            }
        }
    }

    /// The piece from one parameter to another as one of our curves, exact but for a curve beside a spline or an ellipse.
    /// Its parameter can be another one.
    pub fn piece(&self, from: f64, to: f64) -> Result<Segment, String> {
        if !(from.is_finite() && to.is_finite()) || from == to {
            return Err("a curve without a length, or without an end".into());
        }
        let text = |error: num::Error| error.to_string();
        let (low, high) = (from.min(to), from.max(to));
        let piece = match self {
            Wave::Own(Curve::Spline(spline)) => {
                let (first, last) = spline.domain();
                let slack = 1e-6 * (last - first);
                if low < first - slack || high > last + slack {
                    return Err(format!("a piece from {low} to {high} of a spline from {first} to {last}"));
                }
                let (low, high) = (low.max(first), high.min(last));
                let curve = Curve::Spline(spline.clone());
                return Ok(Segment { curve, start: from.clamp(low, high), end: to.clamp(low, high) });
            }
            Wave::Own(curve) => return Ok(Segment { curve: curve.clone(), start: from, end: to }),
            Wave::Parabola(curve) => curve.piece(low, high).map_err(text)?,
            Wave::Hyperbola(curve) => curve.piece(low, high).map_err(text)?,
            Wave::Scaled(base, a, b) => return base.piece(a * from + b, a * to + b),
            Wave::Part(base, ..) => return base.piece(from, to),
            Wave::Beside(base, normal, by) => {
                if let Wave::Own(Curve::Line { origin, direction }) = &**base {
                    let side = direction.cross(*normal).unit().unwrap_or(Vec3::ZERO);
                    let curve = Curve::Line { origin: *origin + side * *by, direction: *direction };
                    return Ok(Segment { curve, start: from, end: to });
                }
                if let Wave::Own(Curve::Circle { frame, radius }) = &**base {
                    let radius = radius + by * frame.z.dot(*normal);
                    if frame.z.cross(*normal).length() < 1e-12 && radius > 0.0 {
                        return Ok(Segment { curve: Curve::Circle { frame: *frame, radius }, start: from, end: to });
                    }
                }
                let stops = base.stops(low, high);
                let spline = fit::through(&|t| Some(self.at(t)), &stops, &|a, b| (a - b).length() <= EXACT)
                    .ok_or("a curve beside another one could not be followed")?;
                Segment { curve: Curve::Spline(Arc::new(spline)), start: low, end: high }
            }
        };
        Ok(if from < to { piece } else { piece.reversed() })
    }

    /// The places between two parameters where the curve can have a kink, with both ends and some between.
    pub fn stops(&self, low: f64, high: f64) -> Vec<f64> {
        let mut stops = match self {
            Wave::Own(Curve::Spline(spline)) => {
                spline.knots.iter().copied().filter(|t| *t > low && *t < high).collect::<Vec<_>>()
            }
            Wave::Own(Curve::Line { .. }) => Vec::new(),
            Wave::Beside(base, ..) | Wave::Part(base, ..) => base.stops(low, high),
            Wave::Scaled(base, a, b) => {
                let ends = [a * low + b, a * high + b];
                let stops = base.stops(ends[0].min(ends[1]), ends[0].max(ends[1]));
                stops.into_iter().map(|t| (t - b) / a).collect()
            }
            _ => (1..8).map(|i| low + (high - low) * f64::from(i) / 8.0).collect(),
        };
        stops.retain(|t| *t > low && *t < high);
        stops.extend([low, high]);
        stops.sort_by(f64::total_cmp);
        stops.dedup_by(|a, b| (*a - *b).abs() <= 1e-12 * (high - low));
        stops
    }

    /// The curve where a matrix puts it, with the same parameter. `None` when the matrix does not keep shapes.
    pub fn moved(&self, matrix: &Matrix) -> Option<Wave> {
        let scale = matrix.even_scale()?.abs();
        let put = |frame: &Frame| {
            let axis = |v: Vec3| matrix.vector(v).unit();
            let (x, y) = (axis(frame.x)?, axis(frame.y)?);
            Some(Frame { origin: matrix.point(frame.origin), x, y, z: x.cross(y) })
        };
        Some(match self {
            Wave::Own(curve) => {
                let moved = Wave::Own(curve.moved(matrix)?);
                // The parameter of a line grows with its length
                if matches!(curve, Curve::Line { .. }) && scale != 1.0 {
                    Wave::Scaled(Box::new(moved), scale, 0.0)
                } else {
                    moved
                }
            }
            Wave::Parabola(curve) => {
                let moved = Parabola::new(put(&curve.frame)?, curve.focal * scale).ok()?;
                if scale == 1.0 {
                    Wave::Parabola(moved)
                } else {
                    Wave::Scaled(Box::new(Wave::Parabola(moved)), scale, 0.0)
                }
            }
            Wave::Hyperbola(curve) => {
                Wave::Hyperbola(Hyperbola::new(put(&curve.frame)?, curve.major * scale, curve.minor * scale).ok()?)
            }
            Wave::Beside(base, normal, by) => {
                // A mirror turns the side over
                let side = if matrix.determinant() < 0.0 { -scale } else { scale };
                Wave::Beside(Box::new(base.moved(matrix)?), matrix.vector(*normal).unit()?, by * side)
            }
            Wave::Scaled(base, a, b) => Wave::Scaled(Box::new(base.moved(matrix)?), *a, *b),
            Wave::Part(base, from, to) => Wave::Part(Box::new(base.moved(matrix)?), *from, *to),
        })
    }
}

/// All knots of a closed spline that goes on behind its ends: one knot for each of its points, each as often as it counts,
/// and before and behind them as many as belong to the first and last piece.
pub fn around(degree: usize, knots: &[(f64, usize)], points: usize) -> Result<Vec<f64>, &'static str> {
    let wrong = "the knots of a closed spline do not fit its points";
    let (Some(&(first, times)), Some(&(last, end))) = (knots.first(), knots.last()) else { return Err(wrong) };
    // A small file must not ask for many knots
    let count: usize = knots[..knots.len() - 1].iter().map(|knot| knot.1.min(100)).sum();
    if times != end || count != points || count == 0 || times > degree || !(1..=25).contains(&degree) || first >= last {
        return Err(wrong);
    }
    let period = last - first;
    let flat: Vec<f64> = knots[..knots.len() - 1].iter().flat_map(|&(t, n)| std::iter::repeat_n(t, n)).collect();
    let knot = |i: isize| {
        let (turn, at) = (i.div_euclid(count as isize), i.rem_euclid(count as isize) as usize);
        flat[at] + period * turn as f64
    };
    let more = (degree + 1 - times) as isize;
    Ok((-more..(count + times) as isize + more).map(knot).collect())
}

/// Such a spline with its ends in the curve.
pub fn unrolled(
    degree: usize,
    knots: &[(f64, usize)],
    points: &[Vec3],
    weights: &[f64],
) -> Result<Spline, &'static str> {
    let all = around(degree, knots, points.len())?;
    let number = all.len() - degree - 1;
    let weights: Vec<f64> =
        if weights.is_empty() { Vec::new() } else { (0..number).map(|i| weights[i % points.len()]).collect() };
    let points = (0..number).map(|i| points[i % points.len()]).collect();
    let spline = Spline { degree, knots: all, points, weights };
    spline.check()?;
    Ok(spline.piece(knots[0].0, knots[knots.len() - 1].0))
}
