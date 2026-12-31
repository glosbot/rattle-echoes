// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The normal of a part of a spline, whose length is the size of the area, as a polynomial with points of its own.
//!
//! With S = P / w the normal S_u x S_v is N / w³ with N = w P_u x P_v - w_v P_u x P - w_u P x P_v: a polynomial, found
//! exactly by the products of Bernstein's polynomials. For a small box its powers around the middle become small quickly,
//! so their sum is a close bound, beside the real line as well. Where a side of the part is a pole, N holds the distance from that side as a factor, which is taken out.

use super::bezier::Part;
use num::Vec3;

/// A row of points this small, as a part of the largest one, is 0: a side where the surface has no size.
pub(super) const NOTHING: f64 = 1e-13;

/// How far the length of a vector n = c + d with complex d stays away from its kink: with |d| = x |c| the real part of
/// n·n is no less than |c|² (1 - 2 x - x²), above 0 below x = 0.414.
const CLEAR: f64 = 0.4;

/// The points of a polynomial of two parameters, both from 0 to 1.
#[derive(Clone, Debug)]
struct Net<T> {
    degrees: [usize; 2],
    points: Vec<T>,
}

fn binomials(n: usize) -> Vec<f64> {
    let mut row = vec![1.0; n + 1];
    for i in 1..=n {
        row[i] = row[i - 1] * (n + 1 - i) as f64 / i as f64;
    }
    row
}

impl<T: Copy> Net<T> {
    fn at(&self, i: usize, j: usize) -> T {
        self.points[i * (self.degrees[1] + 1) + j]
    }

    fn build(degrees: [usize; 2], one: impl Fn(usize, usize) -> T) -> Net<T> {
        let mut points = Vec::with_capacity((degrees[0] + 1) * (degrees[1] + 1));
        for i in 0..=degrees[0] {
            for j in 0..=degrees[1] {
                points.push(one(i, j));
            }
        }
        Net { degrees, points }
    }

    /// The derivative along one parameter.
    fn slope(&self, way: usize, minus: impl Fn(T, T, f64) -> T) -> Net<T> {
        let mut degrees = self.degrees;
        let by = degrees[way] as f64;
        degrees[way] -= 1;
        Net::build(degrees, |i, j| {
            let next = if way == 0 { self.at(i + 1, j) } else { self.at(i, j + 1) };
            minus(next, self.at(i, j), by)
        })
    }

    fn times<U: Copy, V: Copy>(&self, other: &Net<U>, zero: V, sum: impl Fn(V, T, U, f64) -> V) -> Net<V> {
        let (a, b) = (self.degrees, other.degrees);
        let degrees = [a[0] + b[0], a[1] + b[1]];
        let rows = [0, 1].map(|way| (binomials(a[way]), binomials(b[way]), binomials(degrees[way])));
        let share = |way: usize, i: usize, k: usize| rows[way].0[i] * rows[way].1[k - i] / rows[way].2[k];
        Net::build(degrees, |k, l| {
            let mut all = zero;
            for i in k.saturating_sub(b[0])..=k.min(a[0]) {
                let one = share(0, i, k);
                for j in l.saturating_sub(b[1])..=l.min(a[1]) {
                    all = sum(all, self.at(i, j), other.at(k - i, l - j), one * share(1, j, l));
                }
            }
            all
        })
    }

    /// The points of the same polynomial over a box, by de Casteljau's scheme.
    fn cut(&mut self, [u, v]: [[f64; 2]; 2], mix: impl Fn(T, T, f64) -> T) {
        let [nu, nv] = self.degrees;
        let wide = nv + 1;
        for i in 0..=nu {
            shorten(&mut self.points, i * wide, 1, nv, v, &mix);
        }
        for j in 0..=nv {
            shorten(&mut self.points, j, wide, nu, u, &mix);
        }
    }
}

/// One row of points, `step` apart, for the part from `low` to `high`.
fn shorten<T: Copy>(
    row: &mut [T],
    first: usize,
    step: usize,
    degree: usize,
    [low, high]: [f64; 2],
    mix: &impl Fn(T, T, f64) -> T,
) {
    for r in 1..=degree {
        for i in (r..=degree).rev() {
            let k = first + i * step;
            row[k] = mix(row[k - step], row[k], high);
        }
    }
    let part = low / high;
    for r in 1..=degree {
        for i in 0..=degree - r {
            let k = first + i * step;
            row[k] = mix(row[k], row[k + step], part);
        }
    }
}

