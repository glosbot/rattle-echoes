// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Splines near many points, with few points of their own.

use super::bend::rising;
use super::equations::{Shares, least_squares};
use super::follow;
use super::through::ring;
use crate::spline::basis::{shares, span};
use crate::spline::net::{Rows, Weighted};
use crate::{Curve, Segment, Spline};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// A curve near points.
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    /// The curve, of degree 3.
    pub curve: Spline,
    /// How far the farthest of the points lies from the curve, in millimetres.
    pub distance: f64,
}

/// The points with their places on the curve, and what is known at its ends.
struct Cloud {
    /// Measured from the first one.
    points: Vec<Vec3>,
    places: Vec<f64>,
    /// The length of the way through all points, which is the last parameter.
    whole: f64,
    closed: bool,
    /// Unit vectors at the first and the last point.
    ends: [Option<Vec3>; 2],
}

impl Cloud {
    /// The spline of degree 3 with these inner knots, or for a closed one the knots of a round, that misses the points
    /// least. An open one begins in the first point and ends in the last one.
    fn least(&self, inner: &[f64]) -> Option<Spline> {
        let (knots, count) = if self.closed {
            (ring(inner, self.whole, 0), inner.len())
        } else {
            let mut knots = vec![0.0; 4];
            knots.extend_from_slice(inner);
            knots.extend([self.whole; 4]);
            (knots, inner.len() + 4)
        };
        // What is known already: the ends, and with a direction the points beside them
        let mut known: Vec<Option<Vec3>> = vec![None; count];
        if !self.closed {
            let end = self.points[self.points.len() - 1];
            if let Some(way) = self.ends[0] {
                known[1] = Some(self.points[0] + way * ((knots[4] - knots[1]) / 3.0));
            }
            if let Some(way) = self.ends[1] {
                known[count - 2] = Some(end - way * ((knots[count + 2] - knots[count - 1]) / 3.0));
            }
            (known[0], known[count - 1]) = (Some(self.points[0]), Some(end));
        }
        let mut number = vec![usize::MAX; count];
        let mut unknown = 0;
        for i in (0..count).filter(|&i| known[i].is_none()) {
            number[i] = unknown;
            unknown += 1;
        }
        if unknown > 0 {
            let mut equations: Vec<Shares> = Vec::with_capacity(self.points.len());
            let mut right = Vec::with_capacity(self.points.len());
            for (&point, &t) in self.points.iter().zip(&self.places) {
                let s = span(&knots, 3, t);
                let share = shares::<1>(&knots, 3, s, t)[0];
                let mut row = Shares::new();
                let mut value = point;
                for j in 0..4 {
                    let i = (s - 3 + j) % count;
                    match known[i] {
                        Some(point) => value = value - point * share[j],
                        None => row.push((number[i], share[j])),
                    }
                }
                if !row.is_empty() {
                    equations.push(row);
                    right.push(Weighted { p: value, w: 0.0 });
                }
            }
            let net = least_squares(unknown, &equations, &right, 1)?;
            for i in 0..count {
                if known[i].is_none() {
                    known[i] = Some(net[number[i]].p);
                }
            }
        }
        let mut points: Vec<Vec3> = known.into_iter().flatten().collect();
        if self.closed {
            points.extend_from_within(..3);
        }
        let net = points.into_iter().map(|p| Weighted { p, w: 1.0 }).collect();
        let whole = Rows { degree: 3, knots, width: 1, net }.piece(0.0, self.whole);
        let points = whole.net.iter().map(|q| q.p).collect();
        Some(Spline { degree: 3, knots: whole.knots, points, weights: Vec::new() })
    }

    /// Moves every place to where the curve is nearest to its point, and gives the distances there.
    fn settle(&mut self, curve: &Spline) -> Vec<f64> {
        let count = self.points.len();
        let mut result = Vec::with_capacity(count);
        for i in 0..count {
            let fixed = !self.closed && (i == 0 || i + 1 == count);
            if !fixed {
                self.places[i] = curve.nearest_from(self.points[i], self.places[i]);
            }
            result.push((curve.point(self.places[i]) - self.points[i]).length());
        }
        result
    }
}

