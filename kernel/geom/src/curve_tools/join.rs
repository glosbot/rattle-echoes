// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Several curves into one spline, and splines into Bezier pieces and back.

use super::bend::rising;
use crate::spline::basis::spans;
use crate::{Curve, Segment, Spline, SplineSurface};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// What rounding moves when a spline is cut into pieces and joined again, in millimetres.
const SAME: f64 = 1e-9;

/// The curves turned so that each begins where the one before it ends. The first one is turned so that its end lies nearer
/// to the second one, or with `other` against that.
fn in_a_row(curves: &[Spline], gap: f64, other: bool) -> Result<Vec<Spline>> {
    let ends = |curve: &Spline| {
        let (first, last) = curve.domain();
        [curve.point(first), curve.point(last)]
    };
    let mut result = vec![curves[0].clone()];
    for i in 1..curves.len() {
        let b = ends(&curves[i]);
        if i == 1 {
            let [start, end] = ends(&result[0]).map(|a| (a - b[0]).length().min((a - b[1]).length()));
            if (start < end) != other {
                result[0] = result[0].reversed();
            }
        }
        let a = ends(&result[i - 1])[1];
        let next = if (a - b[1]).length() < (a - b[0]).length() { curves[i].reversed() } else { curves[i].clone() };
        let far = (a - ends(&next)[0]).length();
        if far > gap {
            return Err(Error::refused(format!("the curves {} and {i} are {far:.3e} mm apart", i - 1)));
        }
        result.push(next);
    }
    Ok(result)
}

/// The direction in which a spline arrives at the knot t (`before`) or leaves it, also where it slows down to a stop there
/// or stays in one place for a while. `None` when it stands still up to its end.
fn heading(spline: &Spline, t: f64, before: bool) -> Option<Vec3> {
    let (first, last) = spline.domain();
    let size = spline.points.iter().map(|&p| (p - spline.points[0]).length()).fold(0.0, f64::max);
    let mut stops: Vec<f64> = spline.knots.iter().copied().filter(|&k| k >= first && k <= last).collect();
    stops.dedup();
    stops.retain(|&k| if before { k <= t } else { k >= t });
    if before {
        stops.reverse();
    }
    let curve = Curve::Spline(Arc::new(spline.clone()));
    for pair in stops.windows(2) {
        let step = (pair[1] - pair[0]).abs();
        let mut part = 1.0;
        for (k, d) in rising(&curve, pair[0], before, spline.degree).into_iter().enumerate().skip(1) {
            part *= step / k as f64;
            // The first derivative that is not 0 leads the way; backwards every second one changes its sign
            if d.length() * part > 1e-12 * size {
                return if before && k % 2 == 0 { (-d).unit() } else { d.unit() };
            }
        }
    }
    None
}

impl Spline {
    /// One spline along several curves, exactly. Each begins where the one before it ends, within `gap` millimetres; one
    /// that lies the other way round is turned. Where ends are apart both move to the middle.
    ///
    /// The parameter runs at the same speed on both sides of a joint, and where the curves pass smoothly into each other the
    /// joint has no more knots than it needs.
    pub fn joined(pieces: &[Segment], gap: f64) -> Result<Spline> {
        for piece in pieces {
            piece.checked()?;
        }
        if !(gap >= 0.0 && gap.is_finite()) {
            return Err(Error::refused("the largest gap between curves is not a length"));
        }
        let curves: Vec<Spline> = pieces.iter().map(Segment::to_spline).collect();
        for (piece, curve) in pieces.iter().zip(&curves) {
            curve.check().map_err(Error::refused)?;
            if piece.length() <= 1e-9 {
                return Err(Error::refused("a curve without a length cannot be joined"));
            }
        }
        if curves.is_empty() {
            return Err(Error::refused("there is no curve to join"));
        }
        // Two curves that meet at both ends leave open which way the first one runs; then the others decide
        let curves = in_a_row(&curves, gap, false).or_else(|error| in_a_row(&curves, gap, true).map_err(|_| error))?;
        let degree = curves.iter().map(|curve| curve.degree).max().unwrap_or(1);
        let curve = |i: usize| {
            let (first, last) = curves[i].domain();
            curves[i].piece(first, last).raised(degree)
        };
        let mut result = curve(0);
        let mut joints = Vec::new();
        for i in 1..curves.len() {
            let mut next = curve(i);
            let ((_, last), (first, end)) = (result.domain(), next.domain());
            let (before, after) = (result.derivatives(last)[1], next.derivatives(first)[1]);
            let rate = after.length() / before.length();
            let rate = if rate.is_finite() && rate > 1e-9 { rate } else { 1.0 };
            next = next.with_domain(last, last + (end - first) * rate)?;
            let count = result.points.len();
            let middle = (result.points[count - 1] + next.points[0]) * 0.5;
            (result.points[count - 1], next.points[0]) = (middle, middle);
            result = result.followed_by(&next);
            joints.push(last);
        }
        for t in joints {
            result = result.smoothed_at(t);
        }
        Ok(result)
    }

