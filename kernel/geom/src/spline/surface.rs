// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a spline surface can do.

use super::basis::{MAX_DEGREE, domain, part_with, shares, smooth_parts, span_inside, spans, ways_off};
use super::curve::{check_knots, check_points, even_steps};
use super::net::{Piece, Rows, Weighted, bounds, grown, join, part};
use super::search::{self, Node};

use crate::{Derivatives, Foot, Spline, SplineSurface};
use num::{Matrix, Vec3};

impl SplineSurface {
    /// Says what is wrong with numbers that come from outside. Everything else here expects a surface that passes.
    pub fn check(&self) -> Result<(), &'static str> {
        if self.knots_u.len() < 2 * (self.degree_u + 1) || self.knots_v.len() < 2 * (self.degree_v + 1) {
            return Err("fewer knots than the degree needs");
        }
        if self.points.len() != self.count_u() * self.count_v() {
            return Err("the number of points does not fit the knots");
        }
        check_knots(self.degree_u, &self.knots_u, self.count_u())?;
        check_knots(self.degree_v, &self.knots_v, self.count_v())?;
        check_points(&self.points, &self.weights)
    }

    /// How many points lie along u.
    pub fn count_u(&self) -> usize {
        self.knots_u.len() - self.degree_u - 1
    }

    /// How many points lie along v.
    pub fn count_v(&self) -> usize {
        self.knots_v.len() - self.degree_v - 1
    }

    /// The first and the last u. Outside, the first and the last piece go on.
    pub fn domain_u(&self) -> (f64, f64) {
        domain(&self.knots_u, self.degree_u)
    }

    /// The first and the last v. Outside, the first and the last piece go on.
    pub fn domain_v(&self) -> (f64, f64) {
        domain(&self.knots_v, self.degree_v)
    }

    /// The curve with a fixed u.
    pub fn line_at_u(&self, u: f64) -> Spline {
        self.line(&self.rows_u().at(u)[0], self.degree_v, &self.knots_v)
    }

    /// The curve with a fixed v.
    pub fn line_at_v(&self, v: f64) -> Spline {
        self.line(&self.rows_v().at(v)[0], self.degree_u, &self.knots_u)
    }

    fn line(&self, net: &[Weighted], degree: usize, knots: &[f64]) -> Spline {
        let (points, weights) = part(net, !self.weights.is_empty());
        Spline { degree, knots: knots.to_vec(), points, weights }
    }

    /// The first and the last curve along v are the same, so the surface goes around in u.
    pub fn is_closed_u(&self) -> bool {
        let (first, last) = self.domain_u();
        same_points(&self.rows_u().at(first)[0], &self.rows_u().at(last)[0])
    }

    /// The first and the last curve along u are the same, so the surface goes around in v.
    pub fn is_closed_v(&self) -> bool {
        let (first, last) = self.domain_v();
        same_points(&self.rows_v().at(first)[0], &self.rows_v().at(last)[0])
    }

    /// The same surface with the knot u added `times` times. A u outside of the domain, or one that is no number,
    /// changes nothing.
    pub fn with_knot_u(&self, u: f64, times: usize) -> SplineSurface {
        let (first, last) = self.domain_u();
        if !(u >= first && u <= last) {
            return self.clone();
        }
        let mut rows = self.rows_u();
        rows.insert(u, times);
        self.with_u(rows)
    }

    /// The same surface with the knot v added `times` times, as `with_knot_u`.
    pub fn with_knot_v(&self, v: f64, times: usize) -> SplineSurface {
        self.swapped().with_knot_u(v, times).swapped()
    }

    /// The part between two u and two v. The parameters keep their meaning. Panics unless each first one is below its
    /// second.
    pub fn piece(&self, u: (f64, f64), v: (f64, f64)) -> SplineSurface {
        let one = self.with_u(self.rows_u().piece(u.0, u.1)).swapped();
        one.with_u(one.rows_u().piece(v.0, v.1)).swapped()
    }

    /// The parts before and behind u. Panics unless u lies between the ends.
    pub fn split_u(&self, u: f64) -> (SplineSurface, SplineSurface) {
        let (first, last) = self.domain_u();
        (self.with_u(self.rows_u().piece(first, u)), self.with_u(self.rows_u().piece(u, last)))
    }

    /// The parts before and behind v. Panics unless v lies between the ends.
    pub fn split_v(&self, v: f64) -> (SplineSurface, SplineSurface) {
        let (one, two) = self.swapped().split_u(v);
        (one.swapped(), two.swapped())
    }

    /// Turned round in u: u becomes first + last - u, and the normal points to the other side.
    pub fn reversed_u(&self) -> SplineSurface {
        let mut rows = self.rows_u();
        rows.reverse();
        self.with_u(rows)
    }

    /// Turned round in v: v becomes first + last - v, and the normal points to the other side.
    pub fn reversed_v(&self) -> SplineSurface {
        self.swapped().reversed_u().swapped()
    }

    /// u and v change places, and the normal points to the other side.
    pub fn swapped(&self) -> SplineSurface {
        let count_v = self.count_v();
        SplineSurface {
            degree_u: self.degree_v,
            degree_v: self.degree_u,
            knots_u: self.knots_v.clone(),
            knots_v: self.knots_u.clone(),
            points: turned(&self.points, count_v),
            weights: turned(&self.weights, count_v),
        }
    }

    /// The same surface with higher degrees, at most 25.
    pub fn raised(&self, degree_u: usize, degree_v: usize) -> SplineSurface {
        self.raised_u(degree_u).swapped().raised_u(degree_v).swapped()
    }

    fn raised_u(&self, degree: usize) -> SplineSurface {
        let mut rows = self.rows_u();
        while rows.degree < degree.min(MAX_DEGREE) {
            rows.raise();
        }
        self.with_u(rows)
    }

    /// Moved, turned, mirrored or scaled; the parameters stay. A mirror turns the normal to the other side.
    pub fn moved(&self, matrix: &Matrix) -> SplineSurface {
        SplineSurface { points: self.points.iter().map(|&p| matrix.point(p)).collect(), ..self.clone() }
    }

    /// The box around the surface: its smallest and its largest coordinates, at most 1e-6 mm too small.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let (nu, nv) = (self.count_u(), self.count_v());
        let rows = self.pieces_net();
        let corners: Vec<Vec3> = rows.corners();
        let (mut low, mut high) = bounds(&corners);
        let mut waiting = Vec::new();
        for (a, &i) in rows.spans_u.iter().enumerate() {
            for (b, &j) in rows.spans_v.iter().enumerate() {
                let near = |k: usize, l: usize| self.points[(i - self.degree_u + k) * nv + j - self.degree_v + l];
                let out = (0..=self.degree_u)
                    .any(|k| (0..=self.degree_v).any(|l| super::net::outside(low, high, near(k, l)) > 1e-6));
                if out && i < nu {
                    waiting.push(rows.piece(a, b));
                }
            }
        }
        while let Some(piece) = waiting.pop() {
            if search::sticks_out(&piece, low, high, 1e-6) {
                let [a, b, c, d] = piece.window;
                (low, high) = grown(low, high, self.point((a + b) * 0.5, (c + d) * 0.5));
                for half in piece.halves() {
                    let count = half.net.len();
                    for corner in [0, half.count_v - 1, count - half.count_v, count - 1] {
                        (low, high) = grown(low, high, half.net[corner].point());
                    }
                    waiting.push(half);
                }
            }
        }
        (low, high)
    }

    /// The parameters of the nearest point and the distance. For many points of one surface, make one `Finder`.
    pub fn nearest(&self, p: Vec3) -> Foot {
        self.finder().nearest(p)
    }

    /// The place that is reached when one walks from (u, v) towards p as long as the distance shrinks. It stays inside
    /// the borders; a closed surface is not walked across its seam.
    pub fn nearest_from(&self, p: Vec3, u: f64, v: f64) -> Foot {
        let (parts_u, parts_v) = self.smooth_parts();
        self.walk_from(p, (u, v), &parts_u, &parts_v)
    }

    /// `nearest_from`, when it is known between which u and which v the surface has no kink.
    fn walk_from(&self, p: Vec3, (u, v): (f64, f64), parts_u: &[f64], parts_v: &[f64]) -> Foot {
        let (mut u, mut v) =
            (u.clamp(parts_u[0], parts_u[parts_u.len() - 1]), v.clamp(parts_v[0], parts_v[parts_v.len() - 1]));
        let mut best = f64::INFINITY;
        // Up to four parts meet at a place; the number says how many
        let around = |u: f64, v: f64| {
            let sides = |parts: &[f64], t: f64| [part_with(parts, t, true), part_with(parts, t, false)];
            let (along_u, along_v) = (sides(parts_u, u), sides(parts_v, v));
            let count = |sides: &[(f64, f64); 2]| if sides[0] == sides[1] { 1 } else { 2 };
            let mut result = [[0.0; 4]; 4];
            let mut number = 0;
            for a in &along_u[..count(&along_u)] {
                for b in &along_v[..count(&along_v)] {
                    result[number] = [a.0, a.1, b.0, b.1];
                    number += 1;
                }
            }
            (result, number)
        };
        // At a kink the way may go on behind it
        let mut parts = around(u, v);
        for _ in 0..2 * (parts_u.len() + parts_v.len()) {
            let mut found = (u, v, best);
            for &part in &parts.0[..parts.1] {
                let there = self.walk(p, u, v, part);
                if there.2 < found.2 {
                    found = there;
                }
            }
            if found.2 >= best * (1.0 - 1e-12) {
                break;
            }
            (u, v, best) = found;
            let next = around(u, v);
            if next.1 == 1 && next == parts {
                break;
            }
            parts = next;
        }
        self.foot(p, u, v, self.point(u, v))
    }

    fn smooth_parts(&self) -> (Vec<f64>, Vec<f64>) {
        (smooth_parts(&self.knots_u, self.degree_u), smooth_parts(&self.knots_v, self.degree_v))
    }

    /// The same inside a part without kinks, from first to last u and v; with the distance there.
    fn walk(&self, p: Vec3, u: f64, v: f64, part: [f64; 4]) -> (f64, f64, f64) {
        let [first_u, last_u, first_v, last_v] = part;
        let at = |u: f64, v: f64| {
            let span_u = span_inside(&self.knots_u, self.degree_u, u, last_u);
            self.derivatives_in(span_u, span_inside(&self.knots_v, self.degree_v, v, last_v), u, v)
        };
        // How steep it is along the ways that are open
        let rise = |d: &Derivatives, u: f64, v: f64| {
            let away = d.point - p;
            let slope = (away.dot(d.u), away.dot(d.v));
            let shut_u = (u <= first_u && slope.0 > 0.0) || (u >= last_u && slope.0 < 0.0) || slope.0 == 0.0;
            let shut_v = (v <= first_v && slope.1 > 0.0) || (v >= last_v && slope.1 < 0.0) || slope.1 == 0.0;
            let part = |shut: bool, slope: f64, way: Vec3| if shut { 0.0 } else { slope / way.length() };
            (slope, shut_u, shut_v, part(shut_u, slope.0, d.u).hypot(part(shut_v, slope.1, d.v)))
        };
        let (mut u, mut v) = (u.clamp(first_u, last_u), v.clamp(first_v, last_v));
        let mut here = at(u, v);
        for _ in 0..80 {
            let away = here.point - p;
            let (slope, shut_u, shut_v, steep) = rise(&here, u, v);
            if shut_u && shut_v {
                break;
            }
            let square = [here.u.dot(here.u), here.u.dot(here.v), here.v.dot(here.v)];
            let bend = [square[0] + away.dot(here.uu), square[1] + away.dot(here.uv), square[2] + away.dot(here.vv)];
            let good =
                bend[0] > 0.0 && bend[2] > 0.0 && bend[0] * bend[2] - bend[1] * bend[1] > 1e-4 * square[0] * square[2];
            let m = if good { bend } else { square };
            let det = m[0] * m[2] - m[1] * m[1];
            let mut step = if shut_u {
                (0.0, -slope.1 / if bend[2] > 0.1 * square[2] { bend[2] } else { square[2] })
            } else if shut_v {
                (-slope.0 / if bend[0] > 0.1 * square[0] { bend[0] } else { square[0] }, 0.0)
            } else if det > 1e-14 * m[0] * m[2] {
                ((-slope.0 * m[2] + slope.1 * m[1]) / det, (-slope.1 * m[0] + slope.0 * m[1]) / det)
            } else {
                (-slope.0 / square[0], -slope.1 / square[2])
            };
            let mut moved = false;
            let mut size = (here.u * step.0).length() + (here.v * step.1).length();
            // Shorter steps are lost in the rounding of the points. The last steps are tried whole: where such a small
            // one does not lead down, halves of it only follow the rounding
            let scale = p.length() + away.length();
            let least = if size < 1e-10 * scale { (0.3 * size).max(1e-14 * scale) } else { 1e-15 * scale };
            while size > least {
                let next = ((u + step.0).clamp(first_u, last_u), (v + step.1).clamp(first_v, last_v));
                let there = at(next.0, next.1);
                let (old, new) = (away.length(), (there.point - p).length());
                // Closer than this, only the slope tells which of two places is lower
                let noise = 1e-12 * old + 1e-15 * (p.length() + old);
                if new < old - noise || (new <= old + noise && rise(&there, next.0, next.1).3 < steep) {
                    moved = next != (u, v);
                    (u, v, here) = (next.0, next.1, there);
                    break;
                }
                step = (step.0 * 0.5, step.1 * 0.5);
                size *= 0.5;
            }
            if !moved {
                break;
            }
        }
        (u, v, (here.point - p).length())
    }

    /// Does every way from here lead away from p?
    fn is_low(&self, p: Vec3, u: f64, v: f64, closed: (bool, bool)) -> bool {
        let ways_v = ways_off(&self.knots_v, self.degree_v, v, closed.1);
        ways_off(&self.knots_u, self.degree_u, u, closed.0).into_iter().all(|(u, span_u, sign_u)| {
            ways_v.iter().all(|&(v, span_v, sign_v)| {
                let d = self.derivatives_in(span_u, span_v, u, v);
                let away = d.point - p;
                let slope = (away.dot(d.u) * sign_u, away.dot(d.v) * sign_v);
                let nothing = 1e-9 * (1.0 + away.length());
                let (nothing_u, nothing_v) = (nothing * d.u.length(), nothing * d.v.length());
                if slope.0 < -nothing_u || slope.1 < -nothing_v {
                    return false;
                }
                let (flat_u, flat_v) = (slope.0 <= nothing_u, slope.1 <= nothing_v);
                let square = (d.u.dot(d.u), d.v.dot(d.v));
                let bend = [square.0 + away.dot(d.uu), d.u.dot(d.v) + away.dot(d.uv), square.1 + away.dot(d.vv)];
                !((flat_u && bend[0] < -1e-9 * square.0)
                    || (flat_v && bend[2] < -1e-9 * square.1)
                    || (flat_u && flat_v && bend[0] * bend[2] - bend[1] * bend[1] < -1e-9 * square.0 * square.1))
            })
        })
    }

    fn foot(&self, p: Vec3, u: f64, v: f64, point: Vec3) -> Foot {
        let distance = (p - point).length();
        let behind = distance > 0.0 && self.normal(u, v).is_some_and(|normal| normal.dot(p - point) < 0.0);
        Foot { u, v, distance: if behind { -distance } else { distance } }
    }

    /// Prepares the search for nearest points.
    pub fn finder(&self) -> Finder<'_> {
        Finder::new(self)
    }

    /// The parameters u and v of a grid whose triangles stay within `distance` of the surface, whichever diagonal cuts
    /// its cells. It depends on the surface alone.
    pub fn facets(&self, distance: f64) -> (Vec<f64>, Vec<f64>) {
        let (spans_u, spans_v) = (spans(&self.knots_u, self.degree_u), spans(&self.knots_v, self.degree_v));
        let samples = |degree: usize| if degree <= 3 { 3 } else { degree + 1 };
        let (samples_u, samples_v) = (samples(self.degree_u), samples(self.degree_v));
        // The largest second derivatives in each column and each row of pieces, in the length of the piece
        let mut bends = Vec::with_capacity(spans_u.len() * spans_v.len());
        for &i in &spans_u {
            for &j in &spans_v {
                let (u, long_u) = (self.knots_u[i], self.knots_u[i + 1] - self.knots_u[i]);
                let (v, long_v) = (self.knots_v[j], self.knots_v[j + 1] - self.knots_v[j]);
                let mut bend = [0.0f64; 3];
                for k in 0..samples_u {
                    for l in 0..samples_v {
                        let (part_u, part_v) = (k as f64 / (samples_u - 1) as f64, l as f64 / (samples_v - 1) as f64);
                        let d = self.derivatives_in(i, j, u + long_u * part_u, v + long_v * part_v);
                        bend[0] = bend[0].max(d.uu.length() * long_u * long_u);
                        bend[1] = bend[1].max(d.uv.length() * long_u * long_v);
                        bend[2] = bend[2].max(d.vv.length() * long_v * long_v);
                    }
                }
                bends.push(bend);
            }
        }
        // With nu and nv steps in a piece a triangle is at most (uu / nu² + 2 uv / (nu nv) + vv / nv²) / 8 away
        let (mut steps_u, mut steps_v) = (vec![1.0f64; spans_u.len()], vec![1.0f64; spans_v.len()]);
        for a in 0..spans_u.len() {
            for b in 0..spans_v.len() {
                let bend = bends[a * spans_v.len() + b];
                steps_u[a] = steps_u[a].max((bend[0] / (3.0 * distance)).sqrt().ceil());
                steps_v[b] = steps_v[b].max((bend[2] / (3.0 * distance)).sqrt().ceil());
            }
        }
        // What is left for the twist, a quarter at least, is shared by both
        for a in 0..spans_u.len() {
            for b in 0..spans_v.len() {
                let bend = bends[a * spans_v.len() + b];
                let off =
                    |nu: f64, nv: f64| (bend[0] / (nu * nu) + 2.0 * bend[1] / (nu * nv) + bend[2] / (nv * nv)) / 8.0;
                let over = off(steps_u[a], steps_v[b]) * 1.05 / distance;
                if over > 1.0 {
                    let more = |steps: f64, factor: f64| (steps * factor).ceil();
                    if steps_u[a] * steps_v[b] > 1.0 || bend[1] > 0.0 {
                        steps_u[a] = more(steps_u[a], over.sqrt());
                        steps_v[b] = more(steps_v[b], over.sqrt());
                    }
                }
            }
        }
        let places = |knots: &[f64], spans: &[usize], steps: &[f64], first: f64| {
            let mut result = vec![first];
            for (k, &s) in spans.iter().enumerate() {
                result.extend(even_steps(knots[s], knots[s + 1], steps[k]));
            }
            result
        };
        (
            places(&self.knots_u, &spans_u, &steps_u, self.domain_u().0),
            places(&self.knots_v, &spans_v, &steps_v, self.domain_v().0),
        )
    }

    fn net(&self) -> Vec<Weighted> {
        join(&self.points, &self.weights)
    }

    pub(super) fn rows_u(&self) -> Rows {
        Rows { degree: self.degree_u, knots: self.knots_u.clone(), width: self.count_v(), net: self.net() }
    }

    fn rows_v(&self) -> Rows {
        let net = Rows::turned(&self.net(), self.count_v());
        Rows { degree: self.degree_v, knots: self.knots_v.clone(), width: self.count_u(), net }
    }

    pub(super) fn with_u(&self, rows: Rows) -> SplineSurface {
        let (points, weights) = part(&rows.net, !self.weights.is_empty());
        SplineSurface { degree_u: rows.degree, knots_u: rows.knots, points, weights, ..self.clone() }
    }

    pub(crate) fn pieces_net(&self) -> Pieces {
        Pieces {
            degree_u: self.degree_u,
            degree_v: self.degree_v,
            knots_u: self.knots_u.clone(),
            knots_v: self.knots_v.clone(),
            count_v: self.count_v(),
            net: self.net(),
            spans_u: spans(&self.knots_u, self.degree_u),
            spans_v: spans(&self.knots_v, self.degree_v),
        }
    }
}