/// The normal of a whole part.
pub(super) struct Normal {
    /// N without its factors.
    net: Net<Vec3>,
    /// The points from the centre of the part, times their weights, and the weights.
    points: Net<Vec3>,
    centre: Vec3,
    weights: Option<Net<f64>>,
    /// How often the distance from the first and the last side of u and of v was taken out.
    factors: [[i32; 2]; 2],
    u: [f64; 2],
    v: [f64; 2],
}

/// The sizes of the powers of a polynomial around the middle of a box, whose half widths are 1.
struct Powers {
    degrees: [usize; 2],
    sizes: Vec<f64>,
}

impl Powers {
    /// The powers of a net over a box, and the value in the middle.
    fn new<T: Copy>(net: &Net<T>, zero: T, add: impl Fn(T, T, f64) -> T, size: impl Fn(T) -> f64) -> (T, Powers) {
        let [nu, nv] = net.degrees;
        let rows = [centred(nu), centred(nv)];
        let half = Net::build([nu, nv], |a, j| (0..=nu).fold(zero, |sum, i| add(sum, net.at(i, j), rows[0][i][a])));
        let whole = Net::build([nu, nv], |a, b| (0..=nv).fold(zero, |sum, j| add(sum, half.at(a, j), rows[1][j][b])));
        (whole.points[0], Powers { degrees: [nu, nv], sizes: whole.points.into_iter().map(size).collect() })
    }

    /// How far the polynomial can be from its value in the middle, up to `x` and `y` half widths from there, for complex
    /// places as well.
    fn off(&self, x: f64, y: f64) -> f64 {
        let wide = self.degrees[1] + 1;
        let row = |i: usize| self.sizes[i * wide..(i + 1) * wide].iter().rev().fold(0.0, |sum, size| sum * y + size);
        let whole = (0..=self.degrees[0]).rev().fold(0.0, |sum, i| sum * x + row(i));
        whole - self.sizes[0]
    }
}

/// Bernstein's polynomials of a degree as powers of a place from -1 to 1.
fn centred(degree: usize) -> Vec<Vec<f64>> {
    let mut all = vec![vec![1.0]];
    for n in 1..=degree {
        // Each is a mean of two of the degree below, with the shares (1 - x) / 2 and (1 + x) / 2.
        let next = (0..=n).map(|k| {
            let mut row = vec![0.0; n + 1];
            for (from, sign) in [(Some(k).filter(|&k| k < n), -0.5), (k.checked_sub(1), 0.5)] {
                for (power, part) in from.into_iter().flat_map(|from| all[from].iter().enumerate()) {
                    row[power] += 0.5 * part;
                    row[power + 1] += sign * part;
                }
            }
            row
        });
        all = next.collect();
    }
    all
}

/// The normal over a box: how it is around it.
pub(super) struct Near {
    /// Half of the widths of the box.
    half: [f64; 2],
    /// N without its factors in the middle, and its powers around it.
    middle: Vec3,
    powers: Powers,
    /// How far the place in the middle is, and the powers of P - S w, where S is that place.
    place: f64,
    away: Powers,
    /// The weight in the middle, and its powers.
    weight: f64,
    weigh: Option<Powers>,
    factors: [[i32; 2]; 2],
    u: [f64; 2],
    v: [f64; 2],
    shift: [f64; 2],
    /// How much it changes along u and along v.
    pub turns: [f64; 2],
}