    /// Without the knots at t that can go and leave the curve where it is.
    fn smoothed_at(self, t: f64) -> Spline {
        let mut result = self;
        for _ in 1..=result.degree {
            match result.without_knot(t, 1, SAME) {
                Ok(simpler) => result = simpler,
                Err(_) => break,
            }
        }
        result
    }

    /// The pieces from knot to knot, each with nothing but its own degree + 1 points. They keep their parameters.
    pub fn beziers(&self) -> Result<Vec<Spline>> {
        self.check().map_err(Error::refused)?;
        let steps = spans(&self.knots, self.degree);
        Ok(steps.into_iter().map(|s| self.piece(self.knots[s], self.knots[s + 1])).collect())
    }

    /// One spline of pieces that follow each other with their parameters too: the way back from `beziers`. Every knot
    /// that the curve does not need, within 1e-9 mm, goes away.
    pub fn from_beziers(pieces: &[Spline]) -> Result<Spline> {
        let Some(first) = pieces.first() else {
            return Err(Error::refused("there is no curve to join"));
        };
        let degree = pieces.iter().map(|piece| piece.degree).max().unwrap_or(1);
        for piece in pieces {
            piece.check().map_err(Error::refused)?;
        }
        let clean = |piece: &Spline| {
            let (first, last) = piece.domain();
            piece.piece(first, last).raised(degree)
        };
        let mut result = clean(first);
        let mut joints = Vec::new();
        for next in &pieces[1..] {
            let (end, begin) = (result.domain().1, next.domain().0);
            if (end - begin).abs() > 1e-12 * (1.0 + end.abs()) {
                return Err(Error::refused("the parameters of a piece do not go on where the one before it ends"));
            }
            let mut next = clean(next);
            next.knots.iter_mut().filter(|knot| **knot == begin).for_each(|knot| *knot = end);
            if (result.points[result.points.len() - 1] - next.points[0]).length() > 1e-6 {
                return Err(Error::refused("a piece does not begin where the one before it ends"));
            }
            result = result.followed_by(&next);
            joints.push(end);
        }
        for t in joints {
            result = result.smoothed_at(t);
        }
        Ok(result)
    }

    /// The smooth pieces of the curve: cut at every knot where its direction turns by more than `angle` radians.
    pub fn smooth_pieces(&self, angle: f64) -> Result<Vec<Spline>> {
        self.check().map_err(Error::refused)?;
        if !(angle >= 0.0) {
            return Err(Error::refused(format!("an angle of {angle} between smooth pieces is not 0 or more")));
        }
        let (first, last) = self.domain();
        let mut stops = vec![first];
        // A step in which the curve stays in one place is no piece of its own
        let size = self.points.iter().map(|&p| (p - self.points[0]).length()).fold(0.0, f64::max);
        let stands = |from: f64, to: f64| {
            let points = self.piece(from, to).points;
            points.iter().all(|&p| (p - points[0]).length() <= 1e-12 * size)
        };
        for t in crate::spline::basis::smooth_parts(&self.knots, self.degree) {
            if t > first
                && t < last
                && let (Some(before), Some(after)) = (heading(self, t, true), heading(self, t, false))
                && before.cross(after).length().atan2(before.dot(after)) > angle
                && !stands(stops[stops.len() - 1], t)
            {
                stops.push(t);
            }
        }
        stops.push(last);
        Ok(stops.windows(2).map(|pair| self.piece(pair[0], pair[1])).collect())
    }
}