fn turned<T: Copy>(values: &[T], width: usize) -> Vec<T> {
    let count = values.len() / width;
    let mut result = Vec::with_capacity(values.len());
    for j in 0..width {
        for i in 0..count {
            result.push(values[i * width + j]);
        }
    }
    result
}

fn same_points(one: &[Weighted], two: &[Weighted]) -> bool {
    one.iter().zip(two).all(|(a, b)| (a.point() - b.point()).length() <= 1e-7)
}

/// The polynomial pieces of a surface, cut out one by one.
#[derive(Clone, Debug)]
pub(crate) struct Pieces {
    degree_u: usize,
    degree_v: usize,
    knots_u: Vec<f64>,
    knots_v: Vec<f64>,
    count_v: usize,
    net: Vec<Weighted>,
    pub spans_u: Vec<usize>,
    pub spans_v: Vec<usize>,
}

impl Pieces {
    /// The piece number a along u and b along v.
    pub fn piece(&self, a: usize, b: usize) -> Piece {
        let (i, j) = (self.spans_u[a], self.spans_v[b]);
        let mut part = Vec::with_capacity((self.degree_u + 1) * (self.degree_v + 1));
        for k in 0..=self.degree_u {
            let start = (i - self.degree_u + k) * self.count_v + j - self.degree_v;
            part.extend_from_slice(&self.net[start..start + self.degree_v + 1]);
        }
        let own = |knots: &[f64], degree: usize, span: usize| knots[span - degree..=span + degree + 1].to_vec();
        let along_u = Rows {
            degree: self.degree_u,
            knots: own(&self.knots_u, self.degree_u, i),
            width: self.degree_v + 1,
            net: part,
        };
        let along_v = Rows {
            degree: self.degree_v,
            knots: own(&self.knots_v, self.degree_v, j),
            width: self.degree_u + 1,
            net: Rows::turned(&along_u.step(self.degree_u), self.degree_v + 1),
        };
        Piece {
            net: Rows::turned(&along_v.step(self.degree_v), self.degree_u + 1),
            count_u: self.degree_u + 1,
            count_v: self.degree_v + 1,
            window: [self.knots_u[i], self.knots_u[i + 1], self.knots_v[j], self.knots_v[j + 1]],
        }
    }

