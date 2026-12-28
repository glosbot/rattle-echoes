// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Any curve of a sketch as a function of a parameter, and what can be measured on it by looking at many places. Nothing
//! here uses the solver's equations: a place is found by sampling and halving steps.

use std::f64::consts::TAU;

use geom::Spline;
use num::{Vec2, Vec3};
use sketch::solver::{CurveId, Shape, Sketch};

pub struct Path<'a> {
    pub at: Box<dyn Fn(f64) -> Vec2 + 'a>,
    pub from: f64,
    pub to: f64,
    /// Lines and rounds go on beyond their ends.
    pub endless: bool,
}

/// Splines from their first to their last point, everything round as a whole, lines far beyond their ends.
pub fn path(sketch: &Sketch, curve: CurveId) -> Path<'_> {
    let p = |point: usize| sketch.points[point].at;
    match &sketch.curves[curve].shape {
        Shape::Line { start, end } => {
            let (a, b) = (p(*start), p(*end));
            Path { at: Box::new(move |t| a + (b - a) * t), from: -20.0, to: 20.0, endless: true }
        }
        Shape::Circle { .. } | Shape::Arc { .. } => {
            let (centre, radius) = super::circle(sketch, curve);
            let at = move |t: f64| centre + Vec2::new(t.cos(), t.sin()) * radius;
            Path { at: Box::new(at), from: 0.0, to: TAU, endless: true }
        }
        Shape::Ellipse { centre, direction, first, second, .. } => {
            let (centre, direction, first, second) = (p(*centre), *direction, *first, *second);
            let at = move |t: f64| centre + super::turned(Vec2::new(first * t.cos(), second * t.sin()), direction);
            Path { at: Box::new(at), from: 0.0, to: TAU, endless: true }
        }
        Shape::Fitted { points, closed, start, end } => {
            let places: Vec<Vec3> = points.iter().map(|&q| Vec3::new(p(q).x, p(q).y, 0.0)).collect();
            let ends = [start, end].map(|end| end.map(|angle| Vec3::new(angle.cos(), angle.sin(), 0.0)));
            let spline = Spline::fitted(&places, *closed, ends).unwrap();
            let at = move |t: f64| {
                let at = spline.point(t);
                Vec2::new(at.x, at.y)
            };
            Path { at: Box::new(at), from: 0.0, to: 1.0, endless: *closed }
        }
        Shape::Control { points, degree, closed } => {
            let mut points: Vec<Vec2> = points.iter().map(|&q| p(q)).collect();
            let degree = *degree;
            if *closed {
                points.extend_from_within(..degree);
            }
            let spans = points.len() - degree;
            let closed = *closed;
            let knot =
                move |i: usize| if closed { i as f64 } else { (i.saturating_sub(degree) as f64).min(spans as f64) };
            let from = if closed { degree as f64 } else { 0.0 };
            // De Boor's rule: points between neighbours, again and again.
            let at = move |t: f64| {
                let span = ((t - from).max(0.0) as usize).min(spans - 1) + degree;
                let mut row: Vec<Vec2> = points[span - degree..=span].to_vec();
                for level in 1..=degree {
                    for j in (level..=degree).rev() {
                        let i = span - degree + j;
                        let part = (t - knot(i)) / (knot(i + degree + 1 - level) - knot(i));
                        row[j] = row[j - 1] * (1.0 - part) + row[j] * part;
                    }
                }
                row[degree]
            };
            Path { at: Box::new(at), from, to: from + spans as f64, endless: closed }
        }
        Shape::Exact { piece, .. } => {
            let piece = piece.clone();
            let at = move |t: f64| {
                let at = piece.curve.point(piece.start + (piece.end - piece.start) * t);
                Vec2::new(at.x, at.y)
            };
            Path { at: Box::new(at), from: 0.0, to: 1.0, endless: false }
        }
        Shape::Unknown { .. } => panic!("an unknown curve"),
    }
}

/// The smallest value of a function between two numbers, and where: 2000 places, then thirds of the best gaps.
pub fn least(f: &dyn Fn(f64) -> f64, from: f64, to: f64) -> (f64, f64) {
    let place = |i: usize| from + (to - from) * i as f64 / 2000.0;
    let values: Vec<f64> = (0..=2000).map(|i| f(place(i))).collect();
    let mut best = (f64::INFINITY, from);
    for i in 0..=2000 {
        let (before, after) = (i.max(1) - 1, (i + 1).min(2000));
        if values[i] <= values[before] && values[i] <= values[after] {
            let (mut low, mut high) = (place(before), place(after));
            for _ in 0..90 {
                let (a, b) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
                if f(a) <= f(b) { high = b } else { low = a }
            }
            for t in [low, place(i), 0.5 * (low + high)] {
                if f(t) < best.0 {
                    best = (f(t), t);
                }
            }
        }
    }
    best
}

