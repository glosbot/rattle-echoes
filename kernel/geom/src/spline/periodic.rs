// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Splines that know that they go around: without a beginning, equally smooth everywhere.
//!
//! A closed curve or surface is given by one round of its knots and points, and both go on behind the last one with the
//! first one again. So a point can be moved and nothing breaks at the seam, which a closed `Spline` with its two ends does
//! not promise.

use super::basis::{MAX_DEGREE, domain, shares, span, spans};
use super::curve::check_points;
use super::net::{Rows, Weighted, join, part};
use crate::{Spline, SplineSurface};
use num::{Error, Result, Vec3};

/// A closed spline curve that has no seam.
///
/// Knots and points are those of one round. The knot behind the last one is the second one, a round later, and the point
/// behind the last one is the first one. Point `i` counts from the knot `i - degree` to the knot `i + 1`. So the first
/// step, from knot 0 to knot 1, has to do with the last `degree` points and the first one.
#[derive(Clone, Debug, PartialEq)]
pub struct Periodic {
    /// 1 for straight pieces, at most 25.
    pub degree: usize,
    /// One more than there are points, never falling. The first and the last one are the same place of the curve, and the
    /// length of a round lies between them. A knot in this place that counts several times stands several times at the
    /// end; no knot counts more often than the degree.
    pub knots: Vec<f64>,
    /// The points that pull the curve, in millimetres; two or more.
    pub points: Vec<Vec3>,
    /// One per point, above 0. None when all are 1.
    pub weights: Option<Vec<f64>>,
}

/// A spline surface that goes around in one direction or in both, without a seam there.
#[derive(Clone, Debug, PartialEq)]
pub struct PeriodicSurface {
    /// The degree along u.
    pub degree_u: usize,
    /// The degree along v.
    pub degree_v: usize,
    /// Whether it goes around in u. Then `knots_u` are those of one round, as in [`Periodic`]; otherwise as in
    /// [`SplineSurface`].
    pub closed_u: bool,
    /// Whether it goes around in v.
    pub closed_v: bool,
    /// The knots along u.
    pub knots_u: Vec<f64>,
    /// The knots along v.
    pub knots_v: Vec<f64>,
    /// First all points with the first u, then all with the second. In a direction that goes around no point is
    /// repeated.
    pub points: Vec<Vec3>,
    /// One per point, above 0. None when all are 1.
    pub weights: Option<Vec<f64>>,
}

/// Where the ends meet with an angle above this, in radians (0.1 degrees), there is a kink, however short the way is on
/// which one sees it.
const KINK: f64 = 1.75e-3;
/// Weights that differ by less, as a part of themselves, are equal.
const EVEN: f64 = 1e-12;

/// One round of knots, and what follows on both sides.
struct Round<'a> {
    knots: &'a [f64],
}

impl Round<'_> {
    fn count(&self) -> usize {
        self.knots.len() - 1
    }

    fn ends(&self) -> (f64, f64) {
        (self.knots[0], self.knots[self.count()])
    }

    /// A parameter so many rounds later. The first and the last knot go into each other without rounding.
    fn later(&self, t: f64, rounds: isize) -> f64 {
        let (first, last) = self.ends();
        let (t, rounds) = if t == last { (first, rounds + 1) } else { (t, rounds) };
        match rounds {
            0 => t,
            1 if t == first => last,
            _ => t + (last - first) * rounds as f64,
        }
    }

    /// The knot of any number, below 0 those of the round before.
    fn knot(&self, i: isize) -> f64 {
        let count = self.count() as isize;
        self.later(self.knots[i.rem_euclid(count) as usize], i.div_euclid(count))
    }

    /// The parameter within the round: from the first knot up to, but without, the last one.
    fn within(&self, t: f64) -> f64 {
        let (first, last) = self.ends();
        if (first..last).contains(&t) {
            return t;
        }
        let t = first + (t - first).rem_euclid(last - first);
        if t < last { t } else { first }
    }

    fn check(&self, degree: usize, points: usize) -> Result<()> {
        let wrong = |text: &str| Err(Error::refused(text));
        if degree == 0 || degree > MAX_DEGREE {
            return wrong("the degree is not between 1 and 25");
        }
        if points < 2 {
            return wrong("a closed spline needs two points");
        }
        if self.knots.len() != points + 1 {
            return wrong("a closed spline has one knot more than points in a round");
        }
        if self.knots.iter().any(|knot| !knot.is_finite()) || self.knots.windows(2).any(|pair| pair[1] < pair[0]) {
            return wrong("the knots do not rise");
        }
        let (first, last) = self.ends();
        let count = self.count() as isize;
        if first >= last || (0..count).any(|i| self.knot(i) >= self.knot(i + degree as isize)) {
            return wrong("a knot is there more often than the degree");
        }
        Ok(())
    }

    /// The whole round with `rounds` - 1 more behind it, and the points repeated as often as they count there. The
    /// domain begins with the first knot.
    fn rows(&self, degree: usize, net: &[Weighted], rounds: usize) -> Rows {
        let (p, count) = (degree as isize, self.count());
        let width = net.len() / count;
        let long = count * rounds;
        let knots = (-p..=long as isize + p).map(|i| self.knot(i)).collect();
        let net = (0..long + degree).flat_map(|i| net[i % count * width..][..width].iter().copied()).collect();
        Rows { degree, knots, width, net }
    }

    /// The same with an end: from the first knot to the last one.
    fn opened(&self, degree: usize, net: &[Weighted]) -> Rows {
        let (first, last) = self.ends();
        let mut rows = self.rows(degree, net, 1).piece(first, last);
        let (width, count) = (rows.width, rows.net.len());
        let start = rows.net[..width].to_vec();
        rows.net[count - width..].copy_from_slice(&start);
        rows
    }
}

