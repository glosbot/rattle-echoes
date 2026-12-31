// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves made longer.

use super::bend::rising;
use crate::crossing::{Area, curve_and_surface};
use crate::spline::basis::span_before;
use crate::{Curve, Frame, Segment, Spline};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// How a curve goes on behind its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extend {
    /// Straight ahead.
    Straight,
    /// On the circle that touches the end and bends as the curve does there; straight where it does not bend.
    Round,
    /// As the curve itself goes on: a circle on its circle, a spline on its last polynomial piece.
    Natural,
}

impl Segment {
    /// The new piece alone, `length` millimetres long. It begins at the end of this one, or with `at_end` false at its
    /// start, and runs away from it.
    pub fn extension(&self, at_end: bool, length: f64, how: Extend) -> Result<Segment> {
        self.checked()?;
        if !(length > 0.0 && length.is_finite()) {
            return Err(Error::refused("a curve is made longer by a length above 0"));
        }
        if !at_end {
            return self.reversed().extension(true, length, how);
        }
        let sign = if self.end < self.start { -1.0 } else { 1.0 };
        // The derivatives of the piece that ends here, not of one behind it
        let [point, way, bend] = match &self.curve {
            Curve::Spline(spline) if sign > 0.0 => {
                spline.derivatives_in(span_before(&spline.knots, spline.degree, self.end), self.end)
            }
            curve => curve.derivatives(self.end),
        };
        let speed = way.length();
        let ahead = (way * sign).unit().ok_or_else(|| Error::refused("the curve has no direction at its end"))?;
        let straight = Segment { curve: Curve::Line { origin: point, direction: ahead }, start: 0.0, end: length };
        if let Curve::Line { .. } = self.curve {
            let curve = self.curve.clone();
            return Ok(Segment { curve, start: self.end, end: self.end + sign * length });
        }
        match how {
            Extend::Straight => Ok(straight),
            Extend::Round => {
                let across = (bend - ahead * bend.dot(ahead)) / (speed * speed);
                let curvature = across.length();
                // Less than 1e-9 mm beside the straight line
                let Some(inwards) = across.unit().filter(|_| curvature * length * length > 1e-9) else {
                    return Ok(straight);
                };
                let radius = 1.0 / curvature;
                if length * curvature > std::f64::consts::TAU {
                    return Err(Error::refused("the circle at the end of the curve is shorter than the new piece"));
                }
                let frame = Frame { origin: point + inwards * radius, x: -inwards, y: ahead, z: ahead.cross(inwards) };
                Ok(Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: length * curvature })
            }
            Extend::Natural => match &self.curve {
                Curve::Circle { radius, .. } => {
                    let new = Segment { start: self.end, end: self.end + sign * length / radius, ..self.clone() };
                    // Refused are more turns than a piece of a circle may have
                    new.checked()?;
                    Ok(new)
                }
                Curve::Spline(spline) => natural(spline, self.end, sign > 0.0, length),
                curve => {
                    // One round more is always enough; the length is found on it
                    let round = Segment { curve: curve.clone(), start: self.end, end: self.end + sign * 7.0 };
                    let rounds = (length / round.length()).ceil();
                    let far = Segment { end: self.end + sign * 7.0 * rounds, ..round };
                    let end = far.at_length(length)?;
                    Ok(Segment { end, ..far })
                }
            },
        }
    }

    /// This piece made longer by `length` millimetres, at its end or at its start: the same curve where it can go on as
    /// itself, otherwise one spline. The old part stays where it is, exactly.
    pub fn extended(&self, at_end: bool, length: f64, how: Extend) -> Result<Segment> {
        self.checked()?;
        let new = self.extension(at_end, length, how)?;
        self.with_extension(at_end, new)
    }

    /// The same up to the first place where the new piece meets a surface, at most `length` millimetres on.
    pub fn extended_until(&self, at_end: bool, length: f64, how: Extend, until: &Area) -> Result<Segment> {
        self.checked()?;
        let new = self.extension(at_end, length, how)?;
        let common = curve_and_surface(&new, until).map_err(Error::refused)?;
        let off = |t: f64| (t - new.start).abs();
        let places = common.places.iter().map(|hit| hit.t).chain(common.along.iter().flat_map(|a| [a.0, a.1]));
        let first = places.filter(|&t| (new.curve.point(t) - new.start_point()).length() > 1e-6);
        let first = first.min_by(|a, b| off(*a).total_cmp(&off(*b)));
        let end = first.ok_or_else(|| Error::refused("the longer curve does not meet the surface"))?;
        self.with_extension(at_end, Segment { end, ..new })
    }

    /// The new piece from the end of this one, or with `at_end` false from its start, to a point. It goes on with the same
    /// direction (`order` 1), also the same curvature (2), also the same change of the curvature (3). It is the one
    /// polynomial of the degree `order` + 1 that does so when it is walked with even speed at its beginning, as long as the
    /// straight way to the point.
    pub fn extension_to(&self, at_end: bool, point: Vec3, order: usize) -> Result<Segment> {
        self.checked()?;
        if !at_end {
            return self.reversed().extension_to(true, point, order);
        }
        if !point.is_finite() {
            return Err(Error::refused("the point to reach is infinite or not a number"));
        }
        if !(1..=3).contains(&order) {
            return Err(Error::refused("a curve goes on with 1 to 3 of its derivatives"));
        }
        let sign = if self.end < self.start { -1.0 } else { 1.0 };
        let d = rising(&self.curve, self.end, sign > 0.0, 3);
        let speed = d[1].length();
        let ahead = (d[1] * sign).unit().ok_or_else(|| Error::refused("the curve has no direction at its end"))?;
        let long = (point - d[0]).length();
        if !(long > 1e-9 && long.is_finite()) {
            return Err(Error::refused("the curve ends in this point already"));
        }
        // The derivatives by the length: what the change of the speed adds is taken off
        let (more, third) = (d[2].dot(ahead), d[3] * sign);
        let bend = (d[2] - ahead * more) / (speed * speed);
        let jerk = bend.dot(bend) * speed.powi(3) + third.dot(ahead);
        let turn = (third - bend * (3.0 * speed * more) - ahead * jerk) / speed.powi(3);
        // Points whose first differences are these derivatives over the length of the way
        let n = (order + 1) as f64;
        let (one, two) = (ahead * (long / n), bend * (long * long / (n * (n - 1.0))));
        let mut points = vec![d[0], d[0] + one];
        if order > 1 {
            points.push(d[0] + one * 2.0 + two);
        }
        if order > 2 {
            points.push(d[0] + one * 3.0 + two * 3.0 + turn * (long.powi(3) / (n * (n - 1.0) * (n - 2.0))));
        }
        points.push(point);
        let mut knots = vec![0.0; order + 2];
        knots.extend(vec![long; order + 2]);
        let piece = Spline { degree: order + 1, knots, points, weights: Vec::new() };
        Ok(Segment { curve: Curve::Spline(Arc::new(piece)), start: 0.0, end: long })
    }

    /// This piece made longer up to a point, see `extension_to`: one spline that keeps the old part exactly.
    pub fn extended_to(&self, at_end: bool, point: Vec3, order: usize) -> Result<Segment> {
        self.checked()?;
        self.with_extension(at_end, self.extension_to(at_end, point, order)?)
    }

    fn with_extension(&self, at_end: bool, new: Segment) -> Result<Segment> {
        if new.curve == self.curve {
            return Ok(if at_end {
                Segment { end: new.end, ..self.clone() }
            } else {
                Segment { start: new.end, ..self.clone() }
            });
        }
        let pieces = if at_end { [self.clone(), new] } else { [new.reversed(), self.clone()] };
        let spline = Spline::joined(&pieces, 1e-9)?;
        let (start, end) = spline.domain();
        Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
    }
}

