// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Work on the points of a spline that leaves its shape as it is. A curve and both directions of a surface use the same
//! functions: what they move is a whole row of points at a time.

use super::basis::{MAX_DEGREE, domain, shares, span, spans};
use num::Vec3;

/// A point times its weight, and the weight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weighted {
    /// The point times the weight.
    pub p: Vec3,
    /// The weight, above 0.
    pub w: f64,
}

impl Weighted {
    /// Where a sum begins. It is no point: its weight is 0.
    pub const ZERO: Weighted = Weighted { p: Vec3::ZERO, w: 0.0 };

    /// A point with its weight.
    pub fn new(point: Vec3, weight: f64) -> Weighted {
        Weighted { p: point * weight, w: weight }
    }

    /// The point itself.
    pub fn point(&self) -> Vec3 {
        self.p / self.w
    }

    /// This and `factor` times the other one.
    pub fn add(self, other: Weighted, factor: f64) -> Weighted {
        Weighted { p: self.p + other.p * factor, w: self.w + other.w * factor }
    }

    /// The point at `part` of the way to `other`.
    pub fn towards(self, other: Weighted, part: f64) -> Weighted {
        Weighted { p: self.p * (1.0 - part) + other.p * part, w: self.w * (1.0 - part) + other.w * part }
    }
}

/// Points and weights as the shared types store them, the weights empty when all are 1.
pub fn join(points: &[Vec3], weights: &[f64]) -> Vec<Weighted> {
    (0..points.len()).map(|i| Weighted::new(points[i], if weights.is_empty() { 1.0 } else { weights[i] })).collect()
}

/// The way back from `join`: points and weights, the weights empty unless `weighted`.
pub fn part(net: &[Weighted], weighted: bool) -> (Vec<Vec3>, Vec<f64>) {
    if weighted {
        (net.iter().map(|q| q.point()).collect(), net.iter().map(|q| q.w).collect())
    } else {
        (net.iter().map(|q| q.p).collect(), Vec::new())
    }
}

/// Points in rows of `width`: a curve has the width 1. The knots belong to the way from row to row.
#[derive(Clone, Debug)]
pub struct Rows {
    pub degree: usize,
    pub knots: Vec<f64>,
    pub width: usize,
    pub net: Vec<Weighted>,
}

impl Rows {
    /// How many rows there are.
    pub fn count(&self) -> usize {
        self.net.len() / self.width
    }

    /// The same for the other direction of the net.
    pub fn turned(net: &[Weighted], width: usize) -> Vec<Weighted> {
        let count = net.len() / width;
        let mut result = Vec::with_capacity(net.len());
        for j in 0..width {
            for i in 0..count {
                result.push(net[i * width + j]);
            }
        }
        result
    }

    /// How often t is a knot.
    pub fn multiplicity(&self, t: f64) -> usize {
        self.knots.iter().filter(|&&k| k == t).count()
    }

    /// Adds the knot t `times` times, but never more often than the degree plus one.
    pub fn insert(&mut self, t: f64, times: usize) {
        for _ in 0..times {
            let already = self.multiplicity(t);
            if already > self.degree {
                return;
            }
            self.insert_once(t);
        }
    }

    fn insert_once(&mut self, t: f64) {
        let (p, w, count) = (self.degree, self.width, self.count());
        // The last knot that is not above t
        let mut k = self.knots.len() - 1;
        while k > 0 && self.knots[k] > t {
            k -= 1;
        }
        let mut net = Vec::with_capacity(self.net.len() + w);
        for i in 0..=count {
            // The new point i lies between the old points i - 1 and i
            let share = if i + p <= k {
                1.0
            } else if i > k || i >= count {
                0.0
            } else if self.knots[i + p] > self.knots[i] {
                ((t - self.knots[i]) / (self.knots[i + p] - self.knots[i])).clamp(0.0, 1.0)
            } else {
                0.0
            };
            for j in 0..w {
                net.push(if share == 1.0 {
                    self.net[i * w + j]
                } else if share == 0.0 {
                    self.net[(i - 1) * w + j]
                } else {
                    self.net[(i - 1) * w + j].towards(self.net[i * w + j], share)
                });
            }
        }
        self.net = net;
        self.knots.insert(k + 1, t);
    }