/// The points of one round for the knots of `round`, from rows with an end that run over the same round. Each comes from
/// one step alone: from the polynomial there with a separate argument for each degree (L. Ramshaw, 1987, "blossoming").
/// The step in the middle of its range loses the fewest digits.
fn points_around(rows: &Rows, round: &Round) -> Vec<Weighted> {
    let (p, count) = (rows.degree as isize, round.count() as isize);
    let (first, last) = round.ends();
    let steps = spans(&rows.knots, rows.degree);
    let mut net = Vec::with_capacity(count as usize * rows.width);
    for i in 0..count {
        let (low, high) = (round.knot(i - p), round.knot(i + 1));
        let middle = (low + high) * 0.5;
        let near = ((middle - first) / (last - first)).floor() as isize;
        let mut best = (f64::INFINITY, steps[0], 0);
        for rounds in near - 1..=near + 1 {
            for &step in &steps {
                let (from, to) = (round.later(rows.knots[step], rounds), round.later(rows.knots[step + 1], rounds));
                let off = ((from + to) * 0.5 - middle).abs();
                if from >= low && to <= high && off < best.0 {
                    best = (off, step, rounds);
                }
            }
        }
        let (_, step, rounds) = best;
        let arguments: Vec<f64> = (i - p + 1..=i).map(|k| round.later(round.knot(k), -rounds)).collect();
        net.extend(rows.polar(step, &arguments));
    }
    net
}

/// How far two nets over the same knots can lie apart, in millimetres: no point of one is farther from the point of the
/// other with the same parameter.
fn apart(one: &[Weighted], two: &[Weighted]) -> f64 {
    let middle = one[0].point();
    let far = one.iter().map(|q| (q.point() - middle).length()).fold(0.0, f64::max);
    let least = two.iter().map(|q| q.w).fold(f64::INFINITY, f64::min);
    let gap = |(a, b): (&Weighted, &Weighted)| {
        ((a.p - middle * a.w) - (b.p - middle * b.w)).length() + far * (a.w - b.w).abs()
    };
    let most = one.iter().zip(two).map(gap).fold(0.0, f64::max) / least;
    if least > 0.0 && most.is_finite() { most } else { f64::INFINITY }
}

/// Whether what the rows make goes on without a kink from its last to its first parameter. `mixes` are the shares of the
/// columns in the lines that are looked at.
fn is_smooth(rows: &Rows, mixes: &[Vec<f64>], limit: f64) -> bool {
    let (first, last) = domain(&rows.knots, rows.degree);
    let steps = spans(&rows.knots, rows.degree);
    let long = |step: usize| rows.knots[step + 1] - rows.knots[step];
    let ends = [(first, long(steps[0])), (last, long(steps[steps.len() - 1]))].map(|(t, step)| (rows.at(t), step));
    mixes.iter().all(|mix| {
        // The way to the next point of the net at both ends, as it would be in one step
        let [out, back] = [&ends[0], &ends[1]].map(|(derivatives, step)| {
            let sum = |order: usize| {
                mix.iter().zip(&derivatives[order]).fold(Weighted::ZERO, |sum, (share, q)| sum.add(*q, *share))
            };
            let (own, slope) = (sum(0), sum(1));
            (slope.p - own.point() * slope.w) / own.w * (step / rows.degree as f64)
        });
        let (a, b) = (out.length(), back.length());
        if a.max(b) <= 1e-12 * (1.0 + limit) || a.max(b) <= limit * 1e-3 {
            return true; // a pole of a surface: the whole line is one point
        }
        match (out.unit(), back.unit()) {
            (Some(one), Some(two)) => (one - two).length() <= KINK && (one - two).length() * a.min(b) <= limit,
            _ => false,
        }
    })
}

