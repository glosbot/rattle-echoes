// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Fewer knots, a lower degree and fewer points, within a tolerance that holds over the whole curve or surface.
//!
//! Two splines with the same knots differ by a spline whose points are the differences of theirs, so the hull of these
//! bounds the distance everywhere, not only at places that were looked at. With weights the same is done with the points
//! times their weights.

use super::equations::{Shares, least_squares};
use crate::spline::basis::{domain, shares, span, spans};
use crate::spline::net::{Rows, Weighted, bounds};
use crate::{Spline, SplineSurface};
use num::{Error, Result, Vec3};

/// More points than this are not tried to come close to a curve.
const MOST: usize = 5000;

/// Points and weights measured from a middle, so that places far from the origin lose nothing.
fn moved(rows: &Rows, by: Vec3) -> Rows {
    let net = rows.net.iter().map(|q| Weighted { p: q.p + by * q.w, w: q.w }).collect();
    Rows { net, knots: rows.knots.clone(), ..*rows }
}

/// Where the points of the net lie: their middle, and how far they reach from it.
fn reach(rows: &Rows) -> (Vec3, f64) {
    let points: Vec<Vec3> = rows.net.iter().map(Weighted::point).collect();
    let (low, high) = bounds(&points);
    let middle = (low + high) * 0.5;
    (middle, points.iter().map(|&p| (p - middle).length()).fold(0.0, f64::max))
}

/// For each step of the common knots of two splines over the same parameters: where it begins and ends, and what no
/// point there lies farther from the one with the same parameter in the other spline. The degree of `b` is not higher.
fn gaps(a: &Rows, b: &Rows) -> Vec<(f64, f64, f64)> {
    let (mut a, mut b) = (a.clone(), b.clone());
    while b.degree < a.degree {
        b.raise();
    }
    let knots = a.knots.clone();
    a.add_knots(&b.knots);
    b.add_knots(&knots);
    let (p, w) = (a.degree, a.width);
    let step = |s: usize| {
        let (mut off, mut lean, mut far, mut least) = (0.0f64, 0.0f64, 0.0f64, f64::INFINITY);
        for i in (s - p) * w..(s + 1) * w {
            let (one, two) = (a.net[i], b.net[i]);
            off = off.max((one.p - two.p).length());
            lean = lean.max((one.w - two.w).abs());
            far = far.max(two.point().length());
            least = least.min(one.w);
            if two.w <= 0.0 {
                least = f64::NAN;
            }
        }
        // Written so that a weight that is not above 0 gives no small number
        let bound = (off + lean * far) / least;
        (a.knots[s], a.knots[s + 1], if bound.is_nan() { f64::INFINITY } else { bound })
    };
    a.spans().into_iter().map(step).collect()
}

fn gap(a: &Rows, b: &Rows) -> f64 {
    gaps(a, b).into_iter().map(|step| step.2).fold(0.0, f64::max)
}

/// What taking out one of the knots with the last index `k` changes: the numbers of the points, and the new points for
/// them, with the largest change of a point. `None` where the spline jumps, and at its ends.
///
/// Putting the knot back mixes neighbours: old i = share new i + (1 - share) new i - 1. That is one equation more than
/// there are new points, and what the old points miss of it is spread so that the squares are least.
fn without(rows: &Rows, k: usize) -> Option<(usize, Vec<Weighted>, f64)> {
    let (p, w, t) = (rows.degree, rows.width, rows.knots[k]);
    let times = (0..=k).rev().take_while(|&i| rows.knots[i] == t).count();
    if times > p || k < p + 1 || k >= rows.count() {
        return None;
    }
    // The old points `low..=high`, in the knots without this one
    let (low, high) = (k - p, k - times);
    let knot = |i: usize| rows.knots[if i >= k { i + 1 } else { i }];
    let part = |i: usize| (t - knot(i)) / (knot(i + p) - knot(i));
    let share: Vec<f64> = (low..=high).map(part).collect();
    // The one mixture of the equations in which all new points cancel
    let mut mixture = vec![1.0];
    for i in 1..share.len() {
        mixture.push(-share[i - 1] * mixture[i - 1] / (1.0 - share[i]));
    }
    let square: f64 = mixture.iter().map(|m| m * m).sum();
    let old = |i: usize, column: usize| rows.net[i * w + column];
    let last = share.len() - 1;
    let mut result = vec![Weighted::ZERO; last * w];
    let mut largest = 0.0f64;
    for column in 0..w {
        let mut missing = Weighted::ZERO;
        for (i, &m) in mixture.iter().enumerate() {
            missing = missing.add(old(low + i, column), m);
        }
        missing = missing.add(old(low - 1, column), -(1.0 - share[0]) * mixture[0]);
        missing = missing.add(old(high + 1, column), -share[last] * mixture[last]);
        let missing = Weighted::ZERO.add(missing, 1.0 / square);
        let fair = |i: usize| old(low + i, column).add(missing, -mixture[i]);
        let half = last.div_ceil(2);
        let mut before = old(low - 1, column);
        for i in 0..half {
            before = Weighted::ZERO.add(fair(i).add(before, share[i] - 1.0), 1.0 / share[i]);
            result[i * w + column] = before;
        }
        let mut behind = old(high + 1, column);
        for i in (half..last).rev() {
            behind = Weighted::ZERO.add(fair(i + 1).add(behind, -share[i + 1]), 1.0 / (1.0 - share[i + 1]));
            result[i * w + column] = behind;
        }
        let change = mixture.iter().map(|m| m.abs()).fold(0.0, f64::max);
        largest = largest.max((missing.p.length() + missing.w.abs()) * change);
    }
    Some((low, result, largest))
}