/// The polynomial piece of a spline that ends (`rising`) or begins at t, as far as `length` millimetres beyond t.
fn natural(spline: &Spline, t: f64, rising: bool, length: f64) -> Result<Segment> {
    if !rising {
        let (first, last) = spline.domain();
        let back = natural(&spline.reversed(), first + last - t, true, length)?;
        let Curve::Spline(curve) = &back.curve else { return Ok(back) };
        let (from, to) = curve.domain();
        // Its own parameters again: they fall from t on
        let curve = curve.reversed().with_domain(first + last - to, first + last - from)?;
        let (start, end) = curve.domain();
        return Ok(Segment { curve: Curve::Spline(Arc::new(curve)), start: end, end: start });
    }
    let s = span_before(&spline.knots, spline.degree, t);
    let speed = |t: f64| spline.derivatives_in(s, t)[1].length();
    let rows = spline.rows();
    let begin = speed(t);
    // Until the piece is long enough. With weights the curve can run to infinity: `far` is a step that goes past there
    let (mut step, mut near, mut far) = (length / begin, 0.0, f64::INFINITY);
    for _ in 0..200 {
        let to = t + step;
        let mut points: Vec<Vec3> = Vec::new();
        let mut weights = Vec::new();
        for i in 0..=spline.degree {
            let mut arguments = vec![t; spline.degree - i];
            arguments.extend(vec![to; i]);
            let q = rows.polar(s, &arguments)[0];
            points.push(q.point());
            weights.push(q.w);
        }
        if weights.iter().all(|&w| w > 1e-9 * rows.net[s].w) {
            let mut knots = vec![t; spline.degree + 1];
            knots.extend(vec![to; spline.degree + 1]);
            if spline.weights.is_empty() {
                weights.clear();
            }
            let piece = Spline { degree: spline.degree, knots, points, weights };
            piece.check().map_err(Error::refused)?;
            if piece.length(t, to) >= length {
                let whole = Segment { curve: Curve::Spline(Arc::new(piece.clone())), start: t, end: to };
                let end = whole.at_length(length)?;
                let piece = if end < to { piece.piece(t, end) } else { piece };
                return Ok(Segment { curve: Curve::Spline(Arc::new(piece)), start: t, end });
            }
            near = step;
        } else {
            far = step;
        }
        step = if far.is_finite() { (near + far) * 0.5 } else { step * 2.0 };
        if step <= near || step >= far {
            return Err(Error::refused("the spline runs to infinity before the new piece is long enough"));
        }
    }
    Err(Error::refused("the spline does not go on for that length"))
}