/// One round of what rows with two ends make, as smooth at the seam as the limit allows: the degree, the knots and the
/// points. None where the ends do not meet, or meet with a kink.
fn closed(rows: &Rows, mixes: &[Vec<f64>], limit: f64) -> Option<(usize, Vec<f64>, Vec<Weighted>)> {
    let (first, last) = domain(&rows.knots, rows.degree);
    let mut rows = rows.piece(first, last);
    let width = rows.width;
    // Where the weights at both ends differ by one factor, a straight line evens them out and moves no point
    let rate = rows.net[0].w / rows.net[rows.net.len() - width].w;
    if (rate - 1.0).abs() > EVEN {
        rows.raise_by(&|t| 1.0 + (rate - 1.0) * (t - first) / (last - first));
    }
    let (start, end) = (&rows.net[..width], &rows.net[rows.net.len() - width..]);
    let meet = |(a, b): (&Weighted, &Weighted)| {
        (a.point() - b.point()).length() <= limit && (a.w - b.w).abs() <= 1e-9 * a.w.max(b.w)
    };
    if rows.degree > MAX_DEGREE || !start.iter().zip(end).all(meet) || !is_smooth(&rows, mixes, limit) {
        return None;
    }
    for times in 1..=rows.degree {
        let mut knots = vec![first];
        knots.extend(rows.knots.iter().filter(|&&knot| first < knot && knot < last));
        knots.extend(vec![last; times]);
        let round = Round { knots: &knots };
        if round.check(rows.degree, round.count()).is_err() {
            continue;
        }
        let net = points_around(&rows, &round);
        if apart(&rows.net, &round.opened(rows.degree, &net).net) <= limit {
            return Some((rows.degree, knots, net));
        }
    }
    None
}

/// Points and weights as they are stored: without weights when all are the same.
fn stored(net: &[Weighted], weighted: bool) -> (Vec<Vec3>, Option<Vec<f64>>) {
    let one = net[0].w;
    let is_even = net.iter().all(|q| (q.w - one).abs() <= EVEN * one);
    let (points, weights) = part(net, weighted);
    (points, (weighted && !is_even).then(|| weights.into_iter().map(|w| w / one).collect()))
}

fn checked_points(points: &[Vec3], weights: Option<&Vec<f64>>) -> Result<()> {
    if weights.is_some_and(Vec::is_empty) {
        return Err(Error::refused("the number of weights does not fit the points"));
    }
    check_points(points, weights.map_or(&[], |weights| weights)).map_err(Error::refused)
}

fn weights_of(weights: &Option<Vec<f64>>) -> &[f64] {
    weights.as_deref().unwrap_or(&[])
}

impl Periodic {
    /// Says what is wrong with numbers that come from outside. Everything else here checks them itself, or says that it
    /// panics.
    pub fn check(&self) -> Result<()> {
        Round { knots: &self.knots }.check(self.degree, self.points.len())?;
        checked_points(&self.points, self.weights.as_ref())
    }

