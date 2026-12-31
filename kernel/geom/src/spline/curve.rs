// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a spline curve can do.

use super::basis::{
    MAX_DEGREE, domain, part_with, shares, smooth_parts, span, span_before, span_inside, spans, ways_off,
};
use super::net::{Piece, Rows, Weighted, bounds, grown, join, part};
use super::search;
use crate::Spline;
use num::{Matrix, Vec3};

impl Spline {
    /// Says what is wrong with numbers that come from outside. Everything else here expects a spline that passes.
    pub fn check(&self) -> Result<(), &'static str> {
        check_knots(self.degree, &self.knots, self.points.len())?;
        check_points(&self.points, &self.weights)
    }

    /// The first and the last parameter. Outside, the first and the last piece go on.
    pub fn domain(&self) -> (f64, f64) {
        domain(&self.knots, self.degree)
    }

    /// The point at the parameter t.
    pub fn point(&self, t: f64) -> Vec3 {
        self.derivatives(t)[0]
    }

    /// The point with the first and the second derivative there. At a kink those of the piece behind it.
    pub fn derivatives(&self, t: f64) -> [Vec3; 3] {
        self.derivatives_in(span(&self.knots, self.degree, t), t)
    }

    /// The same with the piece that begins at knot `span`.
    pub(crate) fn derivatives_in(&self, span: usize, t: f64) -> [Vec3; 3] {
        let rows: [_; 3] = shares(&self.knots, self.degree, span, t);
        let first = span - self.degree;
        let mut sums = [Vec3::ZERO; 3];
        let mut weights = [0.0; 3];
        for j in 0..=self.degree {
            let point = self.points[first + j];
            let weight = if self.weights.is_empty() { 1.0 } else { self.weights[first + j] };
            for k in 0..3 {
                sums[k] = sums[k] + point * (rows[k][j] * weight);
                weights[k] += rows[k][j] * weight;
            }
        }
        if self.weights.is_empty() {
            return sums;
        }
        let point = sums[0] / weights[0];
        let one = (sums[1] - point * weights[1]) / weights[0];
        let two = (sums[2] - one * (2.0 * weights[1]) - point * weights[2]) / weights[0];
        [point, one, two]
    }

    /// Begins and ends in the same point.
    pub fn is_closed(&self) -> bool {
        let (first, last) = self.domain();
        (self.point(first) - self.point(last)).length() <= 1e-7
    }

    /// The same curve with the knot t added `times` times. A t outside of the domain, or one that is no number, changes
    /// nothing.
    pub fn with_knot(&self, t: f64, times: usize) -> Spline {
        let (first, last) = self.domain();
        if !(t >= first && t <= last) {
            return self.clone();
        }
        let mut rows = self.rows();
        rows.insert(t, times);
        self.with(rows)
    }

    /// The piece between two parameters. It keeps their meaning. Panics unless `from` is below `to`.
    pub fn piece(&self, from: f64, to: f64) -> Spline {
        self.with(self.rows().piece(from, to))
    }

    /// The pieces before and behind t. Panics unless t lies between the ends.
    pub fn split(&self, t: f64) -> (Spline, Spline) {
        let (first, last) = self.domain();
        (self.piece(first, t), self.piece(t, last))
    }

    /// Walked the other way: the parameter t becomes first + last - t.
    pub fn reversed(&self) -> Spline {
        let mut rows = self.rows();
        rows.reverse();
        self.with(rows)
    }

    /// The same curve with a higher degree, at most 25.
    pub fn raised(&self, degree: usize) -> Spline {
        let mut rows = self.rows();
        while rows.degree < degree.min(MAX_DEGREE) {
            rows.raise();
        }
        self.with(rows)
    }

    /// Moved, turned, mirrored or scaled; the parameters stay.
    pub fn moved(&self, matrix: &Matrix) -> Spline {
        Spline { points: self.points.iter().map(|&p| matrix.point(p)).collect(), ..self.clone() }
    }

    /// The box around the curve: its smallest and its largest coordinates, at most 1e-9 mm too small.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut waiting = self.pieces();
        let corners: Vec<Vec3> =
            waiting.iter().flat_map(|piece| [piece.net[0].point(), piece.net[piece.net.len() - 1].point()]).collect();
        let (mut low, mut high) = bounds(&corners);
        while let Some(piece) = waiting.pop() {
            if search::sticks_out(&piece, low, high, 1e-9) {
                let halves = piece.halves_u();
                (low, high) = grown(low, high, halves[1].net[0].point());
                waiting.extend(halves);
            }
        }
        (low, high)
    }

    /// The length between two parameters, right to about 1e-10 of itself, or to the rounding of its points where that is
    /// more: a curve of 8 mm that is 2,000 km from the origin.
    pub fn length(&self, from: f64, to: f64) -> f64 {
        if !(from.is_finite() && to.is_finite()) {
            return f64::NAN;
        }
        if from > to {
            return self.length(to, from);
        }
        let mut places = vec![from];
        places.extend(self.knots.iter().filter(|&&k| from < k && k < to));
        places.push(to);
        let (mut sum, mut left) = (0.0, HALVES + 32 * places.len());
        for i in 1..places.len() {
            if places[i - 1] < places[i] {
                let whole = self.gauss(places[i - 1], places[i]);
                sum += self.finer_length([places[i - 1], places[i]], whole, 0, &mut left);
            }
        }
        sum
    }

    fn finer_length(&self, [from, to]: [f64; 2], whole: f64, depth: usize, left: &mut usize) -> f64 {
        let middle = (from + to) * 0.5;
        let (one, two) = (self.gauss(from, middle), self.gauss(middle, to));
        if depth > 30 || *left == 0 || (one + two - whole).abs() <= 1e-11 * (one + two) + 1e-15 {
            return one + two;
        }
        *left -= 1;
        self.finer_length([from, middle], one, depth + 1, left) + self.finer_length([middle, to], two, depth + 1, left)
    }

    fn gauss(&self, from: f64, to: f64) -> f64 {
        let s = span(&self.knots, self.degree, (from + to) * 0.5);
        let half = (to - from) * 0.5;
        let speed = |t: f64| self.derivatives_in(s, t)[1].length();
        GAUSS.iter().map(|&(x, w)| w * (speed(from + half - half * x) + speed(from + half + half * x))).sum::<f64>()
            * half
    }

    /// The parameter of the nearest point. For a point that is no finite one it is the first parameter.
    pub fn nearest(&self, p: Vec3) -> f64 {
        if !p.is_finite() {
            return self.domain().0;
        }
        let parts = smooth_parts(&self.knots, self.degree);
        let polish = |t: f64, _: f64| {
            let (t, distance) = self.walk(p, t, part_with(&parts, t, true));
            (t, 0.0, distance)
        };
        search::nearest(self.pieces().into_iter().map(search::Node::Piece).collect(), p, &polish, &|_| Vec::new()).0
    }

    /// The parameter of the nearest point between two parameters, `from` below `to`.
    pub fn nearest_between(&self, p: Vec3, from: f64, to: f64) -> f64 {
        if (from, to) == self.domain() { self.nearest(p) } else { self.piece(from, to).nearest(p) }
    }

    /// The parameters of all places that are nearer than their surroundings and at most `limit` away, the nearest first.
    /// A kink can be such a place, and an end: behind it the curve does not go on. Where a whole arc is equally near,
    /// several of its points come back.
    pub fn all_near(&self, p: Vec3, limit: f64) -> Vec<f64> {
        if !p.is_finite() {
            return Vec::new();
        }
        let parts = smooth_parts(&self.knots, self.degree);
        let closed = self.is_closed();
        let mut places = parts.clone();
        for piece in search::slopes(self.pieces(), p, limit) {
            let t = (piece.window[0] + piece.window[1]) * 0.5;
            places.push(self.walk(p, t, part_with(&parts, t, true)).0);
        }
        let mut found: Vec<(f64, f64, Vec3)> = Vec::new();
        for t in places {
            let point = self.point(t);
            let distance = (point - p).length();
            if distance <= limit && self.is_low(p, t, closed) {
                found.push((distance, t, point));
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut result: Vec<(f64, Vec3)> = Vec::new();
        for (_, t, point) in found {
            if result.iter().all(|(_, other)| (*other - point).length() > 1e-6) {
                result.push((t, point));
            }
        }
        result.into_iter().map(|(t, _)| t).collect()
    }

    /// Does every way from here lead away from p?
    fn is_low(&self, p: Vec3, t: f64, closed: bool) -> bool {
        ways_off(&self.knots, self.degree, t, closed).into_iter().all(|(t, span, sign)| {
            let [point, one, two] = self.derivatives_in(span, t);
            let slope = (point - p).dot(one) * sign;
            let nothing = 1e-9 * one.length() * (1.0 + (point - p).length());
            slope > nothing || (slope >= -nothing && one.dot(one) * (1.0 + 1e-9) + (point - p).dot(two) >= 0.0)
        })
    }

    /// The parameter of the place that is reached when one walks from t towards p as long as the distance shrinks.
    pub fn nearest_from(&self, p: Vec3, t: f64) -> f64 {
        let parts = smooth_parts(&self.knots, self.degree);
        let (first, last) = self.domain();
        let mut t = t.clamp(first, last);
        let mut part = part_with(&parts, t, true);
        for _ in 0..parts.len() {
            t = self.walk(p, t, part).0;
            // At a kink the way may go on behind it
            let next = part_with(&parts, t, t >= part.1);
            let span =
                if t >= part.1 { span(&self.knots, self.degree, t) } else { span_before(&self.knots, self.degree, t) };
            let [point, one, _] = self.derivatives_in(span, t);
            let downhill = (point - p).dot(one) * if t >= part.1 { -1.0 } else { 1.0 } > 0.0;
            if (t > part.0 && t < part.1) || next == part || !downhill {
                break;
            }
            part = next;
        }
        t
    }

    /// The same inside a part without a kink; with the distance there.
    fn walk(&self, p: Vec3, t: f64, (low, high): (f64, f64)) -> (f64, f64) {
        let at = |t: f64| self.derivatives_in(span_inside(&self.knots, self.degree, t, high), t);
        let mut t = t.clamp(low, high);
        let mut here = at(t);
        for _ in 0..60 {
            let away = here[0] - p;
            let square = here[1].dot(here[1]);
            let slope = away.dot(here[1]);
            if square == 0.0 || slope == 0.0 || (t <= low && slope > 0.0) || (t >= high && slope < 0.0) {
                break;
            }
            let bend = square + away.dot(here[2]);
            let mut step = -slope / if bend > 0.1 * square { bend } else { square };
            let mut moved = false;
            let mut size = step.abs() * square.sqrt();
            // Shorter steps are lost in the rounding of the points
            let least = 1e-15 * (p.length() + away.length());
            while size > least {
                let next = (t + step).clamp(low, high);
                let there = at(next);
                let (old, new) = (away.length(), (there[0] - p).length());
                // Closer than this, only the slope tells which of two places is lower
                let noise = 1e-12 * old + 1e-15 * (p.length() + old);
                let level = (there[0] - p).dot(there[1]).abs() * square.sqrt() < slope.abs() * there[1].length();
                if new < old - noise || (new <= old + noise && level) {
                    moved = next != t;
                    (t, here) = (next, there);
                    break;
                }
                step *= 0.5;
                size *= 0.5;
            }
            if !moved {
                break;
            }
        }
        (t, (here[0] - p).length())
    }

    /// Parameters, from first to last, whose points joined by straight lines stay within `distance` of the curve. They
    /// depend on the curve alone.
    pub fn facets(&self, distance: f64) -> Vec<f64> {
        let mut result = vec![self.domain().0];
        for s in spans(&self.knots, self.degree) {
            let (from, to) = (self.knots[s], self.knots[s + 1]);
            let samples = 2 * self.degree + 1;
            let mut bend: f64 = 0.0;
            for k in 0..samples {
                bend =
                    bend.max(self.derivatives_in(s, from + (to - from) * k as f64 / (samples - 1) as f64)[2].length());
            }
            result.extend(even_steps(from, to, ((to - from) * (bend * 1.1 / (8.0 * distance)).sqrt()).ceil()));
        }
        result
    }

    pub(crate) fn rows(&self) -> Rows {
        Rows { degree: self.degree, knots: self.knots.clone(), width: 1, net: join(&self.points, &self.weights) }
    }

    fn with(&self, rows: Rows) -> Spline {
        let (points, weights) = part(&rows.net, !self.weights.is_empty());
        Spline { degree: rows.degree, knots: rows.knots, points, weights }
    }

    /// The polynomial pieces from knot to knot.
    pub(crate) fn pieces(&self) -> Vec<Piece> {
        let rows = self.rows();
        let piece = |s: usize| Piece {
            net: rows.step(s),
            count_u: self.degree + 1,
            count_v: 1,
            window: [self.knots[s], self.knots[s + 1], 0.0, 0.0],
        };
        spans(&self.knots, self.degree).into_iter().map(piece).collect()
    }
}

/// The ends of `steps` equal steps, without the start.
pub(super) fn even_steps(from: f64, to: f64, steps: f64) -> Vec<f64> {
    let steps = steps.clamp(1.0, 1e6) as usize;
    (1..=steps).map(|i| if i == steps { to } else { from + (to - from) * i as f64 / steps as f64 }).collect()
}

pub(super) fn check_knots(degree: usize, knots: &[f64], points: usize) -> Result<(), &'static str> {
    if degree == 0 || degree > MAX_DEGREE {
        return Err("the degree is not between 1 and 25");
    }
    if points < degree + 1 {
        return Err("fewer points than the degree needs");
    }
    if knots.len() != points + degree + 1 {
        return Err("the number of knots does not fit the points");
    }
    if knots.iter().any(|k| !k.is_finite()) || (1..knots.len()).any(|i| knots[i] < knots[i - 1]) {
        return Err("the knots do not rise");
    }
    // A point whose knots are all the same would count nowhere
    if (0..points).any(|i| knots[i] >= knots[i + degree + 1]) || knots[degree] >= knots[points] {
        return Err("a knot is there too often");
    }
    Ok(())
}