impl Spline {
    /// A smooth curve of degree 3 that passes every point at a distance of at most `tolerance` millimetres, with far
    /// fewer points of its own when the tolerance allows it. The points are given in their order; those that repeat their
    /// neighbour count once.
    ///
    /// An open curve begins and ends exactly in the first and the last point, and leaves and reaches them in the
    /// directions `ends`, where these are given. A closed one goes back to the first point, which is not repeated, and
    /// is as smooth there as elsewhere.
    ///
    /// The squares of the distances are made as small as possible for few knots; where that is not enough, the steps with
    /// points too far away are cut at the middle one of their points. When there is nothing left to cut, the curve goes
    /// through all points.
    pub fn near_points(points: &[Vec3], closed: bool, ends: [Option<Vec3>; 2], tolerance: f64) -> Result<Fit> {
        if !(tolerance > 0.0 && tolerance.is_finite()) {
            return Err(Error::refused("a tolerance has to be above 0"));
        }
        if points.iter().any(|p| !p.length().is_finite()) {
            return Err(Error::refused("a point is not a number"));
        }
        if closed && ends != [None, None] {
            return Err(Error::refused("a closed curve has no ends with a direction"));
        }
        let mut chosen: Vec<Vec3> = Vec::with_capacity(points.len());
        for &point in points {
            if chosen.last().is_none_or(|last| (point - *last).length() > 1e-9) {
                chosen.push(point);
            }
        }
        while closed && chosen.len() > 1 && (chosen[0] - chosen[chosen.len() - 1]).length() <= 1e-9 {
            chosen.pop();
        }
        let count = chosen.len();
        if count < if closed { 3 } else { 2 } {
            return Err(Error::refused("too few points for a curve"));
        }
        let mut directions = vec![None; count];
        let mut units = [None, None];
        for (i, end) in ends.iter().enumerate() {
            if let Some(end) = end {
                units[i] = Some(end.unit().ok_or_else(|| Error::refused("a direction has no length"))?);
                directions[i * (count - 1)] = units[i];
            }
        }
        let through = || {
            let mut curve = Spline::through_with(&chosen, closed, &directions)?;
            let last = curve.points.len() - 1;
            (curve.points[0], curve.points[last]) = (chosen[0], chosen[if closed { 0 } else { count - 1 }]);
            Ok(Fit { curve, distance: 0.0 })
        };
        if count < 5 {
            return through();
        }
        let origin = chosen[0];
        let mut places = vec![0.0];
        for i in 1..=count {
            places.push(places[i - 1] + (chosen[i % count] - chosen[i - 1]).length());
        }
        let whole = places[if closed { count } else { count - 1 }];
        places.truncate(count);
        let first = places.clone();
        let mut cloud =
            Cloud { points: chosen.iter().map(|&p| p - origin).collect(), places, whole, closed, ends: units };
        let mut inner: Vec<f64> = if closed { (0..4).map(|i| whole * i as f64 / 4.0).collect() } else { Vec::new() };
        for _ in 0..100 {
            // The places have to fit the curve, and the curve the places
            let mut best: Option<(Spline, Vec<f64>, Vec<f64>, f64)> = None;
            cloud.places.clone_from(&first);
            for _ in 0..6 {
                let Some(curve) = cloud.least(&inner) else { break };
                let far = cloud.settle(&curve);
                let most = far.iter().copied().fold(0.0, f64::max);
                let gain = best.as_ref().map_or(1.0, |old| 1.0 - most / old.3);
                if gain > 0.0 {
                    best = Some((curve, far, cloud.places.clone(), most));
                }
                if most <= tolerance || gain < 0.02 {
                    break;
                }
            }
            let Some((mut curve, far, places, most)) = best else { return through() };
            if most <= tolerance {
                curve.points.iter_mut().for_each(|p| *p = origin + *p);
                if !closed {
                    let last = curve.points.len() - 1;
                    (curve.points[0], curve.points[last]) = (chosen[0], chosen[count - 1]);
                }
                return Ok(Fit { curve, distance: most });
            }
            let mut stops = inner.clone();
            if !closed {
                stops.insert(0, 0.0);
            }
            stops.push(whole);
            for step in stops.windows(2) {
                let holds = |i: &usize| places[*i] >= step[0] && places[*i] <= step[1];
                let mut own: Vec<f64> = Vec::new();
                let mut bad = false;
                for i in (0..count).filter(holds) {
                    own.push(places[i]);
                    bad = bad || far[i] > tolerance;
                }
                own.sort_by(f64::total_cmp);
                own.dedup();
                if bad && own.len() >= 3 {
                    let middle = own.len() / 2;
                    inner.push((own[middle - 1] + own[middle]) * 0.5);
                }
            }
            if inner.len() + 2 - usize::from(closed) == stops.len() || inner.len() + 2 >= count {
                return through();
            }
            inner.sort_by(f64::total_cmp);
            inner.dedup();
        }
        through()
    }
}

impl Segment {
    /// A spline without weights within `limit` millimetres of the piece, compared at many places between two knots, with
    /// few points and the same parameters. For programs that take no weights: a circle, an ellipse and a hyperbola are
    /// exact only with them. A spline that has none already only loses what it can within the limit.
    pub fn without_weights(&self, limit: f64) -> Result<Segment> {
        self.checked()?;
        let (low, high) = (self.start.min(self.end), self.start.max(self.end));
        let plain = match &self.curve {
            Curve::Spline(spline) if spline.weights.is_empty() => spline.piece(low, high).simpler(limit)?,
            Curve::Line { .. } => Segment { start: low, end: high, ..self.clone() }.to_spline(),
            curve => {
                let mut stops = vec![low];
                if let Curve::Spline(spline) = curve {
                    stops.extend(spline.knots.iter().filter(|&&t| t > low && t < high));
                    stops.dedup();
                }
                stops.push(high);
                let function = |t: f64, before: bool| {
                    let d = rising(curve, t, before, 2);
                    Ok([d[0], d[1], d[2]])
                };
                follow(&function, &stops, limit * 0.5)?.simpler(limit * 0.5)?
            }
        };
        Ok(Segment { curve: Curve::Spline(Arc::new(plain)), start: self.start, end: self.end })
    }
}