impl Normal {
    pub fn new(part: &Part) -> Normal {
        let degrees = part.degrees();
        let points = Net { degrees, points: part.points().to_vec() };
        let slope = |net: &Net<Vec3>, way: usize| net.slope(way, |a, b, by| (a - b) * by);
        let cross = |sum: Vec3, a: Vec3, b: Vec3, share: f64| sum + a.cross(b) * share;
        let (by_u, by_v) = (slope(&points, 0), slope(&points, 1));
        let plain = by_u.times(&by_v, Vec3::ZERO, cross);
        let weights = (!part.weights().is_empty()).then(|| Net { degrees, points: part.weights().to_vec() });
        let mut net = if let Some(weights) = &weights {
            let grow = |sum: Vec3, a: Vec3, share: f64, by: f64| sum + a * (share * by);
            let turn = |way: usize| weights.slope(way, |a, b, by| (a - b) * by);
            let mut whole = plain.times(weights, Vec3::ZERO, grow);
            let first = by_u.times(&points, Vec3::ZERO, cross).times(&turn(1), Vec3::ZERO, grow);
            let second = points.times(&by_v, Vec3::ZERO, cross).times(&turn(0), Vec3::ZERO, grow);
            for (sum, (a, b)) in whole.points.iter_mut().zip(first.points.iter().zip(&second.points)) {
                *sum = *sum - *a - *b;
            }
            whole
        } else {
            plain
        };
        let nothing = NOTHING * net.points.iter().fold(0.0f64, |most, p| most.max(p.length()));
        let mut factors = [[0; 2]; 2];
        for way in 0..2 {
            for (end, count) in factors[way].iter_mut().enumerate() {
                while let Some(less) = without(&net, way, end == 1, nothing) {
                    net = less;
                    *count += 1;
                }
            }
        }
        Normal { net, points, centre: part.centre(), weights, factors, u: part.u, v: part.v }
    }

    /// The normal over the box with these middles and half widths. The parameters that `Near` gets are larger by `shift`.
    pub fn near(&self, [middle_u, far_u]: [f64; 2], [middle_v, far_v]: [f64; 2], shift: [f64; 2]) -> Near {
        let range = |middle: f64, far: f64, [low, high]: [f64; 2]| {
            // Never without a width, and never from the lower end back.
            let far = far.max(1e-9 * (high - low));
            let to = |x: f64| (x - low) / (high - low);
            (far, [to(middle - far), to(middle + far).max(1e-9)])
        };
        let (half_u, range_u) = range(middle_u, far_u, self.u);
        let (half_v, range_v) = range(middle_v, far_v, self.v);
        let mut net = self.net.clone();
        net.cut([range_u, range_v], |a, b, t| a * (1.0 - t) + b * t);
        let (middle, powers) = Powers::new(&net, Vec3::ZERO, |sum, p, share| sum + p * share, Vec3::length);
        let shorter = |net: &Net<f64>| {
            let mut own = net.clone();
            own.cut([range_u, range_v], |a, b, t| a * (1.0 - t) + b * t);
            own
        };
        let weights = self.weights.as_ref().map(shorter);
        let (weight, weigh) = weights.as_ref().map_or((1.0, None), |own| {
            let (middle, powers) = Powers::new(own, 0.0, |sum, w, share| sum + w * share, f64::abs);
            (middle, Some(powers))
        });
        let mut own = self.points.clone();
        own.cut([range_u, range_v], |a, b, t| a * (1.0 - t) + b * t);
        let powers_of = |net: &Net<Vec3>| Powers::new(net, Vec3::ZERO, |sum, p, share| sum + p * share, Vec3::length);
        let (at, mut away) = powers_of(&own);
        let at = at / weight;
        if let Some(weights) = &weights {
            for (p, w) in own.points.iter_mut().zip(&weights.points) {
                *p = *p - at * *w;
            }
            away = powers_of(&own).1;
        }
        let turns = [powers.off(1.0, 0.0), powers.off(0.0, 1.0)];
        Near {
            half: [half_u, half_v],
            middle,
            powers,
            place: (self.centre + at).length(),
            away,
            weight,
            weigh,
            factors: self.factors,
            u: self.u,
            v: self.v,
            shift,
            turns,
        }
    }
}

/// The net divided by the distance from one side, when its points there are nothing.
fn without(net: &Net<Vec3>, way: usize, last: bool, nothing: f64) -> Option<Net<Vec3>> {
    let count = net.degrees[way];
    let at = |i: usize, j: usize| if way == 0 { net.at(i, j) } else { net.at(j, i) };
    let side = if last { count } else { 0 };
    if count == 0 || (0..=net.degrees[1 - way]).any(|j| at(side, j).length() > nothing) {
        return None;
    }
    let mut degrees = net.degrees;
    degrees[way] -= 1;
    // t times the k-th of Bernstein's polynomials of degree n - 1 is (k + 1) / n times the next one of degree n.
    let one = |i: usize, j: usize| {
        let (from, by) = if last { (i, count - i) } else { (i + 1, i + 1) };
        at(from, j) * (count as f64 / by as f64)
    };
    Some(Net::build(degrees, |i, j| if way == 0 { one(i, j) } else { one(j, i) }))
}