/// The spline without as many of its knots as `limit` allows, always the one whose loss moves the curve least. `limit` is
/// for points times their weights, and weights count like millimetres.
fn reduced(rows: &Rows, limit: f64) -> Rows {
    let mut rows = rows.clone();
    let (p, w) = (rows.degree, rows.width);
    let (first, last) = domain(&rows.knots, p);
    // For every point how far it may have moved already
    let mut spent = vec![0.0f64; rows.count()];
    let is_last = |knots: &[f64], k: usize| knots[k] > first && knots[k] < last && knots[k + 1] > knots[k];
    let cost = |rows: &Rows, spent: &[f64], k: usize| {
        if k + 1 >= rows.knots.len() || !is_last(&rows.knots, k) {
            return f64::INFINITY;
        }
        let Some((low, _, change)) = without(rows, k) else { return f64::INFINITY };
        let before = spent[low - 1..=(low + p).min(spent.len() - 1)].iter().fold(0.0f64, |most, &s| most.max(s));
        before + change
    };
    let mut costs: Vec<f64> = (0..rows.knots.len()).map(|k| cost(&rows, &spent, k)).collect();
    while let Some((k, _)) = costs.iter().enumerate().filter(|c| *c.1 <= limit).min_by(|a, b| a.1.total_cmp(b.1)) {
        let moved = costs[k];
        let Some((low, net, _)) = without(&rows, k) else { break };
        let old = net.len() / w + 1;
        rows.net.splice(low * w..(low + old) * w, net);
        rows.knots.remove(k);
        spent.remove(low);
        costs.remove(k);
        let end = (low + p).min(spent.len());
        spent[low - 1..end].iter_mut().for_each(|s| *s = s.max(moved));
        let near = k.saturating_sub(2 * p + 2)..(k + 2 * p + 2).min(costs.len());
        for i in near {
            costs[i] = cost(&rows, &spent, i);
        }
    }
    rows
}

/// The same within `tolerance` millimetres, proven by `gap`.
fn thinned(rows: &Rows, tolerance: f64) -> Rows {
    let (first, last) = domain(&rows.knots, rows.degree);
    let (middle, far) = reach(rows);
    let rows = moved(&rows.piece(first, last), -middle);
    let (mut least, mut even) = (f64::INFINITY, true);
    for q in &rows.net {
        least = least.min(q.w);
        even = even && q.w == rows.net[0].w;
    }
    let mut limit = tolerance * least / if even { 1.0 } else { 1.0 + far };
    // The estimate is on the safe side for each single point; the bound decides
    for _ in 0..12 {
        let result = reduced(&rows, limit);
        if result.net.iter().all(|q| q.w > 0.0) && gap(&rows, &result) <= tolerance {
            return moved(&result, middle);
        }
        limit *= 0.5;
    }
    moved(&rows, middle)
}

