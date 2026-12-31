// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The parts of splines between two knots: polynomials divided by polynomials, with bounds that hold beside the real line.

use geom::{Spline, SplineSurface};
use num::Vec3;

/// The highest degree of a spline is 25.
const WIDTH: usize = 26;
type Row = [f64; WIDTH];

/// The knots between which a spline is one polynomial: its ends and every other one inside, each once.
pub(super) fn breaks(knots: &[f64], degree: usize) -> Vec<f64> {
    let mut breaks: Vec<f64> = knots[degree..knots.len() - degree].to_vec();
    breaks.dedup();
    breaks
}

/// The points of the polynomial between two neighbouring knots as sums of the spline's own: the first of those, and a
/// row of shares for each point. The k-th is the blossom at the lower knot `degree - k` times and the upper one k times
/// (Ramshaw 1987), found by de Boor's scheme.
fn shares(knots: &[f64], degree: usize, low: f64, high: f64) -> (usize, Vec<Row>) {
    let last = knots.len() - degree - 2;
    let step = (degree..last).rev().find(|&i| knots[i] <= low && knots[i + 1] > low).unwrap_or(last);
    let rows = (0..=degree).map(|k| {
        let mut table = vec![[0.0; WIDTH]; degree + 1];
        for (i, row) in table.iter_mut().enumerate() {
            row[i] = 1.0;
        }
        for r in 1..=degree {
            let at = if r <= degree - k { low } else { high };
            for i in (r..=degree).rev() {
                let first = step - degree + i;
                let (from, to) = (knots[first], knots[first + degree + 1 - r]);
                let part = (at - from) / (to - from);
                for c in 0..=degree {
                    table[i][c] = (1.0 - part) * table[i - 1][c] + part * table[i][c];
                }
            }
        }
        table[degree]
    });
    (step - degree, rows.collect())
}

/// Bernstein's polynomials and their derivatives at a place from 0 to 1.
fn bernstein(degree: usize, x: f64) -> (Row, Row) {
    let (mut own, mut slope) = ([0.0; WIDTH], [0.0; WIDTH]);
    own[0] = 1.0;
    for n in 1..=degree {
        if n == degree {
            for i in 0..=n {
                let (before, here) = (if i > 0 { own[i - 1] } else { 0.0 }, if i < n { own[i] } else { 0.0 });
                slope[i] = n as f64 * (before - here);
            }
        }
        for i in (0..=n).rev() {
            let (before, here) = (if i > 0 { own[i - 1] } else { 0.0 }, if i < n { own[i] } else { 0.0 });
            own[i] = (1.0 - x) * here + x * before;
        }
    }
    (own, slope)
}

/// How far complex places that lie up to `far` from the middle, but only `side` beside the real line, are from the
/// step, as a part of its width.
fn beside(middle: f64, far: f64, side: f64, low: f64, high: f64) -> f64 {
    let over = (middle + far - high).max(low - middle + far).max(0.0);
    (over + side) / (high - low)
}

/// Sizes of the points, their first and second differences, times the degrees: bounds of a polynomial and its
/// derivatives. Weights apart.
#[derive(Clone, Copy, Debug, Default)]
struct Most {
    own: f64,
    u: f64,
    v: f64,
    uu: f64,
    uv: f64,
    vv: f64,
}

/// The largest sizes in a net of `(nu + 1) (nv + 1)` entries and in its differences.
fn most<T: Copy>(net: &[T], [nu, nv]: [usize; 2], minus: impl Fn(T, T) -> T, size: impl Fn(T) -> f64) -> Most {
    let at = |i: usize, j: usize| net[i * (nv + 1) + j];
    let by_u = |i: usize, j: usize| minus(at(i + 1, j), at(i, j));
    let by_v = |i: usize, j: usize| minus(at(i, j + 1), at(i, j));
    let mut most = Most::default();
    let (fu, fv) = (nu as f64, nv as f64);
    for i in 0..=nu {
        for j in 0..=nv {
            most.own = most.own.max(size(at(i, j)));
            if i < nu {
                most.u = most.u.max(fu * size(by_u(i, j)));
            }
            if j < nv {
                most.v = most.v.max(fv * size(by_v(i, j)));
            }
            if i + 1 < nu {
                most.uu = most.uu.max(fu * (fu - 1.0) * size(minus(by_u(i + 1, j), by_u(i, j))));
            }
            if j + 1 < nv {
                most.vv = most.vv.max(fv * (fv - 1.0) * size(minus(by_v(i, j + 1), by_v(i, j))));
            }
            if i < nu && j < nv {
                most.uv = most.uv.max(fu * fv * size(minus(by_u(i, j + 1), by_u(i, j))));
            }
        }
    }
    most
}