/// How far a point lies from a curve.
pub fn distance(sketch: &Sketch, curve: CurveId, point: Vec2) -> f64 {
    let path = path(sketch, curve);
    least(&|t| ((path.at)(t) - point).length(), path.from, path.to).0
}

/// The largest distance of a point to a place on a curve.
pub fn farthest(sketch: &Sketch, curve: CurveId, point: Vec2) -> f64 {
    let path = path(sketch, curve);
    -least(&|t| -((path.at)(t) - point).length(), path.from, path.to).0
}

/// The smallest distance of two curves.
pub fn between(sketch: &Sketch, one: CurveId, two: CurveId) -> f64 {
    let (a, b) = (path(sketch, one), path(sketch, two));
    // First with few places on the first curve, then near the best of them.
    let away = |t: f64| least_quickly(&|s| ((a.at)(t) - (b.at)(s)).length(), b.from, b.to);
    least_quickly(&away, a.from, a.to)
}

fn least_quickly(f: &dyn Fn(f64) -> f64, from: f64, to: f64) -> f64 {
    let count = 240;
    let place = |i: usize| from + (to - from) * i as f64 / count as f64;
    let best = (0..=count).map(|i| (f(place(i)), i)).fold((f64::INFINITY, 0), |a, b| if b.0 < a.0 { b } else { a });
    let (mut low, mut high) = (place(best.1.max(1) - 1), place((best.1 + 1).min(count)));
    for _ in 0..60 {
        let (a, b) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
        if f(a) <= f(b) { high = b } else { low = a }
    }
    f(0.5 * (low + high)).min(best.0)
}

/// The direction of a curve at a parameter, by a difference of the fourth order.
pub fn heading(path: &Path, t: f64) -> Vec2 {
    let h = 1e-4 * (path.to - path.from).min(1.0);
    // At an end the curve may go on in any way, or not at all.
    if !path.endless && (t - 2.0 * h < path.from || t + 2.0 * h > path.to) {
        let h = if t - 2.0 * h < path.from { h } else { -h };
        let shares = [-25.0 / 12.0, 4.0, -3.0, 4.0 / 3.0, -0.25];
        let sum = (0..5).fold(Vec2::new(0.0, 0.0), |sum, k| sum + (path.at)(t + k as f64 * h) * shares[k]);
        return sum * (1.0 / h);
    }
    let far = |k: f64| ((path.at)(t + k * h) - (path.at)(t - k * h)) * (1.0 / k);
    (far(1.0) * 4.0 - far(2.0)) * (1.0 / (6.0 * h))
}

/// By how much a curve misses touching something that `value` measures the distance to: the value where it stops
/// shrinking or growing along the curve, or at an end.
fn touch(path: &Path, value: &dyn Fn(Vec2) -> f64) -> f64 {
    let f = |t: f64| value((path.at)(t));
    let step = (path.to - path.from) / 2000.0;
    let mut best = if path.endless { f64::INFINITY } else { f(path.from).abs().min(f(path.to).abs()) };
    for i in 0..=2000 {
        let t = path.from + i as f64 * step;
        for sign in [1.0, -1.0] {
            let (own, before, after) = (sign * f(t), sign * f(t - step), sign * f(t + step));
            if own <= before && own <= after {
                let (mut low, mut high) = (t - step, t + step);
                for _ in 0..90 {
                    let (a, b) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
                    if sign * f(a) <= sign * f(b) { high = b } else { low = a }
                }
                best = best.min(f(0.5 * (low + high)).abs());
            }
        }
    }
    // Where the curve bends from one side to the other it touches and crosses at once: the value goes on shrinking.
    let still = |t: f64| {
        let (at, way) = ((path.at)(t), heading(path, t).unit().unwrap_or(Vec2::new(1.0, 0.0)));
        value(at).hypot((value(at + way * 1e-4) - value(at - way * 1e-4)) / 2e-4)
    };
    best.min(least(&still, path.from, path.to).0)
}