/// The spline of a lower degree within `tolerance`. It has the old ends, is as smooth as the old one where that is
/// possible, and gets new knots where it lies too far away.
fn lowered(rows: &Rows, degree: usize, tolerance: f64) -> Result<Rows> {
    let (first, last) = domain(&rows.knots, rows.degree);
    let (middle, _) = reach(rows);
    let rows = moved(&rows.piece(first, last), -middle);
    let lost = rows.degree - degree;
    let mut inner: Vec<(f64, usize)> = Vec::new();
    for &t in rows.knots.iter().filter(|&&t| t > first && t < last) {
        match inner.last_mut() {
            Some((other, times)) if *other == t => *times += 1,
            _ => inner.push((t, 1)),
        }
    }
    if inner.iter().any(|&(_, times)| times > rows.degree) {
        return Err(Error::refused("the spline jumps at a knot"));
    }
    inner.iter_mut().for_each(|(_, times)| *times = times.saturating_sub(lost).max(1));
    for _ in 0..40 {
        let mut knots = vec![first; degree + 1];
        inner.iter().for_each(|&(t, times)| knots.extend(vec![t; times]));
        knots.extend(vec![last; degree + 1]);
        let count = knots.len() - degree - 1;
        if count > MOST {
            break;
        }
        // Through the old curve at the mean of the knots that each point has
        let mut equations: Vec<Shares> = Vec::with_capacity(count);
        let mut right = Vec::with_capacity(count * rows.width);
        for i in 0..count {
            let t = (knots[i + 1..=i + degree].iter().sum::<f64>() / degree as f64).clamp(first, last);
            let s = span(&knots, degree, t);
            let share = shares::<1>(&knots, degree, s, t)[0];
            equations.push((0..=degree).map(|j| (s - degree + j, share[j])).filter(|share| share.1 != 0.0).collect());
            let [row, ..] = rows.at(t);
            right.extend(row);
        }
        let net = least_squares(count, &equations, &right, rows.width)
            .ok_or_else(|| Error::broken("the equations of a spline of a lower degree"))?;
        let result = Rows { degree, knots, width: rows.width, net };
        let steps = gaps(&rows, &result);
        if steps.iter().all(|step| step.2 <= tolerance) {
            return Ok(moved(&result, middle));
        }
        let mut cuts: Vec<(f64, usize)> = Vec::new();
        for s in spans(&result.knots, degree) {
            let (from, to) = (result.knots[s], result.knots[s + 1]);
            let far = steps.iter().any(|step| step.0 < to && step.1 > from && step.2 > tolerance);
            if far {
                cuts.push(((from + to) * 0.5, 1));
            }
        }
        inner.extend(cuts);
        inner.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    Err(Error::refused(format!("no spline of degree {degree} with {MOST} points stays that close")))
}

fn is_tolerance(tolerance: f64) -> Result<()> {
    if tolerance > 0.0 && tolerance.is_finite() {
        return Ok(());
    }
    Err(Error::refused("a tolerance has to be above 0"))
}

fn is_lower(degree: usize, old: usize) -> Result<()> {
    if degree == 0 || degree > old {
        return Err(Error::refused(format!("the degree {degree} is not between 1 and {old}")));
    }
    Ok(())
}

/// With even weights a spline has none.
fn is_weighted(net: &[Weighted]) -> bool {
    net.iter().any(|q| q.w != net[0].w)
}

impl Spline {
    /// The curve without the knots that it can lose, lying within `tolerance` millimetres of the old one, everywhere and at
    /// the same parameter. The degree and both ends stay. A knot that others need stays without an error.
    pub fn without_knots(&self, tolerance: f64) -> Result<Spline> {
        self.check().map_err(Error::refused)?;
        is_tolerance(tolerance)?;
        Ok(self.of_rows(thinned(&self.rows(), tolerance)))
    }

    /// The curve with the knot t taken out up to `times` times, or an error when it then moves by more than `tolerance`.
    pub fn without_knot(&self, t: f64, times: usize, tolerance: f64) -> Result<Spline> {
        self.check().map_err(Error::refused)?;
        is_tolerance(tolerance)?;
        let (first, last) = self.domain();
        let old = self.rows().piece(first, last);
        let mut rows = old.clone();
        for _ in 0..times {
            let k = rows.knots.iter().rposition(|&k| k == t).filter(|_| t > first && t < last);
            let k = k.ok_or_else(|| Error::refused(format!("{t} is not that often an inner knot of the spline")))?;
            let (low, net, _) = without(&rows, k).ok_or_else(|| Error::refused("the spline jumps at this knot"))?;
            let old = net.len() + 1;
            rows.net.splice(low..low + old, net);
            rows.knots.remove(k);
        }
        let middle = reach(&old).0;
        let far = gap(&moved(&old, -middle), &moved(&rows, -middle));
        if far <= tolerance {
            return Ok(self.of_rows(rows));
        }
        Err(Error::refused(format!("without this knot the curve may move by {far:.3e} mm")))
    }

    /// The curve with a lower degree, within `tolerance` millimetres of the old one, everywhere and at the same parameter.
    /// Where the lower degree is not enough it gets more knots. An error when it still does not come close enough.
    pub fn lowered(&self, degree: usize, tolerance: f64) -> Result<Spline> {
        self.check().map_err(Error::refused)?;
        is_tolerance(tolerance)?;
        is_lower(degree, self.degree)?;
        Ok(self.of_rows(lowered(&self.rows(), degree, tolerance)?))
    }

    /// The curve with as few points as are found within `tolerance` millimetres of the old one: with its own degree or as a
    /// cubic. The ends stay.
    pub fn simpler(&self, tolerance: f64) -> Result<Spline> {
        let mut best = self.without_knots(tolerance)?;
        if self.degree > 3 {
            // One half for the new degree, one for the knots
            let cubic = lowered(&self.rows(), 3, tolerance * 0.5).map(|rows| thinned(&rows, tolerance * 0.5));
            if let Ok(cubic) = cubic
                && cubic.net.len() < best.points.len()
            {
                best = self.of_rows(cubic);
            }
        }
        Ok(best)
    }

    /// No point of the other curve lies farther from the one with the same parameter here, in millimetres. Refused are
    /// curves over different parameters.
    pub fn most_apart(&self, other: &Spline) -> Result<f64> {
        for curve in [self, other] {
            curve.check().map_err(Error::refused)?;
        }
        let ((first, last), degree) = (self.domain(), self.degree.max(other.degree));
        if other.domain() != (first, last) {
            return Err(Error::refused("the two splines run over different parameters"));
        }
        let middle = reach(&self.rows()).0;
        let rows = |curve: &Spline| moved(&curve.raised(degree).rows().piece(first, last), -middle);
        Ok(gap(&rows(self), &rows(other)))
    }

    pub(super) fn of_rows(&self, rows: Rows) -> Spline {
        // Where there were none, rounding makes some that are nearly 1
        let weighted = self.weights.iter().any(|&w| w != self.weights[0]) && is_weighted(&rows.net);
        let one = rows.net[0].w;
        let points = rows.net.iter().map(Weighted::point).collect();
        let weights = if weighted { rows.net.iter().map(|q| q.w / one).collect() } else { Vec::new() };
        Spline { degree: rows.degree, knots: rows.knots, points, weights }
    }
}

impl SplineSurface {
    fn change(&self, work: &dyn Fn(&Rows, bool) -> Result<Rows>) -> Result<SplineSurface> {
        self.check().map_err(Error::refused)?;
        let net: Vec<Weighted> = crate::spline::net::join(&self.points, &self.weights);
        let rows =
            Rows { degree: self.degree_u, knots: self.knots_u.clone(), width: self.points.len() / self.count_u(), net };
        let along_u = work(&rows, true)?;
        let net = Rows::turned(&along_u.net, along_u.width);
        let rows = Rows { degree: self.degree_v, knots: self.knots_v.clone(), width: along_u.count(), net };
        let along_v = work(&rows, false)?;
        let net = Rows::turned(&along_v.net, along_v.width);
        let was = self.weights.iter().any(|&w| w != self.weights[0]);
        let weights = if was && is_weighted(&net) { net.iter().map(|q| q.w / net[0].w).collect() } else { Vec::new() };
        Ok(SplineSurface {
            degree_u: along_u.degree,
            degree_v: along_v.degree,
            knots_u: along_u.knots,
            knots_v: along_v.knots,
            points: net.iter().map(Weighted::point).collect(),
            weights,
        })
    }

    /// The surface without the knots that it can lose along u and along v, within `tolerance` millimetres of the old one,
    /// everywhere and at the same parameters. The corners stay.
    pub fn without_knots(&self, tolerance: f64) -> Result<SplineSurface> {
        is_tolerance(tolerance)?;
        self.change(&|rows, _| Ok(thinned(rows, tolerance * 0.5)))
    }

    /// The surface with lower degrees along u and v, within `tolerance` millimetres of the old one, everywhere and at the
    /// same parameters. It gets more knots where it needs them; an error when it still does not come close enough.
    pub fn lowered(&self, degree_u: usize, degree_v: usize, tolerance: f64) -> Result<SplineSurface> {
        is_tolerance(tolerance)?;
        is_lower(degree_u, self.degree_u)?;
        is_lower(degree_v, self.degree_v)?;
        self.change(&|rows, along_u| lowered(rows, if along_u { degree_u } else { degree_v }, tolerance * 0.5))
    }

    /// The surface with as few points as are found within `tolerance` millimetres of the old one: with its own degrees or
    /// with degrees of at most 3.
    pub fn simpler(&self, tolerance: f64) -> Result<SplineSurface> {
        let best = self.without_knots(tolerance)?;
        if self.degree_u.max(self.degree_v) > 3 {
            let cubic = self.lowered(self.degree_u.min(3), self.degree_v.min(3), tolerance * 0.5);
            if let Ok(cubic) = cubic.and_then(|cubic| cubic.without_knots(tolerance * 0.5))
                && cubic.points.len() < best.points.len()
            {
                return Ok(cubic);
            }
        }
        Ok(best)
    }
}