    /// The box around the points that count in some pieces, `a.0 .. a.1` along u and `b.0 .. b.1` along v.
    pub fn bounds(&self, a: (usize, usize), b: (usize, usize)) -> (Vec3, Vec3) {
        let mut low = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut high = -low;
        for i in self.spans_u[a.0] - self.degree_u..=self.spans_u[a.1 - 1] {
            for j in self.spans_v[b.0] - self.degree_v..=self.spans_v[b.1 - 1] {
                (low, high) = grown(low, high, self.net[i * self.count_v + j].point());
            }
        }
        (low, high)
    }

    /// The first corner of each piece and the last corner of all: points of the surface.
    fn corners(&self) -> Vec<Vec3> {
        let mut result = Vec::with_capacity(self.spans_u.len() * self.spans_v.len() + 1);
        for a in 0..self.spans_u.len() {
            for b in 0..self.spans_v.len() {
                let (i, j) = (self.spans_u[a], self.spans_v[b]);
                let rows_u = shares::<1>(&self.knots_u, self.degree_u, i, self.knots_u[i])[0];
                let rows_v = shares::<1>(&self.knots_v, self.degree_v, j, self.knots_v[j])[0];
                let mut sum = Weighted::ZERO;
                for (k, share) in rows_u.iter().enumerate().take(self.degree_u + 1) {
                    let start = (i - self.degree_u + k) * self.count_v + j - self.degree_v;
                    sum = sum.add(super::curve::mix(&self.net[start..start + self.degree_v + 1], &rows_v), *share);
                }
                result.push(sum.point());
            }
        }
        result
    }
}