    fn round(&self) -> Round<'_> {
        Round { knots: &self.knots }
    }

    fn net(&self) -> Vec<Weighted> {
        join(&self.points, weights_of(&self.weights))
    }

    /// How far the parameter goes in one round.
    pub fn period(&self) -> f64 {
        let (first, last) = self.round().ends();
        last - first
    }

    /// The same curve as a `Spline`, over the same parameters. It begins and ends in one point, and only the numbers say
    /// how smooth it is there. Panics for a curve that does not pass `check`.
    pub fn opened(&self) -> Spline {
        let rows = self.round().opened(self.degree, &self.net());
        let (points, weights) = part(&rows.net, self.weights.is_some());
        Spline { degree: rows.degree, knots: rows.knots, points, weights }
    }

    /// The point with the first and the second derivative at any parameter; a round later everything comes again. At a
    /// kink those of the piece behind it. Panics for a curve that does not pass `check`.
    pub fn derivatives(&self, t: f64) -> [Vec3; 3] {
        let rows = self.round().rows(self.degree, &self.net(), 1);
        let (points, weights) = part(&rows.net, self.weights.is_some());
        Spline { degree: rows.degree, knots: rows.knots, points, weights }.derivatives(self.round().within(t))
    }

    /// The point at any parameter. Panics for a curve that does not pass `check`.
    pub fn point(&self, t: f64) -> Vec3 {
        self.derivatives(t)[0]
    }

    /// How many derivatives agree at the seam because of the knots there: all below the degree where a knot counts once,
    /// 0 where the curve may have a kink.
    pub fn smoothness(&self) -> usize {
        let last = self.round().ends().1;
        self.degree.saturating_sub(self.knots.iter().filter(|&&knot| knot == last).count())
    }

    /// The same curve whose round begins at another place, with a knot there. The parameters stay: they run from t to a
    /// round later. Refused: numbers that do not pass `check`, a t that is no number.
    pub fn beginning_at(&self, t: f64) -> Result<Periodic> {
        self.check()?;
        if !t.is_finite() {
            return Err(Error::refused("the parameter where a closed curve begins is not a number"));
        }
        let round = self.round();
        let start = round.within(t);
        let (first, last) = round.ends();
        let end = round.later(start, 1);
        let rows = round.rows(self.degree, &self.net(), 2).piece(start, end);
        // The knots behind the new beginning, and those before it a round later
        let mut knots = vec![start];
        knots.extend(self.knots.iter().filter(|&&knot| start < knot && knot < last));
        if start > first {
            knots.extend(self.knots.iter().filter(|&&knot| knot == last));
            let before = self.knots.iter().filter(|&&knot| first < knot && knot < start);
            knots.extend(before.map(|&knot| round.later(knot, 1)));
        }
        let times = self.knots.iter().filter(|&&knot| knot == if start > first { start } else { last }).count();
        knots.extend(vec![end; times.max(1)]);
        let net = points_around(&rows, &Round { knots: &knots });
        let (points, weights) = stored(&net, self.weights.is_some());
        let away = t - start;
        Ok(Periodic {
            degree: self.degree,
            knots: knots.into_iter().map(|knot| knot + away).collect(),
            points,
            weights,
        })
    }

    /// The closed curve without a seam that a spline is. None when its ends do not go on smoothly: when they are farther
    /// apart than `limit` millimetres, or there is a kink.
    ///
    /// The new curve lies within `limit` of the old one at every parameter, and at the seam as many derivatives agree as
    /// this allows. Where the direction agrees but the speed does not, as in a circle of four rational pieces, the knot at
    /// the seam counts as often as the degree, and `smoothness` says 0. Where the weights at both ends differ, the
    /// degree becomes one higher. None also for numbers that do not pass `Spline::check` and for a limit below 0.
    pub fn closing(spline: &Spline, limit: f64) -> Option<Periodic> {
        if spline.check().is_err() || !(limit >= 0.0 && limit.is_finite()) {
            return None;
        }
        let (degree, knots, net) = closed(&spline.rows(), &[vec![1.0]], limit)?;
        let (points, weights) = stored(&net, !spline.weights.is_empty());
        Some(Periodic { degree, knots, points, weights })
    }
}

/// The shares of the columns in some lines across them: three in each step.
fn mixes(knots: &[f64], degree: usize, columns: usize) -> Vec<Vec<f64>> {
    let mut result = Vec::new();
    for step in spans(knots, degree) {
        for part in [0.0, 0.5, 1.0] {
            let t = knots[step] + (knots[step + 1] - knots[step]) * part;
            let [row] = shares::<1>(knots, degree, step, t);
            let mut mix = vec![0.0; columns];
            for (j, share) in row.iter().take(degree + 1).enumerate() {
                mix[(step - degree + j) % columns] += share;
            }
            result.push(mix);
        }
    }
    result
}

impl PeriodicSurface {
    /// Says what is wrong with numbers that come from outside.
    pub fn check(&self) -> Result<()> {
        let (across, along) = (self.count_u(), self.count_v());
        if across < 2 || along < 2 || self.points.len() != across * along {
            return Err(Error::refused("the number of points does not fit the knots"));
        }
        for (closed, degree, knots, count) in [
            (self.closed_u, self.degree_u, &self.knots_u, across),
            (self.closed_v, self.degree_v, &self.knots_v, along),
        ] {
            if closed {
                Round { knots }.check(degree, count)?;
            } else {
                super::curve::check_knots(degree, knots, count).map_err(Error::refused)?;
            }
        }
        checked_points(&self.points, self.weights.as_ref())
    }