impl SplineSurface {
    /// The patches between the knots, each with nothing but the points of its own degrees: one row for each step along u,
    /// and in it one patch for each step along v. They keep their parameters.
    pub fn beziers(&self) -> Result<Vec<Vec<SplineSurface>>> {
        self.check().map_err(Error::refused)?;
        let ends = |knots: &[f64], degree: usize| -> Vec<(f64, f64)> {
            spans(knots, degree).into_iter().map(|s| (knots[s], knots[s + 1])).collect()
        };
        let (along_u, along_v) = (ends(&self.knots_u, self.degree_u), ends(&self.knots_v, self.degree_v));
        Ok(along_u.iter().map(|&u| along_v.iter().map(|&v| self.piece(u, v)).collect()).collect())
    }

    /// One surface of patches that lie beside each other, in the order of `beziers`. All have the same degrees, and
    /// neighbours the same parameters and points along their border. Every knot that the surface does not need, within
    /// 1e-9 mm, goes away.
    pub fn from_beziers(patches: &[Vec<SplineSurface>]) -> Result<SplineSurface> {
        let Some(first) = patches.first().and_then(|row| row.first()) else {
            return Err(Error::refused("there is no surface to join"));
        };
        let (p, q) = (first.degree_u, first.degree_v);
        let columns = patches[0].len();
        let (rows, across) = (patches.len() * p + 1, columns * q + 1);
        let mut net: Vec<Option<(num::Vec3, f64)>> = vec![None; rows * across];
        let (mut knots_u, mut knots_v) = (vec![first.domain_u().0; p + 1], vec![first.domain_v().0; q + 1]);
        for (i, row) in patches.iter().enumerate() {
            if row.len() != columns {
                return Err(Error::refused("the rows of patches have different lengths"));
            }
            for (j, patch) in row.iter().enumerate() {
                patch.check().map_err(Error::refused)?;
                let fits = (patch.degree_u, patch.degree_v, patch.points.len()) == (p, q, (p + 1) * (q + 1));
                if !fits || patch.domain_u().0 != knots_u[knots_u.len() - 1] && i + 1 == knots_u.len() {
                    return Err(Error::refused("the patches have different degrees, or knots inside"));
                }
                if j == 0 {
                    let times = if i + 1 == patches.len() { p + 1 } else { p };
                    knots_u.extend(vec![patch.domain_u().1; times]);
                }
                if i == 0 {
                    let times = if j + 1 == columns { q + 1 } else { q };
                    knots_v.extend(vec![patch.domain_v().1; times]);
                }
                let (u, v) =
                    ((knots_u[1 + i * p], knots_u[1 + i * p + p]), (knots_v[1 + j * q], knots_v[1 + j * q + q]));
                if patch.domain_u() != u || patch.domain_v() != v {
                    return Err(Error::refused("the parameters of a patch do not go on where its neighbour ends"));
                }
                // A patch has its weights only up to a factor, which a corner that is there already settles
                let weight = |k: usize| if patch.weights.is_empty() { 1.0 } else { patch.weights[k] };
                let place = |k: usize| (i * p + k / (q + 1)) * across + j * q + k % (q + 1);
                let known = net[place(0)].map_or(1.0, |(_, w)| w / weight(0));
                for k in 0..patch.points.len() {
                    let (point, w) = (patch.points[k], weight(k) * known);
                    match net[place(k)] {
                        Some((other, old)) if (other - point).length() > 1e-6 || (old - w).abs() > 1e-9 * old => {
                            return Err(Error::refused("two neighbouring patches do not have the same border"));
                        }
                        Some(_) => {}
                        None => net[place(k)] = Some((point, w)),
                    }
                }
            }
        }
        let net: Vec<_> = net.into_iter().flatten().collect();
        let weighted = net.iter().any(|(_, w)| *w != 1.0);
        let whole = SplineSurface {
            degree_u: p,
            degree_v: q,
            knots_u,
            knots_v,
            points: net.iter().map(|(point, _)| *point).collect(),
            weights: if weighted { net.iter().map(|(_, w)| *w).collect() } else { Vec::new() },
        };
        whole.without_knots(SAME)
    }
}