pub(super) fn check_points(points: &[Vec3], weights: &[f64]) -> Result<(), &'static str> {
    if points.iter().any(|p| !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite())) {
        return Err("a point is not a number");
    }
    if !weights.is_empty() && weights.len() != points.len() {
        return Err("the number of weights does not fit the points");
    }
    if weights.iter().any(|w| !(*w > 0.0 && w.is_finite())) {
        return Err("a weight is not positive");
    }
    Ok(())
}

/// So many times the pieces of a curve are halved at most while its length is added up, and some more for each knot. No
/// curve needs that many. But where the points are so far from the origin that their rounding is seen in the length,
/// halving would not end.
pub(crate) const HALVES: usize = 10_000;

/// Places and weights of Gauss' rule with ten points, for the half from 0 to 1.
pub(crate) const GAUSS: [(f64, f64); 5] = [
    (0.148_874_338_981_631_2, 0.295_524_224_714_752_9),
    (0.433_395_394_129_247_2, 0.269_266_719_309_996_4),
    (0.679_409_568_299_024_4, 0.219_086_362_515_982_04),
    (0.865_063_366_688_984_5, 0.149_451_349_150_580_6),
    (0.973_906_528_517_171_7, 0.066_671_344_308_688_14),
];

/// A point of a weighted net as it counts: used where a net is mixed by hand.
pub(super) fn mix(net: &[Weighted], shares: &[f64]) -> Weighted {
    net.iter().zip(shares).fold(Weighted::ZERO, |sum, (q, &share)| sum.add(*q, share))
}
