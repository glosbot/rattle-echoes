// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where a curve bends most and least, and where it goes over from one side to the other.

use super::bend::rising;
use crate::{Curve, Segment};
use num::{Error, Result, Vec3};
use std::f64::consts::PI;

/// The number of places at which a function is looked at in each part.
const PLACES: usize = 16;
/// More parts than this are not looked at.
const PARTS: usize = 20_000;

/// What is special about a place of a curve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Special {
    /// It bends more than on both sides.
    Most,
    /// It bends less than on both sides, and yet it bends.
    Least,
    /// It does not bend, and goes over from a left turn to a right one or back: a turning point.
    Turning,
}

/// A special place of a curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpecialPlace {
    /// The parameter.
    pub at: f64,
    /// What is special.
    pub kind: Special,
    /// Where it lies.
    pub point: Vec3,
    /// One over the radius, 0 at a turning point.
    pub curvature: f64,
}

/// The function on a part as a sum of Chebyshev polynomials, from its values at their places.
fn series(function: &dyn Fn(f64) -> f64, from: f64, to: f64) -> [f64; PLACES] {
    let n = PLACES as f64;
    let (middle, half) = ((from + to) * 0.5, (to - from) * 0.5);
    let angle = |j: usize| PI * (j as f64 + 0.5) / n;
    let values: Vec<f64> = (0..PLACES).map(|j| function(middle + half * angle(j).cos())).collect();
    let mut result = [0.0; PLACES];
    for (k, c) in result.iter_mut().enumerate() {
        let sum: f64 = values.iter().enumerate().map(|(j, v)| v * (k as f64 * angle(j)).cos()).sum();
        *c = sum * if k == 0 { 1.0 } else { 2.0 } / n;
    }
    result
}

/// The series of the derivative, up to a factor.
fn rise(c: &[f64; PLACES]) -> [f64; PLACES] {
    let mut d = [0.0; PLACES + 1];
    for k in (1..PLACES).rev() {
        d[k - 1] = if k + 1 < PLACES { d[k + 1] } else { 0.0 } + 2.0 * k as f64 * c[k];
    }
    let mut result = [0.0; PLACES];
    result.copy_from_slice(&d[..PLACES]);
    result[0] *= 0.5;
    result
}

/// Whether the first term is larger than all others together: then the function has no root.
fn is_clear(c: &[f64; PLACES]) -> bool {
    c[0].abs() > c[1..].iter().map(|x| x.abs()).sum::<f64>()
}

/// Every place in a part where a smooth function changes its sign. Below `noise` it counts as 0; a function that is that
/// small everywhere has none.
fn changes(function: &dyn Fn(f64) -> f64, from: f64, to: f64, noise: f64) -> Result<Vec<f64>> {
    let (mut waiting, mut found, mut seen) = (vec![(from, to)], Vec::new(), 0);
    let least = (to - from).abs() * 1e-9;
    while let Some((from, to)) = waiting.pop() {
        seen += 1;
        if seen > PARTS {
            return Err(Error::refused("the curve bends too unevenly to find its special places"));
        }
        let c = series(function, from, to);
        let size: f64 = c.iter().map(|x| x.abs()).sum();
        if !size.is_finite() {
            return Err(Error::refused("the curve stands still between its ends"));
        }
        let is_exact = c[PLACES - 3..].iter().map(|x| x.abs()).sum::<f64>() <= 1e-9 * size + noise;
        if size <= noise || is_exact && is_clear(&c) {
            continue;
        }
        let steady = is_exact && is_clear(&rise(&c));
        if !steady && (to - from).abs() > least {
            let middle = from + (to - from) * 0.5;
            waiting.push((middle, to));
            waiting.push((from, middle));
            continue;
        }
        let (mut a, mut b) = (from, to);
        let sign = function(a) > 0.0;
        if sign == (function(b) > 0.0) {
            continue;
        }
        for _ in 0..100 {
            let middle = a + (b - a) * 0.5;
            if (function(middle) > 0.0) == sign {
                a = middle;
            } else {
                b = middle;
            }
        }
        found.push(a + (b - a) * 0.5);
    }
    Ok(found)
}