    /// What lies between a and b, both inside the domain. Its ends are its first and last point. A knot that only
    /// rounding keeps apart from an end becomes this end: left beside it, the two would fall together as soon as the
    /// parameters move or run the other way, and there would be more knots in one place than a spline may have. Panics
    /// unless a is below b.
    pub fn piece(&self, a: f64, b: f64) -> Rows {
        assert!(a < b, "a piece from {a} to {b}");
        let mut all = self.clone();
        let p = self.degree;
        let far = self.knots.iter().fold(0.0, |far: f64, knot| far.max(knot.abs()));
        let close = (1e-14 * far).min((b - a) / 4.0);
        for t in [a, b] {
            all.knots.iter_mut().filter(|knot| (**knot - t).abs() <= close).for_each(|knot| *knot = t);
            let missing = p.saturating_sub(all.multiplicity(t));
            all.insert(t, missing);
        }
        // Between the last knot a and the first knot b lie the inner knots
        let first = all.knots.iter().rposition(|&k| k <= a).unwrap_or(p);
        let last = all.knots.iter().position(|&k| k >= b).unwrap_or(all.knots.len() - 1);
        let mut knots = vec![a; p + 1];
        knots.extend_from_slice(&all.knots[first + 1..last]);
        knots.extend(std::iter::repeat_n(b, p + 1));
        let count = knots.len() - p - 1;
        let start = (first - p) * self.width;
        Rows { degree: p, knots, width: self.width, net: all.net[start..start + count * self.width].to_vec() }
    }

    /// Walked the other way: the parameter t becomes first + last - t.
    pub fn reverse(&mut self) {
        let (first, last) = domain(&self.knots, self.degree);
        self.knots = self
            .knots
            .iter()
            .rev()
            .map(|k| {
                if *k == first {
                    last
                } else if *k == last {
                    first
                } else {
                    first + last - k
                }
            })
            .collect();
        let w = self.width;
        let count = self.count();
        let mut net = Vec::with_capacity(self.net.len());
        for i in (0..count).rev() {
            net.extend_from_slice(&self.net[i * w..(i + 1) * w]);
        }
        self.net = net;
    }

    /// The same shape one degree higher, with every knot once more.
    pub fn raise(&mut self) {
        self.raise_by(&|_| 1.0);
    }

    /// The same shape one degree higher, with all points and weights times `line`, which has to be a straight line of the
    /// parameter that stays above 0. A factor that is common to a point and its weight does not move the point.
    pub fn raise_by(&mut self, line: &dyn Fn(f64) -> f64) {
        let (p, w) = (self.degree, self.width);
        let mut knots = Vec::with_capacity(self.knots.len() * 2);
        for (i, &k) in self.knots.iter().enumerate() {
            knots.push(k);
            if i + 1 == self.knots.len() || self.knots[i + 1] != k {
                knots.push(k);
            }
        }
        // Outside of the domain a knot that is raised too often would add points that nothing uses
        let (first, last) = domain(&self.knots, p);
        let start = knots.iter().rposition(|&k| k <= first).unwrap_or(0) - (p + 1);
        let end = knots.iter().position(|&k| k >= last).unwrap_or(0) + p + 1;
        let knots = knots[start..=end].to_vec();
        let count = knots.len() - p - 2;
        let mut net = Vec::with_capacity(count * w);
        let steps = self.spans();
        for i in 0..count {
            // Every step that point i reaches gives the same answer; the one in the middle loses the fewest digits
            let middle = (knots[i].max(first) + knots[i + p + 2].min(last)) * 0.5;
            let mut s = steps[0];
            let mut least = f64::INFINITY;
            for &step in &steps {
                let (from, to) = (self.knots[step], self.knots[step + 1]);
                let off = ((from + to) * 0.5 - middle).abs();
                if from >= knots[i] && to <= knots[i + p + 2] && off < least {
                    (s, least) = (step, off);
                }
            }
            let arguments = &knots[i + 1..i + p + 2];
            let mut sum = vec![Weighted::ZERO; w];
            for left_out in 0..=p {
                let mut chosen = [0.0; MAX_DEGREE + 1];
                let mut n = 0;
                for (j, &a) in arguments.iter().enumerate() {
                    if j != left_out {
                        chosen[n] = a;
                        n += 1;
                    }
                }
                for (j, q) in self.polar(s, &chosen[..p]).into_iter().enumerate() {
                    sum[j] = sum[j].add(q, line(arguments[left_out]) / (p + 1) as f64);
                }
            }
            net.extend(sum);
        }
        self.degree = p + 1;
        self.knots = knots;
        self.net = net;
    }

    /// The polynomial of one step with a separate argument for each degree. With equal arguments it is the point itself.
    pub fn polar(&self, span: usize, arguments: &[f64]) -> Vec<Weighted> {
        let (p, w) = (self.degree, self.width);
        let mut row = self.net[(span - p) * w..(span + 1) * w].to_vec();
        for (level, &t) in arguments.iter().enumerate() {
            for i in 0..p - level {
                let (from, to) = (self.knots[span - p + 1 + level + i], self.knots[span + 1 + i]);
                let share = (t - from) / (to - from);
                for j in 0..w {
                    row[i * w + j] = row[i * w + j].towards(row[(i + 1) * w + j], share);
                }
            }
        }
        row.truncate(w);
        row
    }

    /// The points of one step alone, so that they are the corners of a hull around it.
    pub fn step(&self, span: usize) -> Vec<Weighted> {
        let p = self.degree;
        let (a, b) = (self.knots[span], self.knots[span + 1]);
        let mut result = Vec::with_capacity((p + 1) * self.width);
        for i in 0..=p {
            let mut arguments = [a; MAX_DEGREE + 1];
            for argument in arguments.iter_mut().take(i) {
                *argument = b;
            }
            result.extend(self.polar(span, &arguments[..p]));
        }
        result
    }

