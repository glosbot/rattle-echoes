// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Spline surfaces that go on beyond their borders.

use super::basis::{MAX_DEGREE, domain};
use super::net::{Rows, Weighted};
use crate::SplineSurface;

/// A border whose control points lie closer together than this, in millimetres, is one point.
const POINT: f64 = 1e-7;

impl SplineSurface {
    /// The same surface with a larger domain: `u` and `v` are the new first and last parameters, none of them inside the
    /// old domain. Inside it nothing changes, and the parameters keep their meaning.
    ///
    /// Beyond a border the surface goes on with the point, the first and the second derivative that it has there, so its
    /// normal and its curvature go through and only the way the curvature changes may jump. Up to the degree 2 that is
    /// the last piece itself, so an arc stays an arc. From the degree 3 on it is a parabola and not the last piece,
    /// because of a surface with many short pieces the last one alone says little about how it would go on.
    ///
    /// How far it holds: where the surface bends with the radius r, a parabola lies x⁴ / (8 r³) beside the arc after
    /// the way x: at a quarter of the radius by 0.0005 r.
    ///
    /// Refused: a direction in which the surface is closed, a border that is one point, and weights that would reach 0.
    pub fn longer(&self, u: (f64, f64), v: (f64, f64)) -> Result<SplineSurface, &'static str> {
        let one = self.longer_in_u(u.0, u.1)?.swapped();
        Ok(one.longer_in_u(v.0, v.1)?.swapped())
    }

    fn longer_in_u(&self, first: f64, last: f64) -> Result<SplineSurface, &'static str> {
        let (from, to) = self.domain_u();
        if (first, last) == (from, to) {
            return Ok(self.clone());
        }
        if self.is_closed_u() {
            return Err("a closed spline surface goes round and has no border");
        }
        let is_point = |u: f64| {
            let line = self.line_at_u(u).points;
            line.iter().all(|point| (*point - line[0]).length() < POINT)
        };
        if first < from && is_point(from) || last > to && is_point(to) {
            return Err("a spline surface does not go on beyond a border that is one point");
        }
        Ok(self.with_u(self.rows_u().longer(first, last)?))
    }
}

impl Rows {
    /// The same rows from `first` to `last`, see `SplineSurface::longer`.
    fn longer(&self, first: f64, last: f64) -> Result<Rows, &'static str> {
        let (from, to) = domain(&self.knots, self.degree);
        if !(first.is_finite() && last.is_finite() && first <= from && last >= to) {
            return Err("a spline can go on only outside its domain");
        }
        let mut rows = self.clone();
        if last > to {
            rows = rows.behind(last)?;
        }
        if first < from {
            // Turned round, the beginning is the end
            let end = domain(&rows.knots, rows.degree).1;
            let clamped = rows.piece(from, end);
            rows = clamped.clone();
            rows.reverse();
            rows = rows.behind(from + (end - first))?;
            rows.reverse();
            let p = rows.degree;
            rows.knots = vec![first; p + 1];
            rows.knots.extend(std::iter::repeat_n(from, p.saturating_sub(2)));
            rows.knots.extend_from_slice(&clamped.knots[p + 1..]);
        }
        Ok(rows)
    }

    /// Goes on behind the end up to the parameter `last`.
    fn behind(&self, last: f64) -> Result<Rows, &'static str> {
        let (from, to) = domain(&self.knots, self.degree);
        let old = self.piece(from, to);
        let (p, w) = (old.degree, old.width);
        let ends = old.at(to);
        let count = old.count();
        // The end becomes a knot across which two derivatives go through; what comes behind it is one step
        let kept = p.saturating_sub(2);
        let mut knots = old.knots[..count].to_vec();
        knots.extend(std::iter::repeat_n(to, kept));
        knots.extend(std::iter::repeat_n(last, p + 1));
        let span = old.spans().last().copied().ok_or("a spline without a step")?;
        let mut net = old.net[..count.saturating_sub(p) * w].to_vec();
        for i in count.saturating_sub(p)..knots.len() - p - 1 {
            let arguments = &knots[i + 1..i + p + 1];
            if arguments.contains(&last) {
                net.extend(parabola(&ends, to, arguments));
            } else {
                let mut all = [0.0; MAX_DEGREE + 1];
                all[..p].copy_from_slice(arguments);
                net.extend(old.polar(span, &all[..p]));
            }
        }
        if net.iter().any(|point| point.w <= 0.0 || !point.p.length().is_finite()) {
            return Err("a spline with weights that does not go on so far");
        }
        Ok(Rows { degree: p, knots, width: w, net })
    }
}

/// `Rows::polar` for the parabola with a given row and its first two derivatives at `to`.
fn parabola(ends: &[Vec<Weighted>; 3], to: f64, arguments: &[f64]) -> Vec<Weighted> {
    let count = arguments.len() as f64;
    let (mut sum, mut pairs) = (0.0, 0.0);
    for argument in arguments {
        pairs += sum * (argument - to);
        sum += argument - to;
    }
    // With all arguments equal to t these are t and t²
    let line = sum / count;
    let square = if arguments.len() > 1 { pairs / (count * (count - 1.0) / 2.0) } else { 0.0 };
    let [place, way, bend] = ends;
    (0..place.len()).map(|j| place[j].add(way[j], line).add(bend[j], square / 2.0)).collect()
}
