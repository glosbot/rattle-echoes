// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pieces of curves, and splines written another way.

use crate::spline::basis::{shares, span};
use crate::{Curve, Segment, Spline};
use num::{Error, Result, Vec3};
use std::sync::Arc;

impl Segment {
    /// The piece of this piece between two of its parameters, walked from the first to the second. The parameters keep
    /// their meaning. Refused are places outside, and two that are the same.
    pub fn cut(&self, from: f64, to: f64) -> Result<Segment> {
        self.checked()?;
        let (low, high) = (self.start.min(self.end), self.start.max(self.end));
        if !(from >= low && from <= high && to >= low && to <= high) {
            return Err(Error::refused(format!("a piece from {from} to {to} leaves the curve, from {low} to {high}")));
        }
        if from == to {
            return Err(Error::refused("a piece of a curve needs two different ends"));
        }
        Ok(Segment { curve: self.curve.clone(), start: from, end: to })
    }

    /// The pieces between places of the curve, from its start to its end. The places need no order; those at an end and
    /// repeated ones cut nothing.
    pub fn split(&self, places: &[f64]) -> Result<Vec<Segment>> {
        self.checked()?;
        let (low, high) = (self.start.min(self.end), self.start.max(self.end));
        if let Some(t) = places.iter().find(|t| !(**t >= low && **t <= high)) {
            return Err(Error::refused(format!("{t} lies outside of the curve, from {low} to {high}")));
        }
        let mut stops = places.to_vec();
        stops.extend([low, high]);
        stops.sort_by(f64::total_cmp);
        stops.dedup();
        if self.end < self.start {
            stops.reverse();
        }
        Ok(stops.windows(2).map(|p| Segment { curve: self.curve.clone(), start: p[0], end: p[1] }).collect())
    }

    /// A closed curve that begins and ends at another of its places. A circle and an ellipse stay what they are; a spline
    /// gets the parameters from `t` on, one round long.
    pub fn starting_at(&self, t: f64) -> Result<Segment> {
        self.checked()?;
        let (low, high) = (self.start.min(self.end), self.start.max(self.end));
        if (self.start_point() - self.end_point()).length() > 1e-6 || !(high > low) {
            return Err(Error::refused("only a closed curve can begin elsewhere"));
        }
        if !(t >= low && t <= high) {
            return Err(Error::refused(format!("{t} lies outside of the curve, from {low} to {high}")));
        }
        if t == low || t == high {
            return Ok(self.clone());
        }
        let Curve::Spline(spline) = &self.curve else {
            return Ok(Segment { curve: self.curve.clone(), start: t, end: t + (self.end - self.start) });
        };
        let (one, two) = (spline.piece(t, high), spline.piece(low, t).with_domain(high, high + t - low)?);
        let curve = Curve::Spline(Arc::new(one.followed_by(&two)));
        let (first, last) = (t, high + t - low);
        let (start, end) = if self.start < self.end { (first, last) } else { (last, first) };
        Ok(Segment { curve, start, end })
    }
}

impl Spline {
    /// The same curve with parameters from `first` to `last`.
    pub fn with_domain(&self, first: f64, last: f64) -> Result<Spline> {
        if !(first < last && first.is_finite() && last.is_finite()) {
            return Err(Error::refused("the parameters of a spline have to rise"));
        }
        let (from, to) = self.domain();
        let map = |t: f64| {
            if t == to { last } else { first + (last - first) * ((t - from) / (to - from)) }
        };
        let result = Spline { knots: self.knots.iter().map(|&t| map(t)).collect(), ..self.clone() };
        result.check().map_err(Error::refused)?;
        Ok(result)
    }

    /// This one and another one of the same degree that begins where it ends, at the same parameter. Both have ends that
    /// are points. The joint keeps its knots, as many as the degree.
    pub(super) fn followed_by(&self, next: &Spline) -> Spline {
        let (p, count) = (self.degree, self.points.len());
        let mut knots = self.knots[..count + p].to_vec();
        knots.extend_from_slice(&next.knots[p + 1..]);
        let mut points = self.points.clone();
        points.extend_from_slice(&next.points[1..]);
        let mut weights = Vec::new();
        if !(self.weights.is_empty() && next.weights.is_empty()) {
            let all = |curve: &Spline| {
                if curve.weights.is_empty() { vec![1.0; curve.points.len()] } else { curve.weights.clone() }
            };
            weights = all(self);
            let other = all(next);
            let factor = weights[count - 1] / other[0];
            weights.extend(other[1..].iter().map(|w| w * factor));
        }
        Spline { degree: p, knots, points, weights }
    }

    /// The curve bent so that it goes through `to` at the parameter t. Only the points with the numbers from `first` to
    /// `last` move, and the squares of their ways are as small as possible together. The weights stay.
    pub fn pulled(&self, t: f64, to: Vec3, first: usize, last: usize) -> Result<Spline> {
        self.check().map_err(Error::refused)?;
        if !to.is_finite() {
            return Err(Error::refused("the point to pull to is infinite or not a number"));
        }
        let (low, high) = self.domain();
        if !(t >= low && t <= high) {
            return Err(Error::refused(format!("{t} lies outside of the curve, from {low} to {high}")));
        }
        if first > last || last >= self.points.len() {
            return Err(Error::refused("the points that may move are not there"));
        }
        let s = span(&self.knots, self.degree, t);
        let share = shares::<1>(&self.knots, self.degree, s, t)[0];
        let weight = |i: usize| if self.weights.is_empty() { 1.0 } else { self.weights[i] };
        let start = s - self.degree;
        let whole: f64 = (0..=self.degree).map(|j| share[j] * weight(start + j)).sum();
        let moving: Vec<(usize, f64)> = (0..=self.degree)
            .map(|j| (start + j, share[j] * weight(start + j) / whole))
            .filter(|(i, part)| *i >= first && *i <= last && *part > 0.0)
            .collect();
        let square: f64 = moving.iter().map(|(_, part)| part * part).sum();
        if square < 1e-12 {
            return Err(Error::refused("the points that may move do not reach this place of the curve"));
        }
        let way = to - self.point(t);
        let mut result = self.clone();
        for (i, part) in moving {
            result.points[i] = result.points[i] + way * (part / square);
        }
        Ok(result)
    }
}