/// A spline surface between two knots each way, or a spline curve with a degree of 0 along v. Places count from the
/// point that was given, and `centre` is a point near all of its own.
pub(super) struct Part {
    degrees: [usize; 2],
    /// From the first to the last value of u and of v.
    pub u: [f64; 2],
    pub v: [f64; 2],
    centre: Vec3,
    /// Each point from `centre`, times its weight.
    points: Vec<Vec3>,
    /// Empty when all are 1.
    weights: Vec<f64>,
    most: Most,
    /// The same of the weights, whose `own` is how far they are from `middle_weight`.
    weigh: Most,
    middle_weight: f64,
}

/// How large a part is on complex places: from its centre, its derivatives.
#[derive(Clone, Copy, Debug)]
pub(super) struct Extent {
    pub from_centre: f64,
    pub u: f64,
    pub v: f64,
    pub uu: f64,
    pub uv: f64,
    pub vv: f64,
}

/// The shares of the points of each part along one direction, for all parts.
pub(super) struct Shares(Vec<(usize, Vec<Row>)>);

impl Shares {
    pub fn new(knots: &[f64], degree: usize, breaks: &[f64]) -> Shares {
        Shares(breaks.windows(2).map(|step| shares(knots, degree, step[0], step[1])).collect())
    }
}

impl Part {
    /// The part between the breaks `at` and `at + 1` of both directions.
    pub fn of_surface(
        spline: &SplineSurface,
        base: Vec3,
        shares: [&Shares; 2],
        breaks: [&[f64]; 2],
        at: [usize; 2],
    ) -> Part {
        let (nu, nv, wide) = (spline.degree_u, spline.degree_v, spline.count_v());
        let ((first_u, rows_u), (first_v, rows_v)) = (&shares[0].0[at[0]], &shares[1].0[at[1]]);
        let weight = |k: usize| if spline.weights.is_empty() { 1.0 } else { spline.weights[k] };
        // From a point of its own, so that no digits are lost when it is weighted.
        let centre = spline.points[(first_u + nu / 2) * wide + first_v + nv / 2];
        let mut net = Vec::with_capacity((nu + 1) * (nv + 1));
        for i in 0..=nu {
            for j in 0..=nv {
                let k = (first_u + i) * wide + first_v + j;
                net.push(((spline.points[k] - centre) * weight(k), weight(k)));
            }
        }
        let mut half = vec![(Vec3::ZERO, 0.0); net.len()];
        let mut whole = half.clone();
        for a in 0..=nu {
            for i in 0..=nu {
                for j in 0..=nv {
                    let (p, w) = net[i * (nv + 1) + j];
                    let sum = &mut half[a * (nv + 1) + j];
                    *sum = (sum.0 + p * rows_u[a][i], sum.1 + w * rows_u[a][i]);
                }
            }
            for b in 0..=nv {
                for j in 0..=nv {
                    let (p, w) = half[a * (nv + 1) + j];
                    let sum = &mut whole[a * (nv + 1) + b];
                    *sum = (sum.0 + p * rows_v[b][j], sum.1 + w * rows_v[b][j]);
                }
            }
        }
        let step = |way: usize| [breaks[way][at[way]], breaks[way][at[way] + 1]];
        Part::new([nu, nv], [step(0), step(1)], centre - base, whole, !spline.weights.is_empty())
    }

    /// All parts of a curve.
    pub fn of_curve(spline: &Spline, base: Vec3) -> Vec<Part> {
        let breaks = breaks(&spline.knots, spline.degree);
        let weight = |k: usize| if spline.weights.is_empty() { 1.0 } else { spline.weights[k] };
        let one = |step: &[f64]| {
            let (first, rows) = shares(&spline.knots, spline.degree, step[0], step[1]);
            let centre = spline.points[first + spline.degree / 2];
            let sum = |row: &Row| {
                (0..=spline.degree).fold((Vec3::ZERO, 0.0), |sum, i| {
                    let (k, share) = (first + i, row[i]);
                    (sum.0 + (spline.points[k] - centre) * (weight(k) * share), sum.1 + weight(k) * share)
                })
            };
            let net = rows.iter().map(sum).collect();
            Part::new(
                [spline.degree, 0],
                [[step[0], step[1]], [0.0, 1.0]],
                centre - base,
                net,
                !spline.weights.is_empty(),
            )
        };
        breaks.windows(2).map(one).collect()
    }