/// Finds the nearest points of one surface quickly: boxes around blocks of its pieces, coarse to fine.
pub struct Finder<'a> {
    surface: &'a SplineSurface,
    pieces: Pieces,
    /// Between which u and which v the surface has no kink
    parts_u: Vec<f64>,
    parts_v: Vec<f64>,
    /// The finest first.
    levels: Vec<Level>,
}

/// How many boxes along u and along v, and the boxes: their smallest and largest coordinates.
type Level = (usize, usize, Vec<(Vec3, Vec3)>);

impl<'a> Finder<'a> {
    fn new(surface: &'a SplineSurface) -> Finder<'a> {
        let pieces = surface.pieces_net();
        let (mut nu, mut nv) = (pieces.spans_u.len(), pieces.spans_v.len());
        let mut boxes = Vec::with_capacity(nu * nv);
        for a in 0..nu {
            for b in 0..nv {
                boxes.push(pieces.bounds((a, a + 1), (b, b + 1)));
            }
        }
        let mut levels = vec![(nu, nv, boxes)];
        while nu > 1 || nv > 1 {
            let (more_u, more_v) = (nu.div_ceil(2), nv.div_ceil(2));
            let finer = &levels[levels.len() - 1].2;
            let mut boxes = Vec::with_capacity(more_u * more_v);
            for a in 0..more_u {
                for b in 0..more_v {
                    let mut all = finer[2 * a * nv + 2 * b];
                    for (c, d) in [(2 * a, 2 * b + 1), (2 * a + 1, 2 * b), (2 * a + 1, 2 * b + 1)] {
                        if c < nu && d < nv {
                            let (low, high) = finer[c * nv + d];
                            all = grown(all.0, all.1, low);
                            all = grown(all.0, all.1, high);
                        }
                    }
                    boxes.push(all);
                }
            }
            levels.push((more_u, more_v, boxes));
            (nu, nv) = (more_u, more_v);
        }
        let (parts_u, parts_v) = surface.smooth_parts();
        Finder { surface, pieces, parts_u, parts_v, levels }
    }

    /// The parameters of the nearest point and the distance, negative behind the surface. For a point that is no finite
    /// one they are the first parameters, with a distance that is no number.
    pub fn nearest(&self, p: Vec3) -> Foot {
        if !p.is_finite() {
            return Foot { u: self.surface.domain_u().0, v: self.surface.domain_v().0, distance: f64::NAN };
        }
        let top = self.levels.len() - 1;
        let polish = |u: f64, v: f64| {
            let (u, v) = self.polish(p, u, v);
            (u, v, (self.surface.point(u, v) - p).length())
        };
        let (u, v, _) = search::nearest(vec![self.block(top, 0, 0)], p, &polish, &|node| self.open(node));
        self.surface.foot(p, u, v, self.surface.point(u, v))
    }

    /// What `SplineSurface::nearest_from` gives, without looking for the kinks of the surface each time. On a surface
    /// with thousands of knots that takes most of the time.
    pub fn nearest_from(&self, p: Vec3, u: f64, v: f64) -> Foot {
        self.surface.walk_from(p, (u, v), &self.parts_u, &self.parts_v)
    }

    fn block(&self, level: usize, i: usize, j: usize) -> Node {
        let (_, nv, boxes) = &self.levels[level];
        let (low, high) = boxes[i * nv + j];
        Node::Block { level, i, j, low, high }
    }

    fn open(&self, node: &Node) -> Vec<Node> {
        let Node::Block { level, i, j, .. } = *node else {
            return Vec::new();
        };
        if level == 0 {
            return vec![Node::Piece(self.pieces.piece(i, j))];
        }
        let (nu, nv, _) = self.levels[level - 1];
        let mut result = Vec::new();
        for (a, b) in [(2 * i, 2 * j), (2 * i, 2 * j + 1), (2 * i + 1, 2 * j), (2 * i + 1, 2 * j + 1)] {
            if a < nu && b < nv {
                result.push(self.block(level - 1, a, b));
            }
        }
        result
    }

    /// All places that are nearer than their surroundings and at most `limit` away, the nearest first. A place on a kink
    /// or on the border, behind which the surface does not go on, can be one. Where a whole region is equally near,
    /// several of its points come back.
    pub fn all_near(&self, p: Vec3, limit: f64) -> Vec<Foot> {
        if !p.is_finite() {
            return Vec::new();
        }
        let surface = self.surface;
        let mut near = Vec::new();
        let mut waiting = vec![self.block(self.levels.len() - 1, 0, 0)];
        while let Some(node) = waiting.pop() {
            match node {
                Node::Block { low, high, .. } => {
                    if super::net::outside(low, high, p) <= limit {
                        waiting.extend(self.open(&node).into_iter().rev());
                    }
                }
                Node::Piece(piece) => near.push(piece),
            }
        }
        let mut places: Vec<(f64, f64)> = Vec::new();
        for piece in search::slopes(near, p, limit) {
            let [a, b, c, d] = piece.window;
            places.push(self.polish(p, (a + b) * 0.5, (c + d) * 0.5));
        }
        for &u in &self.parts_u {
            places.extend(surface.line_at_u(u).all_near(p, limit).into_iter().map(|v| (u, v)));
        }
        for &v in &self.parts_v {
            places.extend(surface.line_at_v(v).all_near(p, limit).into_iter().map(|u| (u, v)));
        }
        let closed = (surface.is_closed_u(), surface.is_closed_v());
        let mut found: Vec<(Foot, Vec3)> = Vec::new();
        for (u, v) in places {
            let point = surface.point(u, v);
            if (point - p).length() <= limit
                && found.iter().all(|(_, other)| (*other - point).length() > 1e-6)
                && surface.is_low(p, u, v, closed)
            {
                found.push((surface.foot(p, u, v, point), point));
            }
        }
        found.sort_by(|(a, _), (b, _)| {
            a.distance.abs().total_cmp(&b.distance.abs()).then(a.u.total_cmp(&b.u)).then(a.v.total_cmp(&b.v))
        });
        found.into_iter().map(|(foot, _)| foot).collect()
    }

    fn polish(&self, p: Vec3, u: f64, v: f64) -> (f64, f64) {
        let (a, b) = (part_with(&self.parts_u, u, true), part_with(&self.parts_v, v, true));
        let (u, v, _) = self.surface.walk(p, u, v, [a.0, a.1, b.0, b.1]);
        (u, v)
    }
}