    /// Adds the missing knots of `others`, so that all splines with these knots have the same number of points.
    pub fn add_knots(&mut self, others: &[f64]) {
        let mut i = 0;
        while i < others.len() {
            let t = others[i];
            let wanted = others[i..].iter().take_while(|&&k| k == t).count();
            let missing = wanted.saturating_sub(self.multiplicity(t));
            self.insert(t, missing);
            i += wanted;
        }
    }

    /// The row at t and the first two derivatives of it.
    pub fn at(&self, t: f64) -> [Vec<Weighted>; 3] {
        let (p, w) = (self.degree, self.width);
        let s = span(&self.knots, p, t);
        let shares: [_; 3] = shares(&self.knots, p, s, t);
        shares.map(|share| {
            (0..w)
                .map(|j| (0..=p).fold(Weighted::ZERO, |sum, i| sum.add(self.net[(s - p + i) * w + j], share[i])))
                .collect()
        })
    }

    /// The steps that are not empty, see `basis::spans`.
    pub fn spans(&self) -> Vec<usize> {
        spans(&self.knots, self.degree)
    }
}

/// Both halves of points that hang together as one polynomial piece. They lie at `from + step * k`.
fn halve(net: &mut [Weighted], other: &mut [Weighted], from: usize, step: usize, count: usize) {
    other[from + step * (count - 1)] = net[from + step * (count - 1)];
    for level in 1..count {
        // From behind, so that the first points stay as the first half
        for k in (level..count).rev() {
            net[from + step * k] = net[from + step * (k - 1)].towards(net[from + step * k], 0.5);
        }
        other[from + step * (count - 1 - level)] = net[from + step * (count - 1)];
    }
}

/// One polynomial piece of a curve or a surface, inside the hull of its points. A curve has one point along v.
#[derive(Clone, Debug)]
pub struct Piece {
    pub net: Vec<Weighted>,
    /// Points along u and along v; `net[i * count_v + j]`.
    pub count_u: usize,
    pub count_v: usize,
    /// First and last u, first and last v.
    pub window: [f64; 4],
}

impl Piece {
    /// Cut in two in the middle of u.
    pub fn halves_u(mut self) -> [Piece; 2] {
        let mut other = self.clone();
        for j in 0..self.count_v {
            halve(&mut self.net, &mut other.net, j, self.count_v, self.count_u);
        }
        let middle = (self.window[0] + self.window[1]) * 0.5;
        self.window[1] = middle;
        other.window[0] = middle;
        [self, other]
    }

    /// Cut in two in the middle of v.
    pub fn halves_v(mut self) -> [Piece; 2] {
        let mut other = self.clone();
        for i in 0..self.count_u {
            halve(&mut self.net, &mut other.net, i * self.count_v, 1, self.count_v);
        }
        let middle = (self.window[2] + self.window[3]) * 0.5;
        self.window[3] = middle;
        other.window[2] = middle;
        [self, other]
    }

    /// Halves of the longer side.
    pub fn halves(self) -> [Piece; 2] {
        let (u, v) = self.extent();
        if u >= v { self.halves_u() } else { self.halves_v() }
    }

    /// The longest way along u and along v, measured from point to point.
    pub fn extent(&self) -> (f64, f64) {
        let at = |i: usize, j: usize| self.net[i * self.count_v + j].point();
        let (mut u, mut v) = (0.0f64, 0.0f64);
        for j in 0..self.count_v {
            u = u.max((1..self.count_u).map(|i| (at(i, j) - at(i - 1, j)).length()).sum());
        }
        for i in 0..self.count_u {
            v = v.max((1..self.count_v).map(|j| (at(i, j) - at(i, j - 1)).length()).sum());
        }
        (u, v)
    }

    /// Points whose hull holds the whole piece.
    pub fn hull(&self) -> Vec<Vec3> {
        self.net.iter().map(|q| q.point()).collect()
    }
}

/// The smallest and the largest coordinates of points.
pub fn bounds(points: &[Vec3]) -> (Vec3, Vec3) {
    let mut low = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut high = -low;
    for &p in points {
        (low, high) = grown(low, high, p);
    }
    (low, high)
}

/// A box that also holds p.
pub fn grown(low: Vec3, high: Vec3, p: Vec3) -> (Vec3, Vec3) {
    (
        Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z)),
        Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z)),
    )
}

/// How far a point is outside of a box; 0 inside.
pub fn outside(low: Vec3, high: Vec3, p: Vec3) -> f64 {
    let d = |low: f64, high: f64, p: f64| (low - p).max(p - high).max(0.0);
    Vec3::new(d(low.x, high.x, p.x), d(low.y, high.y, p.y), d(low.z, high.z, p.z)).length()
}