impl Segment {
    /// Where the curve bends most and least, compared with what lies beside it, and its turning points, in walking order
    /// and without its ends. The curvature can also have its peak at a knot, where it goes on without a jump but with
    /// another slope; where it jumps nothing is listed.
    ///
    /// A line and a circle have no special places, and neither has a part of a curve that bends evenly. An error where the
    /// curve stands still.
    pub fn special_places(&self) -> Result<Vec<SpecialPlace>> {
        self.checked()?;
        let (low, high) = (self.start.min(self.end), self.start.max(self.end));
        if !(low.is_finite() && high.is_finite() && low < high) {
            return Err(Error::refused("a curve without a length, or without an end, has no special places"));
        }
        let mut stops = vec![low];
        match &self.curve {
            Curve::Line { .. } | Curve::Circle { .. } => return Ok(Vec::new()),
            Curve::Spline(spline) => stops.extend(spline.knots.iter().filter(|&&t| t > low && t < high)),
            Curve::Ellipse { .. } => {}
        }
        stops.push(high);
        stops.dedup();
        // The derivative of the square of the curvature, times a power of the speed
        let slope = |t: f64, before: bool| {
            let d = rising(&self.curve, t, before, 3);
            let (n, more, square) = (d[1].cross(d[2]), d[1].cross(d[3]), d[1].dot(d[1]));
            n.dot(more) * square - 3.0 * n.dot(n) * d[1].dot(d[2])
        };
        let across = |t: f64, before: bool| {
            let d = rising(&self.curve, t, before, 2);
            let speed = d[1].length();
            d[1].cross(d[2]) / (speed * speed * speed)
        };
        let mut found = Vec::new();
        for pair in stops.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            // What rounding makes of it, from the size of its parts
            let size = |t: f64| {
                let d = rising(&self.curve, t, false, 3).iter().map(|d| d.length()).collect::<Vec<_>>();
                d[1] * d[1] * d[1] * d[2] * (d[1] * d[3] + d[2] * d[2])
            };
            let largest = (0..=8).map(|i| size(from + (to - from) * (i as f64 + 0.5) / 9.0)).fold(0.0, f64::max);
            // At the end of the step the values are those of this step, not of the next one
            let inside = |t: f64| slope(t, t >= to);
            if largest > 0.0 {
                found.extend(changes(&inside, from, to, 1e-12 * largest)?);
            }
        }
        for &t in &stops[1..stops.len() - 1] {
            let (one, two) = (across(t, true), across(t, false));
            if (one - two).length() <= 1e-9 * one.length().max(two.length()) {
                found.push(t);
            }
        }
        found.sort_by(f64::total_cmp);
        found.dedup_by(|b, a| *b - *a <= 1e-9 * (high - low));
        let step = 1e-6 * (high - low);
        let mut result = Vec::new();
        for t in found {
            if t - low <= step || high - t <= step {
                continue;
            }
            let [before, here, behind] = [t - step, t, t + step].map(|t| across(t, false));
            let kind = if before.dot(behind) < 0.0 {
                Special::Turning
            } else {
                let (one, two) = (slope(t - step, false), slope(t + step, false));
                match (one > 0.0, two > 0.0) {
                    (true, false) => Special::Most,
                    (false, true) if here.length() > 1e-9 * behind.length().max(before.length()) => Special::Least,
                    _ => continue,
                }
            };
            let curvature = if kind == Special::Turning { 0.0 } else { here.length() };
            result.push(SpecialPlace { at: t, kind, point: self.curve.point(t), curvature });
        }
        if self.end < self.start {
            result.reverse();
        }
        Ok(result)
    }
}