    fn new(degrees: [usize; 2], [u, v]: [[f64; 2]; 2], centre: Vec3, net: Vec<(Vec3, f64)>, weighted: bool) -> Part {
        let points: Vec<Vec3> = net.iter().map(|(p, _)| *p).collect();
        let most_points = most(&points, degrees, |a, b| a - b, Vec3::length);
        let (mut weights, mut weigh, mut middle_weight) = (Vec::new(), Most::default(), 1.0);
        if weighted {
            weights = net.iter().map(|(_, w)| *w).collect();
            let (low, high) = weights.iter().fold((f64::INFINITY, 0.0f64), |(l, h), &w| (l.min(w), h.max(w)));
            middle_weight = 0.5 * (low + high);
            weigh = Most { own: 0.5 * (high - low), ..most(&weights, degrees, |a, b| a - b, f64::abs) };
        }
        Part { degrees, u, v, centre, points, weights, most: most_points, weigh, middle_weight }
    }

    /// The place, from the point that was given, with the derivatives along u and v. Beside the step the polynomials go
    /// on.
    pub fn at(&self, u: f64, v: f64) -> (Vec3, Vec3, Vec3) {
        let [nu, nv] = self.degrees;
        let (wide_u, wide_v) = (self.u[1] - self.u[0], self.v[1] - self.v[0]);
        let (row, row_slope) = bernstein(nu, (u - self.u[0]) / wide_u);
        let (line, line_slope) = bernstein(nv, (v - self.v[0]) / wide_v);
        let (mut p, mut pu, mut pv) = (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
        let (mut w, mut wu, mut wv) = (0.0, 0.0, 0.0);
        for i in 0..=nu {
            let points = &self.points[i * (nv + 1)..(i + 1) * (nv + 1)];
            let (mut sum, mut slope) = (Vec3::ZERO, Vec3::ZERO);
            for (j, point) in points.iter().enumerate() {
                sum = sum + *point * line[j];
                slope = slope + *point * line_slope[j];
            }
            p = p + sum * row[i];
            pu = pu + sum * row_slope[i];
            pv = pv + slope * row[i];
            if !self.weights.is_empty() {
                let weights = &self.weights[i * (nv + 1)..(i + 1) * (nv + 1)];
                let (mut sum, mut slope) = (0.0, 0.0);
                for (j, weight) in weights.iter().enumerate() {
                    sum += weight * line[j];
                    slope += weight * line_slope[j];
                }
                w += sum * row[i];
                wu += sum * row_slope[i];
                wv += slope * row[i];
            }
        }
        if !self.weights.is_empty() {
            p = p / w;
            pu = (pu - p * wu) / w;
            pv = (pv - p * wv) / w;
        }
        (self.centre + p, pu / wide_u, pv / wide_v)
    }

    pub fn centre(&self) -> Vec3 {
        self.centre
    }

    pub fn degrees(&self) -> [usize; 2] {
        self.degrees
    }

    /// The points from the centre, times their weights: a row along v for each along u.
    pub fn points(&self) -> &[Vec3] {
        &self.points
    }

    /// Empty when all are 1.
    pub fn weights(&self) -> &[f64] {
        &self.weights
    }

    /// How large it is on all complex places up to `far` from a middle, and up to `side` beside the real line; for u
    /// and for v. Without a bound the sizes are infinite.
    ///
    /// Bernstein's polynomials of degree n add up to (|z| + |1 - z|)^n at the most: that is 1 on the step, and no more
    /// than (1 + 2 d)^n at a distance d from it.
    pub fn extent(&self, u: [f64; 3], v: [f64; 3]) -> Extent {
        let away = |[middle, far, side]: [f64; 3], [low, high]: [f64; 2]| beside(middle, far, side, low, high);
        let more = (1.0 + 2.0 * away(u, self.u)).powi(self.degrees[0] as i32)
            * (1.0 + 2.0 * away(v, self.v)).powi(self.degrees[1] as i32);
        let least = self.middle_weight - self.weigh.own * more;
        if !(least > 0.0 && more.is_finite()) {
            let none = f64::INFINITY;
            return Extent { from_centre: none, u: none, v: none, uu: none, uv: none, vv: none };
        }
        let (m, w) = (&self.most, &self.weigh);
        let (more, wide_u, wide_v) = (more / least, self.u[1] - self.u[0], self.v[1] - self.v[0]);
        // S = P / w, so S_u = (P_u - S w_u) / w, and so on.
        let own = m.own * more;
        let by_u = (m.u + own * w.u) * more;
        let by_v = (m.v + own * w.v) * more;
        let by_uu = (m.uu + 2.0 * by_u * w.u + own * w.uu) * more;
        let by_uv = (m.uv + by_u * w.v + by_v * w.u + own * w.uv) * more;
        let by_vv = (m.vv + 2.0 * by_v * w.v + own * w.vv) * more;
        Extent {
            from_centre: own,
            u: by_u / wide_u,
            v: by_v / wide_v,
            uu: by_uu / (wide_u * wide_u),
            uv: by_uv / (wide_u * wide_v),
            vv: by_vv / (wide_v * wide_v),
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// All parts of a surface.
    pub fn parts(spline: &SplineSurface, base: Vec3) -> Vec<Part> {
        let (us, vs) = (breaks(&spline.knots_u, spline.degree_u), breaks(&spline.knots_v, spline.degree_v));
        let shares =
            [Shares::new(&spline.knots_u, spline.degree_u, &us), Shares::new(&spline.knots_v, spline.degree_v, &vs)];
        let one = |i, j| Part::of_surface(spline, base, [&shares[0], &shares[1]], [&us, &vs], [i, j]);
        (0..us.len() - 1).flat_map(|i| (0..vs.len() - 1).map(move |j| (i, j))).map(|(i, j)| one(i, j)).collect()
    }

    pub fn wavy(weighted: bool) -> SplineSurface {
        let (count_u, count_v) = (6usize, 5usize);
        let points = (0..count_u * count_v).map(|k| {
            let (i, j) = ((k / count_v) as f64, (k % count_v) as f64);
            Vec3::new(3.0 * i + 0.2 * j, 2.0 * j, (1.7 * i + 0.9 * j).sin() * 2.0)
        });
        let weights = (0..count_u * count_v).map(|k| 1.0 + 0.2 * (k as f64).sin());
        SplineSurface {
            degree_u: 3,
            degree_v: 2,
            // Without a clamped end in v, as closed splines from files are.
            knots_u: vec![0.0, 0.0, 0.0, 0.0, 1.0, 2.5, 4.0, 4.0, 4.0, 4.0],
            knots_v: vec![-1.0, 0.0, 1.0, 1.5, 3.0, 3.0, 5.0, 6.0],
            points: points.collect(),
            weights: if weighted { weights.collect() } else { Vec::new() },
        }
    }

    #[test]
    fn a_part_is_the_spline() {
        for weighted in [false, true] {
            let spline = wavy(weighted);
            let base = Vec3::new(1.0, -2.0, 3.0);
            let (us, vs) = (breaks(&spline.knots_u, 3), breaks(&spline.knots_v, 2));
            assert_eq!((us.len(), vs.len()), (4, 3));
            let shares = [Shares::new(&spline.knots_u, 3, &us), Shares::new(&spline.knots_v, 2, &vs)];
            for i in 0..us.len() - 1 {
                for j in 0..vs.len() - 1 {
                    let part = Part::of_surface(&spline, base, [&shares[0], &shares[1]], [&us, &vs], [i, j]);
                    let all = part.extent(
                        [(us[i] + us[i + 1]) / 2.0, (us[i + 1] - us[i]) / 2.0, 0.0],
                        [(vs[j] + vs[j + 1]) / 2.0, (vs[j + 1] - vs[j]) / 2.0, 0.0],
                    );
                    for k in 1..50 {
                        let x = f64::from(k) / 50.0;
                        let y = (f64::from(k) * 0.618).fract();
                        let (u, v) = (us[i] + (us[i + 1] - us[i]) * x, vs[j] + (vs[j + 1] - vs[j]) * y);
                        let (p, pu, pv) = part.at(u, v);
                        let d = spline.derivatives(u, v);
                        assert!((p + base - d.point).length() < 1e-13, "{i} {j} {u} {v}: {p:?} {:?}", d.point);
                        assert!((pu - d.u).length() < 1e-12 && (pv - d.v).length() < 1e-12);
                        assert!((p - part.centre()).length() <= all.from_centre);
                        assert!(d.u.length() <= all.u && d.v.length() <= all.v);
                        assert!(d.uu.length() <= all.uu && d.uv.length() <= all.uv && d.vv.length() <= all.vv);
                    }
                }
            }
        }
    }

    #[test]
    fn a_part_of_a_curve_is_the_curve() {
        let surface = wavy(true);
        let curve = surface.line_at_v(2.0);
        let parts = Part::of_curve(&curve, Vec3::X);
        for part in &parts {
            for k in 0..=10 {
                let t = part.u[0] + (part.u[1] - part.u[0]) * f64::from(k) / 10.0;
                let (p, slope, _) = part.at(t, 0.5);
                let known = curve.derivatives(t);
                assert!((p + Vec3::X - known[0]).length() < 1e-13);
                assert!(k == 0 || k == 10 || (slope - known[1]).length() < 1e-12);
            }
        }
    }
}