impl Near {
    /// A bound of its length on all complex places up to `far_u` and `far_v` from the middle of the box, the first of
    /// each pair, whether the length is analytic there, and a bound of how far the surface is from the base there.
    pub fn size(&self, [middle_u, far_u]: [f64; 2], [middle_v, far_v]: [f64; 2]) -> (f64, bool, f64) {
        let [u, v] = [[middle_u - self.shift[0], far_u], [middle_v - self.shift[1], far_v]];
        let (x, y) = (far_u / self.half[0], far_v / self.half[1]);
        let moves = self.powers.off(x, y);
        let least = self.weight - self.weigh.as_ref().map_or(0.0, |powers| powers.off(x, y));
        if !(least > 0.0 && moves.is_finite()) {
            return (f64::INFINITY, false, f64::INFINITY);
        }
        let mut factor = 1.0;
        for ([middle, far], (own, counts)) in [u, v].into_iter().zip([self.u, self.v].into_iter().zip(self.factors)) {
            for (end, count) in own.into_iter().zip(counts) {
                factor *= (((middle - end).abs() + far) / (own[1] - own[0])).powi(count);
            }
        }
        let area = (self.u[1] - self.u[0]) * (self.v[1] - self.v[0]);
        let middle = self.middle.length();
        let place = self.place + self.away.off(x, y) / least;
        (factor * (middle + moves) / (least.powi(3) * area), moves < CLEAR * middle, place)
    }
}

#[cfg(test)]
mod tests {
    use super::super::bezier::tests::{parts, wavy};
    use super::*;
    use geom::SplineSurface;
    use std::f64::consts::FRAC_1_SQRT_2;

    /// The normal at real places, from N and its factors, is the one of the derivatives; the bound holds, and is close.
    fn check(spline: &SplineSurface, close: f64) {
        for part in parts(spline, Vec3::new(1.0, -2.0, 3.0)) {
            let normal = Normal::new(&part);
            for (low, high) in [(0.0, 1.0), (0.0, 0.0625), (0.5, 0.5625), (0.9375, 1.0)] {
                let box_of = |own: [f64; 2]| {
                    [own[0] + (own[1] - own[0]) * (low + high) / 2.0, (own[1] - own[0]) * (high - low) / 2.0]
                };
                let (a, b) = (box_of(part.u), box_of(part.v));
                let near = normal.near(a, b, [0.0; 2]);
                let (most, _, place) = near.size(a, b);
                let mut found = 0.0f64;
                for i in 0..=8 {
                    for j in 0..=8 {
                        let (x, y) = (f64::from(i) / 4.0 - 1.0, f64::from(j) / 4.0 - 1.0);
                        let (p, by_u, by_v) = part.at(a[0] + x * a[1], b[0] + y * b[1]);
                        assert!(p.length() <= place * (1.0 + 1e-12), "{low}: {p:?} {place}");
                        found = found.max(by_u.cross(by_v).length());
                    }
                }
                assert!(found <= most * (1.0 + 1e-12), "{low}: {found} {most}");
                assert!(high - low > 0.3 || most <= close * found, "{low}: {found} {most}");
            }
        }
    }

    #[test]
    fn the_points_bound_the_normal() {
        check(&wavy(false), 1.5);
        check(&wavy(true), 1.5);
    }

    #[test]
    fn a_pole_is_a_factor() {
        // An eighth of a ball: all points of the last row along v are one.
        let r = FRAC_1_SQRT_2;
        let spline = SplineSurface {
            degree_u: 2,
            degree_v: 2,
            knots_u: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            knots_v: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            points: [[1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
                .into_iter()
                .flat_map(|[x, y]| [Vec3::new(x, y, 0.0), Vec3::new(x, y, 1.0), Vec3::new(0.0, 0.0, 1.0)])
                .collect(),
            weights: [1.0, r, 1.0].into_iter().flat_map(|w| [w, w * r, w]).collect(),
        };
        check(&spline, 2.5);
        let part = &parts(&spline, Vec3::ZERO)[0];
        let normal = Normal::new(part);
        assert_eq!(normal.factors, [[0, 0], [0, 1]]);
        // Close to the pole its size has no kink, and a bound beside the real line.
        let (size, smooth, _) = normal.near([0.5, 0.0625], [0.9375, 0.0625], [0.0; 2]).size([0.5, 0.1], [0.9375, 0.1]);
        assert!(smooth && size < 4.0, "{size}");
    }
}