    /// How many points lie along u, in one round where it goes around.
    pub fn count_u(&self) -> usize {
        self.knots_u.len().saturating_sub(if self.closed_u { 1 } else { self.degree_u + 1 })
    }

    /// How many points lie along v.
    pub fn count_v(&self) -> usize {
        self.knots_v.len().saturating_sub(if self.closed_v { 1 } else { self.degree_v + 1 })
    }

    /// The same surface as a `SplineSurface`, over the same parameters. Panics for a surface that does not pass `check`.
    pub fn opened(&self) -> SplineSurface {
        let mut net = join(&self.points, weights_of(&self.weights));
        let (mut knots_u, mut knots_v) = (self.knots_u.clone(), self.knots_v.clone());
        if self.closed_u {
            let rows = Round { knots: &self.knots_u }.opened(self.degree_u, &net);
            (knots_u, net) = (rows.knots, rows.net);
        }
        if self.closed_v {
            let turned = Rows::turned(&net, self.count_v());
            let rows = Round { knots: &self.knots_v }.opened(self.degree_v, &turned);
            (knots_v, net) = (rows.knots, Rows::turned(&rows.net, rows.width));
        }
        let (points, weights) = part(&net, self.weights.is_some());
        SplineSurface { degree_u: self.degree_u, degree_v: self.degree_v, knots_u, knots_v, points, weights }
    }

    /// The point at any u and v; in a direction that goes around everything comes again a round later. Panics for a
    /// surface that does not pass `check`.
    pub fn point(&self, u: f64, v: f64) -> Vec3 {
        let row = |closed: bool, degree: usize, knots: &[f64], columns: usize, t: f64| {
            let round = Round { knots };
            let p = degree as isize;
            let (all, t): (Vec<f64>, f64) = if closed {
                ((-p..=columns as isize + p).map(|i| round.knot(i)).collect(), round.within(t))
            } else {
                (knots.to_vec(), t)
            };
            let step = span(&all, degree, t);
            let [row] = shares::<1>(&all, degree, step, t);
            let shares: Vec<(usize, f64)> = (0..=degree).map(|j| ((step - degree + j) % columns, row[j])).collect();
            shares
        };
        let along = row(self.closed_v, self.degree_v, &self.knots_v, self.count_v(), v);
        let weights = weights_of(&self.weights);
        let mut sum = Weighted::ZERO;
        for (i, share) in row(self.closed_u, self.degree_u, &self.knots_u, self.count_u(), u) {
            for &(j, other) in &along {
                let at = i * self.count_v() + j;
                sum = sum.add(Weighted::new(self.points[at], weights.get(at).copied().unwrap_or(1.0)), share * other);
            }
        }
        sum.point()
    }

    /// The surface without a seam that a spline surface is, in u, in v or in both. None when it goes around smoothly in
    /// neither direction. All as in [`Periodic::closing`]; a line at the seam that is one point, such as a pole, has no
    /// kink.
    pub fn closing(surface: &SplineSurface, limit: f64) -> Option<PeriodicSurface> {
        if surface.check().is_err() || !(limit >= 0.0 && limit.is_finite()) {
            return None;
        }
        // Each direction may move the surface by half of the limit
        let near = limit * 0.5;
        let weighted = !surface.weights.is_empty();
        let rows = surface.rows_u();
        let across = mixes(&surface.knots_v, surface.degree_v, rows.width);
        let around = closed(&rows, &across, near);
        let closed_u = around.is_some();
        let (degree_u, knots_u, net) = around.unwrap_or((rows.degree, rows.knots, rows.net));
        let count_u = net.len() / rows.width;
        let along = if closed_u {
            let (round, p) = (Round { knots: &knots_u }, degree_u as isize);
            let all: Vec<f64> = (-p..=count_u as isize + p).map(|i| round.knot(i)).collect();
            mixes(&all, degree_u, count_u)
        } else {
            mixes(&knots_u, degree_u, count_u)
        };
        let turned = Rows::turned(&net, rows.width);
        let rows = Rows { degree: surface.degree_v, knots: surface.knots_v.clone(), width: count_u, net: turned };
        let around = closed(&rows, &along, near);
        let closed_v = around.is_some();
        if !closed_u && !closed_v {
            return None;
        }
        let (degree_v, knots_v, net) = around.unwrap_or((rows.degree, rows.knots, rows.net));
        let (points, weights) = stored(&Rows::turned(&net, count_u), weighted);
        Some(PeriodicSurface { degree_u, degree_v, closed_u, closed_v, knots_u, knots_v, points, weights })
    }
}