/// By how much two curves miss touching.
pub fn untouched(sketch: &Sketch, one: CurveId, two: CurveId) -> f64 {
    for (simple, other) in [(one, two), (two, one)] {
        if super::is_line(sketch, simple) {
            let line = super::ends(sketch, simple);
            return touch(&path(sketch, other), &|p| super::beside(line, p));
        }
        if super::round(sketch, simple) {
            let (centre, radius) = super::circle(sketch, simple);
            return touch(&path(sketch, other), &|p| (p - centre).length() - radius);
        }
    }
    let (a, b) = (path(sketch, one), path(sketch, two));
    let miss = |t: f64, s: f64| {
        let (u, v) = (heading(&a, t), heading(&b, s));
        let apart = (a.at)(t) - (b.at)(s);
        [apart.x, apart.y, u.cross(v) / u.length() / v.length()]
    };
    pair(&miss, &a, &b)
}

/// By how much two curves miss crossing at a right angle somewhere.
pub fn aslant(sketch: &Sketch, one: CurveId, two: CurveId) -> f64 {
    let (a, b) = (path(sketch, one), path(sketch, two));
    let miss = |t: f64, s: f64| {
        let (u, v) = (heading(&a, t), heading(&b, s));
        let apart = (a.at)(t) - (b.at)(s);
        [apart.x, apart.y, u.dot(v) / u.length() / v.length()]
    };
    pair(&miss, &a, &b)
}

/// The smallest miss for two parameters: the best places of a grid, then Gauss' and Newton's way from each.
fn pair(miss: &dyn Fn(f64, f64) -> [f64; 3], a: &Path, b: &Path) -> f64 {
    let count = 400;
    let at = |path: &Path, i: usize| path.from + (path.to - path.from) * i as f64 / count as f64;
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let length = |a: [f64; 3]| dot(a, a).sqrt();
    let mut found: Vec<(f64, f64, f64)> = Vec::new();
    let others: Vec<Vec2> = (0..=count).map(|j| (b.at)(at(b, j))).collect();
    for i in 0..=count {
        let own = (a.at)(at(a, i));
        let row = others.iter().map(|other| (own - *other).length());
        let near = row.enumerate().fold((f64::INFINITY, 0), |x, (j, y)| if y < x.0 { (y, j) } else { x });
        found.push((length(miss(at(a, i), at(b, near.1))), at(a, i), at(b, near.1)));
    }
    found.sort_by(|x, y| x.0.total_cmp(&y.0));
    let inside = |path: &Path, t: f64| if path.endless { t } else { t.clamp(path.from, path.to) };
    let mut best = f64::INFINITY;
    for &(_, mut t, mut s) in found.iter().take(12) {
        for _ in 0..60 {
            let own = miss(t, s);
            let (h, k) = (1e-5 * (a.to - a.from), 1e-5 * (b.to - b.from));
            let slope = |one: [f64; 3], two: [f64; 3], by: f64| [0, 1, 2].map(|i| (one[i] - two[i]) / by);
            let (t1, t2, s1, s2) = (inside(a, t + h), inside(a, t - h), inside(b, s + k), inside(b, s - k));
            let (u, v) = (slope(miss(t1, s), miss(t2, s), t1 - t2), slope(miss(t, s1), miss(t, s2), s1 - s2));
            let (uu, vv, uv, u0, v0) = (dot(u, u), dot(v, v), dot(u, v), dot(u, own), dot(v, own));
            let det = uu * vv * (1.0 + 1e-14) - uv * uv;
            let (dt, ds) = ((uv * v0 - vv * u0) / det, (uv * u0 - uu * v0) / det);
            let mut part = 1.0;
            let next = |part: f64| (inside(a, t + part * dt), inside(b, s + part * ds));
            while part > 1e-6 && !(length(miss(next(part).0, next(part).1)) < length(own)) {
                part *= 0.5;
            }
            if part <= 1e-6 {
                break;
            }
            (t, s) = next(part);
        }
        best = best.min(length(miss(t, s)));
    }
    best
}

/// The length of a curve between two parameters by Simpson's rule on chords that get shorter: Richardson's way to the
/// limit.
pub fn length(path: &Path, from: f64, to: f64) -> f64 {
    let chords = |count: usize| -> f64 {
        let place = |i: usize| (path.at)(from + (to - from) * i as f64 / count as f64);
        (0..count).map(|i| (place(i + 1) - place(i)).length()).sum()
    };
    let (a, b, c) = (chords(4000), chords(8000), chords(16000));
    let (d, e) = (b + (b - a) / 3.0, c + (c - b) / 3.0);
    e + (e - d) / 15.0
}

/// The parameter at which a round curve passes a point on it.
pub fn angle(sketch: &Sketch, curve: CurveId, point: Vec2) -> f64 {
    let path = path(sketch, curve);
    least(&|t| ((path.at)(t) - point).length(), path.from, path.to).1
}
